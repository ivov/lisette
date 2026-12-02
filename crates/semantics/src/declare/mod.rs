mod attributes;
mod builtins;
pub(crate) mod const_cycles;
mod convert;
pub(crate) use convert::VarArgsPosition;
mod declarations;
pub(crate) mod derived_attributes;
mod display;
mod equality;
mod generic_bounds;
mod go;
pub(crate) mod go_imports;
pub use go::GoPackageLoader;
mod impl_bounds;
mod iterate;
mod methods;
pub(crate) mod test_functions;
mod type_schemes;
mod types;
mod values;

use attributes::*;
use rustc_hash::FxHashMap;
use std::mem;
use std::ops::{Deref, DerefMut};
use type_schemes::{enum_variant_constructor_type, wrap_with_impl_generics};

use crate::declare::go_imports::{GoImportSite, report_unless_found};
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

pub(crate) struct DeclarationFile {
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
    files: Vec<DeclarationFile>,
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
    fn for_each_file(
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

#[must_use = "a declared Lisette package owns the ASTs that inference needs"]
pub struct DeclaredPackage {
    pub(crate) id: String,
    pub(crate) files: Vec<DeclarationFile>,
}

impl Declarer<'_> {
    fn declare_items(&mut self, store: &mut Store, package: &mut PredeclaredPackage) {
        package.for_each_file(self, store, |this, store, items| {
            this.declare_constants(store, items);
        });
        package.for_each_file(self, store, |this, store, items| {
            this.declare_type_aliases(store, items);
        });
        package.for_each_file(self, store, |this, store, items| {
            this.declare_type_bodies(store, items);
        });
        normalize_declared_component_types(store, &package.id);
        package.for_each_file(self, store, |this, store, items| {
            this.declare_enum_variant_constructors(store, items);
        });
        package.for_each_file(self, store, |this, store, items| {
            this.declare_impl_blocks(store, items);
            this.declare_non_const_values(store, items);
        });
    }

    pub fn finalize_declarations(&mut self, store: &mut Store) {
        self.derive_equality_and_build_index(store);
        store.compute_go_method_policy();
        self.check_array_size_obligations(store);
        self.check_interface_conflict_obligations(store);
        self.move_tests_to_index(store);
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
        if taken && !self.in_typedef_file(&*store) {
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

    pub fn declare_package(
        &mut self,
        store: &mut Store,
        id: &str,
        source: PackageSource,
    ) -> DeclaredPackage {
        let package = self.predeclare_package(store, id, source);
        self.declare_predeclared_package(store, package)
    }

    pub(crate) fn predeclare_package(
        &mut self,
        store: &mut Store,
        id: &str,
        source: PackageSource,
    ) -> PredeclaredPackage {
        let type_placeholders = self.collect_package_type_placeholders(store, id);
        self.insert_type_placeholders(store, id, type_placeholders);

        let file_inputs: Vec<_> = store
            .get_package(id)
            .into_iter()
            .flat_map(|package| package.files.values())
            .map(|file| (file.id, file.imports()))
            .collect();
        let files = file_inputs
            .into_iter()
            .map(|(id, imports)| DeclarationFile {
                id,
                imports,
                items: mem::take(store.file_items_mut(id).expect("declared file exists")),
            })
            .collect();
        PredeclaredPackage {
            id: id.to_string(),
            source,
            files,
        }
    }

    pub(crate) fn declare_predeclared_package(
        &mut self,
        store: &mut Store,
        mut package: PredeclaredPackage,
    ) -> DeclaredPackage {
        self.declare_items(store, &mut package);
        let PredeclaredPackage { id, files, .. } = package;

        self.declare_package_derived_attributes(store, &id, &files);
        self.check_package_embeds(store, &id);
        self.check_package_recursive_types(store, &id);

        self.collect_package_tests(store, &id, &files);
        DeclaredPackage { id, files }
    }
}

pub(crate) fn normalize_declared_component_types(store: &mut Store, package_id: &str) {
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
    fn imported_resolution_tracks_declaration_and_excludes_test_definitions() {
        let store = package_with(0, "");
        let state = TaskState::for_package("m");
        assert!(
            state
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
            let _declared = Declarer::new(&mut TaskState::for_package("m")).declare_package(
                &mut store,
                "m",
                PackageSource::Lisette,
            );
            let resolved = state
                .resolve_in_imported_package(&store, store.get_package("m").unwrap(), name)
                .map(|(name, _)| name);
            assert_eq!(resolved.as_deref(), expected);
        }
    }
}
