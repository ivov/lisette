mod attributes;
mod builtins;
mod convert;
pub(crate) use convert::VarArgsPosition;
mod declarations;
pub(crate) mod derived_attributes;
mod display;
mod equality;
mod generic_bounds;
mod go;
pub use go::GoPackageLoader;
mod impl_bounds;
mod iterate;
mod metadata;
mod methods;
pub(crate) mod test_functions;
mod types;
mod values;

use attributes::*;
use metadata::{enum_variant_constructor_type, wrap_with_impl_generics};
use rustc_hash::FxHashMap;
use std::mem;
use std::ops::{Deref, DerefMut};

use crate::input::diagnostics::{GoImportSite, emit_for_locator_result};
use syntax::ast::{
    Annotation, Attribute, AttributeArg, Binding, EnumVariant, Expression, Generic, Span,
    StructFields, VariantFields, Visibility as SyntacticVisibility,
};
use syntax::attributes::struct_attribute_forces_field_export;
use syntax::program::{
    AliasKind, Attributes, Definition, DefinitionBody, File, FileImport, TypeAttribute, Visibility,
};
use syntax::types::{Bound, FunctionParameter, Symbol, Type};

use crate::model::store::Store;
use crate::task::{FileContext, TaskState, resolved_generic_bounds};

pub(crate) struct RegistrationFile {
    pub(crate) id: u32,
    pub(crate) imports: Vec<FileImport>,
    pub(crate) items: Vec<Expression>,
}

#[derive(Clone, Copy)]
pub enum PackageSource {
    Prelude,
    TestPrelude,
    GoTypedef,
    Lisette,
}

pub(crate) struct PredeclaredPackage {
    pub(crate) id: String,
    source: PackageSource,
    files: Vec<RegistrationFile>,
}

pub struct Declarer<'a> {
    state: &'a mut TaskState,
}

impl<'a> Declarer<'a> {
    pub fn new(state: &'a mut TaskState) -> Self {
        Self { state }
    }

    pub(crate) fn with_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scopes.push();
        let result = f(self);
        self.scopes.pop();
        result
    }

    pub(crate) fn with_file_context_mut<T>(
        &mut self,
        store: &mut Store,
        context: FileContext<'_>,
        f: impl FnOnce(&mut Self, &mut Store) -> T,
    ) -> T {
        let saved = self.enter_file_context(&*store, context);
        let result = f(self, store);
        self.exit_file_context(saved);
        result
    }

    pub(crate) fn without_diagnostics<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let diagnostics_before = self.sink.checkpoint();
        let result = f(self);
        self.sink.rollback(diagnostics_before);
        result
    }
}

impl Deref for Declarer<'_> {
    type Target = TaskState;

    fn deref(&self) -> &Self::Target {
        self.state
    }
}

impl DerefMut for Declarer<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.state
    }
}

impl PredeclaredPackage {
    /// Complete a phase across every file before starting the next phase.
    fn for_each(
        &mut self,
        declarer: &mut Declarer<'_>,
        store: &mut Store,
        mut phase: impl FnMut(&mut Declarer<'_>, &mut Store, &mut [Expression]),
    ) {
        for file in &mut self.files {
            let package_id = self.id.as_str();
            let (file_id, imports) = (file.id, file.imports.as_slice());
            let context = match self.source {
                PackageSource::Prelude => FileContext::Prelude,
                PackageSource::TestPrelude => FileContext::TestPrelude { file_id },
                PackageSource::GoTypedef => FileContext::ImportedTypedef {
                    package_id,
                    file_id,
                    imports,
                },
                PackageSource::Lisette => FileContext::Standard {
                    package_id,
                    file_id,
                    imports,
                },
            };
            declarer.with_file_context_mut(store, context, |declarer, store| {
                phase(declarer, store, &mut file.items)
            });
        }
    }
}

#[derive(Clone, Copy)]
enum PackageItemKind {
    Struct,
    Enum,
    Interface,
    TypeAlias,
    Function,
    Constant,
    Variable,
}

impl PackageItemKind {
    fn label(self) -> &'static str {
        match self {
            Self::Struct => "struct",
            Self::Enum => "enum",
            Self::Interface => "interface",
            Self::TypeAlias => "type alias",
            Self::Function => "function",
            Self::Constant => "constant",
            Self::Variable => "variable",
        }
    }

    /// A type name enters early as a placeholder, so a type conflicts only with a type body.
    fn conflicts_with(self, existing: &Definition) -> bool {
        match self {
            Self::Struct | Self::Enum | Self::Interface | Self::TypeAlias => matches!(
                existing.body,
                DefinitionBody::Struct { .. }
                    | DefinitionBody::Enum { .. }
                    | DefinitionBody::Interface { .. }
                    | DefinitionBody::TypeAlias { .. }
            ),
            Self::Function | Self::Constant | Self::Variable => true,
        }
    }
}

struct PackageItem<'a> {
    kind: PackageItemKind,
    name: &'a str,
    name_span: Span,
}

#[must_use = "a registered Lisette package owns the ASTs that inference needs"]
pub struct RegisteredPackage {
    pub(crate) id: String,
    pub(crate) files: Vec<RegistrationFile>,
}

impl Declarer<'_> {
    /// Register declarations in dependency order, after all type names are available.
    fn register_declarations(&mut self, store: &mut Store, package: &mut PredeclaredPackage) {
        package.for_each(self, store, |this, store, items| {
            this.register_constants(store, items);
        });
        package.for_each(self, store, |this, store, items| {
            this.register_type_aliases(store, items);
        });
        package.for_each(self, store, |this, store, items| {
            this.register_type_bodies(store, items);
        });
        normalize_registered_component_types(store, &package.id);
        package.for_each(self, store, |this, store, items| {
            this.derive_enum_constructor_values(store, items);
        });
        package.for_each(self, store, |this, store, items| {
            this.register_impl_blocks(store, items);
            this.register_non_const_values(store, items);
        });
    }

    /// Completes work that must wait until every package has been registered.
    pub fn finalize_declarations(&mut self, store: &mut Store) {
        self.finalize_equality(store);
        store.compute_go_method_policy();
        self.check_pending_array_size_checks(store);
        self.check_pending_interface_conflicts(store);
        self.finalize_tests(store);
    }

    fn define_package_item(
        &mut self,
        store: &mut Store,
        item: PackageItem<'_>,
        qualified_name: Symbol,
        definition: Definition,
    ) -> bool {
        let taken = self
            .current_package(&*store)
            .definitions
            .get(qualified_name.as_str())
            .is_some_and(|existing| item.kind.conflicts_with(existing));
        if taken && self.is_lis(&*store) {
            self.sink.push(diagnostics::infer::duplicate_definition(
                item.kind.label(),
                item.name,
                item.name_span,
            ));
            return false;
        }
        self.current_package_mut(store)
            .definitions
            .insert(qualified_name, definition);
        true
    }

    pub fn register_package(
        &mut self,
        store: &mut Store,
        id: &str,
        source: PackageSource,
    ) -> RegisteredPackage {
        let package = self.predeclare_package(store, id, source);
        self.register_predeclared_package(store, package)
    }

    pub(crate) fn predeclare_package(
        &mut self,
        store: &mut Store,
        id: &str,
        source: PackageSource,
    ) -> PredeclaredPackage {
        let type_name_entries = self.collect_package_type_name_entries(store, id);
        self.insert_type_name_entries(store, id, type_name_entries);

        let file_inputs: Vec<_> = store
            .get_package(id)
            .into_iter()
            .flat_map(|package| package.files.values())
            .map(|file| (file.id, file.imports()))
            .collect();
        let files = file_inputs
            .into_iter()
            .map(|(id, imports)| RegistrationFile {
                id,
                imports,
                items: mem::take(store.file_items_mut(id).expect("registered file exists")),
            })
            .collect();
        PredeclaredPackage {
            id: id.to_string(),
            source,
            files,
        }
    }

    pub(crate) fn register_predeclared_package(
        &mut self,
        store: &mut Store,
        mut package: PredeclaredPackage,
    ) -> RegisteredPackage {
        self.register_declarations(store, &mut package);
        let PredeclaredPackage { id, files, .. } = package;

        self.register_package_derived_attributes(store, &id, &files);
        self.validate_package_embeds(store, &id);
        self.check_package_recursive_types(store, &id);

        self.register_package_tests(store, &id, &files);
        RegisteredPackage { id, files }
    }
}

/// A forward or self reference converts before its definition exists.
pub(crate) fn normalize_registered_component_types(store: &mut Store, package_id: &str) {
    let Some(package) = store.get_package(package_id) else {
        return;
    };
    let mut changed: Vec<(Symbol, Definition)> = Vec::new();
    let mut aliases = FxHashMap::default();
    for (name, definition) in &package.definitions {
        if !any_component_type(&definition.body, |ty| {
            store.normalized_annotation_type(ty, &mut aliases) != *ty
        }) {
            continue;
        }
        let mut updated = definition.clone();
        let mut normalize = |ty: &mut Type| {
            *ty = store.normalized_annotation_type(ty, &mut aliases);
        };
        match &mut updated.body {
            DefinitionBody::Struct { fields, .. } => {
                let (StructFields::Record(fields) | StructFields::Tuple(fields)) = fields;
                for field in fields {
                    normalize(&mut field.ty);
                }
            }
            DefinitionBody::Enum { variants, .. } => {
                for variant in variants {
                    match &mut variant.fields {
                        VariantFields::Unit => {}
                        VariantFields::Tuple(fields) | VariantFields::Struct(fields) => {
                            for field in fields {
                                normalize(&mut field.ty);
                            }
                        }
                    }
                }
            }
            DefinitionBody::TypeAlias {
                alias: AliasKind::Transparent { target, .. },
                ..
            } => {
                normalize(target);
            }
            DefinitionBody::Interface { definition } => {
                for method in definition.methods.values_mut() {
                    normalize(&mut method.ty);
                }
            }
            _ => {}
        }
        changed.push((name.clone(), updated));
    }
    if changed.is_empty() {
        return;
    }
    let Some(package) = store.edit_package(package_id) else {
        return;
    };
    for (name, definition) in changed {
        package.definitions.insert(name, definition);
    }
}

/// Whether any type written in a definition's components satisfies `predicate`.
fn any_component_type(body: &DefinitionBody, mut predicate: impl FnMut(&Type) -> bool) -> bool {
    match body {
        DefinitionBody::Struct { fields, .. } => {
            let (StructFields::Record(fields) | StructFields::Tuple(fields)) = fields;
            fields.iter().any(|field| predicate(&field.ty))
        }
        DefinitionBody::Enum { variants, .. } => variants
            .iter()
            .flat_map(|variant| match &variant.fields {
                VariantFields::Unit => [].as_slice(),
                VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
            })
            .any(|field| predicate(&field.ty)),
        DefinitionBody::TypeAlias {
            alias: AliasKind::Transparent { target, .. },
            ..
        } => predicate(target),
        DefinitionBody::Interface { definition } => definition
            .methods
            .values()
            .any(|method| predicate(&method.ty)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntax::program::File;

    fn package_with(file_id: u32, source: &str) -> Store {
        let mut store = Store::new();
        store.add_package("m");
        for (id, name) in [(0, "m.lis"), (1, "hidden.test.lis")] {
            let mut file = File::new_cached("m", name, "", "", id);
            if id == file_id {
                let parsed = syntax::build_ast(source, id);
                assert!(parsed.errors.is_empty());
                file.items = parsed.ast;
            }
            store.store_file(file);
        }
        store
    }

    #[test]
    fn imported_resolution_tracks_registration_and_excludes_test_definitions() {
        let store = package_with(0, "");
        let checker = TaskState::for_package("m");
        assert!(
            checker
                .resolve_in_imported_package(&store, store.get_package("m").unwrap(), "V")
                .is_none()
        );

        for (file, source, name, expected) in [
            (0, "pub enum E { V }", "V", Some("m.E.V")),
            (0, "pub struct V {}", "V", Some("m.V")),
            (0, "enum Private { Secret }", "Secret", None),
            (1, "pub enum Tests { Hidden }", "Hidden", None),
        ] {
            let mut store = package_with(file, source);
            let _registered = Declarer::new(&mut TaskState::for_package("m")).register_package(
                &mut store,
                "m",
                PackageSource::Lisette,
            );
            let resolved = checker
                .resolve_in_imported_package(&store, store.get_package("m").unwrap(), name)
                .map(|(name, _)| name);
            assert_eq!(resolved.as_deref(), expected);
        }
    }
}
