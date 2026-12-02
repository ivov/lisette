pub(crate) mod context;
pub(crate) mod internal_error;
pub(crate) mod resolution;
pub(crate) mod scopes;
pub(crate) mod state;
pub(crate) mod type_env;

use crate::model::store::PackageContentsMut;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

use crate::model::facts::{BindingIdAllocator, Facts};
use crate::model::store::Store;
use crate::types::comparability::{BuiltinBound, interface_bound_guarantees_equals};
use diagnostics::LocalSink;
use ecow::EcoString;
use scopes::Scopes;
use syntax::ast::{Expression, Generic, ImportAlias, Span};
use syntax::program::{
    Definition, DefinitionBody, FileImport, Methods, NativeTypeKind, Package,
    go_import_default_name,
};
use syntax::types::{Bound, SubstitutionMap, Symbol, Type, substitute};

pub(crate) use context::FileContext;
pub use state::TaskState;
pub(crate) use state::{BoundMapKey, InferredFile, TaskOutput, WrittenTypeArguments};
pub use type_env::{EnvResolve, TypeEnv};

impl TaskState {
    pub(crate) fn visible_parameter_bounds(&self) -> Vec<(EcoString, Vec<Type>)> {
        self.scopes
            .visible_parameter_bounds()
            .map(|(parameter, bounds)| (parameter.into(), bounds.to_vec()))
            .collect()
    }

    pub(crate) fn in_typedef_file(&self, store: &Store) -> bool {
        let Some(file_id) = self.cursor.file_id() else {
            return false;
        };

        let Some(package) = store.get_package(self.cursor.package_id()) else {
            return false;
        };

        package.is_typedef(file_id)
    }

    pub(crate) fn current_package<'a>(&self, store: &'a Store) -> &'a Package {
        store
            .get_package(self.cursor.package_id())
            .expect("current package must exist in store")
    }

    pub(crate) fn current_package_mut<'a>(&self, store: &'a mut Store) -> PackageContentsMut<'a> {
        store
            .edit_package(self.cursor.package_id())
            .expect("current package must exist in store")
    }

    pub(crate) fn qualify_name(&self, name: &str) -> Symbol {
        Symbol::from_parts(self.cursor.package_id(), name)
    }

    pub(crate) fn put_type_parameters_in_scope(&mut self, generics: &[Generic]) {
        for generic in generics {
            self.scopes.insert_type_param(&generic.name, generic.span);
        }
    }

    pub(crate) fn put_parameter_bound_in_scope(&mut self, parameter: &str, bound: Type) {
        self.scopes.insert_parameter_bound(parameter, bound);
    }

    pub(crate) fn type_param_satisfies_bound(&self, parameter: &str, target: BuiltinBound) -> bool {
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

    pub(crate) fn type_param_is_equatable(&self, store: &Store, parameter: &str) -> bool {
        if self.type_param_satisfies_bound(parameter, BuiltinBound::Comparable) {
            return true;
        }
        self.scopes
            .bounds_on_param(parameter)
            .iter()
            .any(|bound_ty| {
                interface_bound_guarantees_equals(store, &bound_ty.resolve_in(&self.env), parameter)
            })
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
