mod context;
pub mod freeze;
pub mod infer;
mod post_inference_bounds;
pub mod promotion;
pub(crate) mod registration;
mod resolution;
pub(crate) mod scopes;
mod state;
mod type_env;

use crate::model::store::PackageMetadataMut;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

use crate::model::facts::{BindingIdAllocator, Facts};
use crate::model::store::Store;
use crate::types::comparability::BuiltinBound;
use diagnostics::LocalSink;
use ecow::EcoString;
use registration::derived_attributes::EqualityAttributes;
use scopes::Scopes;
use syntax::ast::{Annotation, Expression, Generic, ImportAlias, Span};
use syntax::program::{
    Definition, DefinitionBody, FileImport, Method, Methods, NativeTypeKind, Package,
    go_import_default_name,
};
use syntax::types::{Bound, SubstitutionMap, Symbol, Type, substitute};

pub use crate::types::comparability::{check_never_comparable, check_not_comparable};
pub(crate) use context::FileContext;
pub(crate) use registration::PredeclaredPackage;
pub use registration::RegisteredPackage;
pub use state::{Cursor, TaskState};
pub(crate) use state::{InferredFile, TaskOutput};
pub use type_env::{EnvResolve, TypeEnv};

impl TaskState {
    pub(crate) fn visible_parameter_bounds(&self) -> Vec<(EcoString, Vec<Type>)> {
        self.scopes
            .visible_parameter_bounds()
            .map(|(parameter, bounds)| (parameter.into(), bounds.to_vec()))
            .collect()
    }

    fn is_d_lis(&self, store: &Store) -> bool {
        let Some(file_id) = self.cursor.file_id() else {
            return false;
        };

        let Some(package) = store.get_package(self.cursor.package_id()) else {
            return false;
        };

        package.is_typedef(file_id)
    }

    fn is_lis(&self, store: &Store) -> bool {
        !self.is_d_lis(store)
    }

    fn current_package<'a>(&self, store: &'a Store) -> &'a Package {
        store
            .get_package(self.cursor.package_id())
            .expect("current package must exist in store")
    }

    fn current_package_mut<'a>(&self, store: &'a mut Store) -> PackageMetadataMut<'a> {
        store
            .edit_package(self.cursor.package_id())
            .expect("current package must exist in store")
    }

    fn qualify_name(&self, name: &str) -> Symbol {
        Symbol::from_parts(self.cursor.package_id(), name)
    }

    pub(crate) fn put_in_scope(&mut self, generics: &[Generic]) {
        for generic in generics {
            self.scopes.insert_type_param(&generic.name);
        }
    }

    pub(crate) fn resolve_generic_bounds(
        &mut self,
        store: &Store,
        generics: &mut [Generic],
        span: &Span,
    ) {
        for generic in &mut *generics {
            if !generic.bounds_are_resolved() {
                generic.resolve_bounds_with(|bound| {
                    self.register_bound_annotation(store, bound, span)
                });
            }
        }
        self.record_resolved_generic_bounds(generics);
    }

    fn record_resolved_generic_bounds(&mut self, generics: &[Generic]) {
        for generic in generics {
            for bound in generic
                .resolved_bounds()
                .expect("generic bounds were resolved before recording")
            {
                self.record_generic_bound(&generic.name, bound.clone());
            }
        }
    }

    fn ensure_generic_bounds(
        &mut self,
        store: &Store,
        mut generics: Vec<Generic>,
        span: &Span,
    ) -> Vec<Generic> {
        self.resolve_generic_bounds(store, &mut generics, span);
        generics
    }

    fn record_generic_bound(&mut self, parameter: &str, bound: Type) {
        self.scopes.insert_trait_bound(parameter, bound);
    }

    fn parameter_satisfies_bound(&self, parameter: &str, target: BuiltinBound) -> bool {
        self.scopes
            .bounds_on_param(parameter)
            .iter()
            .any(|bound_ty| {
                bound_ty
                    .resolve_in(&self.env)
                    .get_qualified_id()
                    .and_then(BuiltinBound::from_qualified_id)
                    .is_some_and(|declared| declared.satisfies(target))
            })
    }

    fn register_bound_annotation(
        &mut self,
        store: &Store,
        bound: &Annotation,
        span: &Span,
    ) -> Type {
        let resolved = store.peel_alias(&self.convert_bound_to_type(store, bound, span));
        if self.is_lis(store) && store.contains_unknown(&resolved) {
            self.sink
                .push(diagnostics::infer::unknown_in_bound_position(
                    bound.get_span(),
                ));
        }
        resolved
    }
}

pub(crate) fn resolved_generic_bounds(generics: &[Generic]) -> Vec<Bound> {
    generics
        .iter()
        .flat_map(|generic| {
            generic
                .resolved_bounds()
                .expect("generic bounds must be resolved before use")
                .cloned()
                .map(|ty| Bound {
                    param_name: generic.name.clone(),
                    generic: Type::Parameter(generic.name.clone()),
                    ty,
                })
        })
        .collect()
}
