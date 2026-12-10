use diagnostics::infer;
mod attributes;
mod builtins;
pub(crate) use builtins::prelude_type;
pub(super) mod const_cycles;
mod convert;
pub(crate) use convert::VarArgsPosition;
mod declarations;
mod derived_attributes;
mod display;
mod equality;
mod generic_bounds;
mod go;
pub(super) mod go_imports;
pub(super) use go::GoPackageLoader;
mod impl_bounds;
mod iterate;
mod methods;
pub(super) mod test_functions;
mod type_schemes;
mod types;
mod values;

use attributes::*;
use std::mem;
use std::ops::{Deref, DerefMut};
pub(crate) use type_schemes::scheme_over_generics;
use type_schemes::{
    enum_variant_constructor_type, insert_synthesized_method, wrap_with_impl_generics,
};

use crate::declare::go_imports::{GoImportSite, report_unless_found};
use syntax::ast::{
    Annotation, Attribute, AttributeArg, Binding, EnumVariant, Expression, Generic, Span,
    StructFields, VariantFields, Visibility as SyntacticVisibility,
};
use syntax::attributes::struct_attribute_forces_field_export;
use syntax::imports::FileImport;
use syntax::program::{
    AliasKind, Attributes, Definition, DefinitionBody, File, TypeAttribute, Visibility,
};
use syntax::types::{Bound, FunctionParameter, Symbol, Type, TypeScheme};

use crate::model::store::Store;
use crate::task::{FileContext, TaskState, resolved_generic_bounds};

pub(super) struct DeclarationFile {
    pub(super) id: u32,
    pub(super) imports: Vec<FileImport>,
    pub(super) items: Vec<Expression>,
}

#[derive(Clone, Copy)]
pub enum PackageSource {
    Prelude,
    TestPrelude,
    GoTypedef,
    Lisette,
}

pub(super) struct PredeclaredPackage {
    pub(super) id: String,
    source: PackageSource,
    files: Vec<DeclarationFile>,
}

pub struct Declarer<'a> {
    state: &'a mut TaskState,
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
        for index in 0..self.files.len() {
            self.for_file(index, declarer, store, &mut phase);
        }
    }

    fn file_count(&self) -> usize {
        self.files.len()
    }

    fn for_file<T>(
        &mut self,
        index: usize,
        declarer: &mut Declarer<'_>,
        store: &mut Store,
        phase: impl FnOnce(&mut Declarer<'_>, &mut Store, &mut [Expression]) -> T,
    ) -> T {
        let package_id = self.id.as_str();
        let file = &mut self.files[index];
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
        })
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
    pub(super) id: String,
    pub(super) files: Vec<DeclarationFile>,
}

impl<'a> Declarer<'a> {
    pub fn new(state: &'a mut TaskState) -> Self {
        Self { state }
    }

    fn with_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.scopes.push(None);
        let result = f(self);
        self.scopes.pop();
        result
    }

    fn with_file_context_mut<T>(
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

    fn without_diagnostics<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let diagnostics_before = self.sink.checkpoint();
        let result = f(self);
        self.sink.rollback(diagnostics_before);
        result
    }

    fn declare_items(&mut self, store: &mut Store, package: &mut PredeclaredPackage) {
        package.for_each_file(self, store, |this, store, items| {
            this.declare_constants(store, items);
        });
        self.declare_type_aliases(store, package);
        package.for_each_file(self, store, |this, store, items| {
            this.retype_annotated_constants(store, items);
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
            self.sink.push(infer::duplicate_definition(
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

    pub(super) fn predeclare_package(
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

    pub(super) fn declare_predeclared_package(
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

fn declared_visibility(syntactic: SyntacticVisibility, in_typedef_file: bool) -> Visibility {
    if syntactic == SyntacticVisibility::Public || in_typedef_file {
        Visibility::Public
    } else {
        Visibility::Private
    }
}

fn normalize_declared_component_types(store: &mut Store, package_id: &str) {
    let Some(package) = store.get_package(package_id) else {
        return;
    };
    let mut changed: Vec<(Symbol, Definition)> = Vec::new();
    for (name, definition) in &package.definitions {
        if !any_component_type(&definition.body, |ty| {
            store.normalized_annotation_type(ty) != *ty
        }) {
            continue;
        }
        let mut updated = definition.clone();
        for_each_component_type(&mut updated.body, |ty| {
            *ty = store.normalized_annotation_type(ty);
        });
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
            .any(|method| predicate(&method.ty.body)),
        _ => false,
    }
}

fn for_each_component_type(body: &mut DefinitionBody, mut action: impl FnMut(&mut Type)) {
    match body {
        DefinitionBody::Struct { fields, .. } => {
            let (StructFields::Record(fields) | StructFields::Tuple(fields)) = fields;
            fields.iter_mut().for_each(|field| action(&mut field.ty));
        }
        DefinitionBody::Enum { variants, .. } => variants
            .into_iter()
            .flat_map(|variant| match &mut variant.fields {
                VariantFields::Unit => [].as_mut_slice(),
                VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
            })
            .for_each(|field| action(&mut field.ty)),
        DefinitionBody::TypeAlias {
            alias: AliasKind::Transparent { target, .. },
            ..
        } => action(target),
        DefinitionBody::Interface { definition } => definition
            .methods
            .values_mut()
            .for_each(|method| action(&mut method.ty.body)),
        _ => {}
    }
}
