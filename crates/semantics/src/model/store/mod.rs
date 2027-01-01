use std::iter;
use std::mem::take;
use std::sync::Arc;
use syntax::collections::DenseMap;
use syntax::constant::evaluation::ConstantSource;
use syntax::type_queries;

use rustc_hash::FxHashMap;

use syntax::ast::{EnumVariant, Expression, StructFieldDefinition, StructKind};
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};
use syntax::program::{
    Definition, DefinitionBody, EnumVariants, EqualityIndex, File, GoMethodPolicy, Interface,
    Method, Methods, Package, TestIndex, UninferredExports, method_for_type, methods_for_type,
    type_has_any_method,
};
use syntax::resolution::CalleeName;
use syntax::types::{CompoundKind, SimpleKind, Symbol, Type, TypeKind, TypeScheme};
use syntax::{EcoString, types};

pub(crate) use crate::model::closed_domain::{ClosedDomain, ClosedMember, DomainValue};

pub(crate) const ENTRY_FILE_ID: u32 = 0;
pub(crate) const PRELUDE_FILE_ID: u32 = 1;

pub(crate) const TEST_PRELUDE_PACKAGE_ID: &str = "**test_prelude";

pub struct PackageContentsMut<'a> {
    pub definitions: &'a mut DenseMap<Symbol, Definition>,
    pub(crate) unsupported_go_symbols: &'a mut FxHashMap<EcoString, String>,
    uninferred_exports: &'a mut Option<UninferredExports>,
}

#[derive(Clone)]
pub struct Store {
    packages: FxHashMap<String, Arc<Package>>,
    file_packages: FxHashMap<u32, String>,
    pub go_package_names: FxHashMap<String, String>,
    next_file_id: u32,
    pub equality_index: EqualityIndex,
    pub(crate) test_index: TestIndex,
    go_method_policy: GoMethodPolicy,
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

impl Store {
    pub fn new() -> Self {
        let prelude_package = Package::new(PRELUDE_PACKAGE_ID);
        let nominal_package = Package::nominal();

        let packages = vec![
            (prelude_package.id.clone(), Arc::new(prelude_package)),
            (nominal_package.id.clone(), Arc::new(nominal_package)),
        ]
        .into_iter()
        .collect();

        Self {
            packages,
            file_packages: FxHashMap::default(),
            go_package_names: Default::default(),
            next_file_id: 2,
            equality_index: Default::default(),
            test_index: Default::default(),
            go_method_policy: GoMethodPolicy::default(),
        }
    }

    pub(crate) fn new_file_id(&mut self) -> u32 {
        let id = self.next_file_id;
        self.next_file_id += 1;
        id
    }

    pub(crate) fn reserve_file_ids(&mut self, count: u32) -> u32 {
        let first = self.next_file_id;
        self.next_file_id += count;
        first
    }

    pub fn store_package(&mut self, package_id: &str, files: Vec<File>) {
        self.add_package(package_id);

        for file in files {
            assert_eq!(file.package_id, package_id);
            self.store_file(file);
        }
    }

    pub(crate) fn store_uninferred_package(
        &mut self,
        package_id: &str,
        files: Vec<File>,
        exports: UninferredExports,
    ) {
        self.store_package(package_id, files);
        if let Some(package) = self.edit_package(package_id) {
            *package.uninferred_exports = Some(exports);
        }
    }

    pub fn store_file(&mut self, file: File) {
        let owner = file.package_id.clone();
        let id = file.id;
        if let Some(previous) = self.file_packages.get(&id)
            && previous != &owner
            && let Some(package) = self.packages.get_mut(previous)
        {
            Arc::make_mut(package).files.remove(&id);
        }
        Arc::make_mut(
            self.packages
                .get_mut(&owner)
                .expect("file owner must exist"),
        )
        .files
        .insert(id, file);
        self.file_packages.insert(id, owner);
    }

    pub fn get_file(&self, file_id: u32) -> Option<&File> {
        self.packages
            .get(self.file_packages.get(&file_id)?)?
            .get_file(file_id)
    }

    fn get_file_mut(&mut self, file_id: u32) -> Option<&mut File> {
        let owner = self.file_packages.get(&file_id)?;
        Arc::make_mut(self.packages.get_mut(owner)?)
            .files
            .get_mut(&file_id)
    }

    pub(crate) fn is_go_typedef_file(&self, file_id: u32) -> bool {
        self.file_packages
            .get(&file_id)
            .is_some_and(|package| is_go_import(package))
            && self.get_file(file_id).is_some_and(File::is_d_lis)
    }

    pub fn packages(&self) -> &FxHashMap<String, Arc<Package>> {
        &self.packages
    }

    pub(crate) fn take_packages(&mut self) -> FxHashMap<String, Arc<Package>> {
        self.file_packages.clear();
        take(&mut self.packages)
    }

    pub(crate) fn take_package(&mut self, id: &str) -> Option<Arc<Package>> {
        let package = self.packages.remove(id)?;
        #[expect(clippy::iter_over_hash_type)]
        for file_id in package.files.keys() {
            self.file_packages.remove(file_id);
        }
        Some(package)
    }

    pub(crate) fn insert_shared_package(&mut self, package: Arc<Package>) {
        self.take_package(&package.id);
        self.file_packages
            .extend(package.files.keys().map(|&id| (id, package.id.clone())));
        self.packages.insert(package.id.clone(), package);
    }

    pub(crate) fn file_items_mut(&mut self, id: u32) -> Option<&mut Vec<Expression>> {
        self.get_file_mut(id).map(|file| &mut file.items)
    }

    pub fn get_package(&self, package_id: &str) -> Option<&Package> {
        self.packages.get(package_id).map(Arc::as_ref)
    }

    pub(crate) fn has(&self, package_id: &str) -> bool {
        self.packages.contains_key(package_id)
    }

    pub(crate) fn uninferred_package_may_export(&self, package_id: &str, member: &str) -> bool {
        self.packages
            .get(package_id)
            .and_then(|package| package.uninferred_exports.as_ref())
            .is_some_and(|exports| exports.may_contain(member))
    }

    pub(crate) fn unsupported_go_symbol(&self, package_id: &str, member: &str) -> Option<&str> {
        self.packages
            .get(package_id)?
            .unsupported_go_symbols
            .get(member)
            .map(String::as_str)
    }

    pub fn add_package(&mut self, package_id: &str) {
        if self.packages.contains_key(package_id) {
            return;
        }

        self.packages
            .insert(package_id.to_string(), Arc::new(Package::new(package_id)));
    }

    pub fn edit_package(&mut self, package_id: &str) -> Option<PackageContentsMut<'_>> {
        let Package {
            id: _,
            files: _,
            definitions,
            unsupported_go_symbols,
            uninferred_exports,
        } = Arc::make_mut(self.packages.get_mut(package_id)?);

        Some(PackageContentsMut {
            definitions,
            unsupported_go_symbols,
            uninferred_exports,
        })
    }

    pub(crate) fn declaration_view(&self) -> Store {
        Store {
            packages: self.packages.clone(),
            file_packages: self.file_packages.clone(),
            go_package_names: self.go_package_names.clone(),
            next_file_id: self.next_file_id,
            equality_index: EqualityIndex::default(),
            test_index: TestIndex::default(),
            go_method_policy: self.go_method_policy.clone(),
        }
    }

    pub fn go_method_policy(&self) -> &GoMethodPolicy {
        &self.go_method_policy
    }

    pub(crate) fn compute_go_method_policy(&mut self) {
        let policy = GoMethodPolicy::compute(
            self.packages
                .values()
                .flat_map(|package| package.definitions.iter()),
        );

        self.go_method_policy = policy;
    }

    pub fn get_definition(&self, qualified_name: &str) -> Option<&Definition> {
        let package_name = self.package_for_qualified_name(qualified_name)?;

        self.get_package(package_name)?
            .definitions
            .get(qualified_name)
    }

    pub(crate) fn is_test_definition(&self, definition: &Definition) -> bool {
        definition
            .name_span
            .and_then(|span| self.get_file(span.file_id))
            .is_some_and(File::is_test)
    }

    pub(crate) fn is_test_file(&self, file_id: u32) -> bool {
        self.get_file(file_id).is_some_and(File::is_test)
    }

    pub fn package_for_qualified_name<'a>(&'a self, qualified_name: &'a str) -> Option<&'a str> {
        types::package_for_qualified_name(qualified_name, |package| {
            self.packages.contains_key(package)
        })
    }

    pub(crate) fn is_const(&self, qualified_name: &str) -> bool {
        self.get_definition(qualified_name)
            .is_some_and(Definition::is_const)
    }

    pub(crate) fn variants_of(&self, qualified_name: &str) -> Option<&EnumVariants> {
        match &self.get_definition(qualified_name)?.body {
            DefinitionBody::Enum { variants, .. } => Some(variants),
            _ => None,
        }
    }

    pub(crate) fn variant_of(
        &self,
        enum_qualified: &str,
        variant_name: &str,
    ) -> Option<&EnumVariant> {
        self.variants_of(enum_qualified)?.by_name(variant_name)
    }

    pub(crate) fn is_variant_constructor(&self, qualified: &str) -> bool {
        let Some((prefix, variant)) = qualified.rsplit_once('.') else {
            return false;
        };
        if self.variant_of(prefix, variant).is_some() {
            return true;
        }
        prefix == PRELUDE_PACKAGE_ID
            && ["prelude.Option", "prelude.Result", "prelude.Partial"]
                .iter()
                .any(|enum_name| self.variant_of(enum_name, variant).is_some())
    }

    pub(crate) fn fields_of(&self, qualified_name: &str) -> Option<&[StructFieldDefinition]> {
        self.get_definition(qualified_name)?.fields()
    }

    pub(crate) fn deep_struct_kind(&self, ty: &Type) -> Option<StructKind> {
        match &self.nominal_definition(ty)?.body {
            DefinitionBody::Struct { fields, .. } => Some(fields.kind()),
            _ => None,
        }
    }

    pub(crate) fn get_type(&self, qualified_name: &str) -> Option<&TypeScheme> {
        self.get_definition(qualified_name)
            .map(|definition| &definition.ty)
    }

    pub(crate) fn get_interface(&self, qualified_name: &str) -> Option<&Interface> {
        match &self.get_definition(qualified_name)?.body {
            DefinitionBody::Interface { definition, .. } => Some(definition),
            _ => None,
        }
    }

    pub(crate) fn definition_has_equals_method(&self, qualified_id: &str) -> bool {
        matches!(
            self.get_definition(qualified_id).map(|d| &d.body),
            Some(DefinitionBody::Struct { methods, .. } | DefinitionBody::Enum { methods, .. })
                if methods.contains_key("equals")
        )
    }

    pub(crate) fn is_interface(&self, ty: &Type) -> bool {
        matches!(ty.kind(), TypeKind::Nominal { id, .. } if self.get_interface(id.as_str()).is_some())
    }

    pub(crate) fn is_nilable_go_type(&self, ty: &Type) -> bool {
        type_queries::is_nilable_go_type(ty, |id| self.get_definition(id))
    }

    pub(crate) fn partial_ok_is_nilable(&self, ty: &Type) -> bool {
        type_queries::partial_ok_is_nilable(ty, |id| self.get_definition(id))
    }

    pub(crate) fn receiver_generic_bounds(
        &self,
        receiver_ty: &Type,
    ) -> Vec<(EcoString, Vec<Type>)> {
        let stripped = receiver_ty.strip_refs();
        let TypeKind::Nominal { id, params, .. } = stripped.kind() else {
            return Vec::new();
        };
        let Some(generics) = self
            .get_definition(id)
            .and_then(|definition| definition.body.generics())
        else {
            return Vec::new();
        };
        let substitution = types::build_substitution_map(generics, params);
        generics
            .iter()
            .zip(params)
            .filter_map(|(generic, param)| {
                let TypeKind::Parameter(name) = param.kind() else {
                    return None;
                };
                let bounds = generic
                    .resolved_bounds()
                    .expect("generic bounds must be resolved before the impl block")
                    .map(|bound| types::substitute(bound, &substitution))
                    .collect();
                Some((name.clone(), bounds))
            })
            .collect()
    }

    pub(crate) fn newtype_underlying(&self, ty: &Type) -> Option<Type> {
        type_queries::newtype_underlying(ty, |id| self.get_definition(id))
    }

    pub(crate) fn underlying_type(&self, ty: &Type) -> Type {
        type_queries::underlying_type(ty, |id| self.get_definition(id))
    }

    pub(crate) fn underlying_simple_kind(&self, ty: &Type) -> Option<SimpleKind> {
        type_queries::underlying_simple_kind(ty, |id| self.get_definition(id))
    }

    pub(crate) fn underlying_numeric_type(&self, ty: &Type) -> Option<Type> {
        type_queries::underlying_numeric_type(ty, |id| self.get_definition(id))
    }

    pub(crate) fn literal_adaptation_target(&self, ty: &Type) -> Option<Type> {
        type_queries::literal_adaptation_target(ty, |id| self.get_definition(id))
    }

    pub(crate) fn is_numeric_compatible_with(&self, left: &Type, right: &Type) -> bool {
        type_queries::is_numeric_compatible_with(left, right, |id| self.get_definition(id))
    }

    pub(crate) fn is_named_numeric_type(&self, ty: &Type) -> bool {
        type_queries::is_named_numeric_type(ty, |id| self.get_definition(id))
    }

    pub(crate) fn has_underlying_numeric_type(&self, ty: &Type) -> bool {
        self.underlying_numeric_type(ty).is_some()
    }

    pub(crate) fn has_byte_or_rune_slice_underlying(&self, ty: &Type) -> bool {
        type_queries::has_byte_or_rune_slice_underlying(ty, |id| self.get_definition(id))
    }

    pub(crate) fn is_orderable(&self, ty: &Type) -> bool {
        type_queries::is_orderable(ty, |id| self.get_definition(id))
    }

    pub(crate) fn satisfies_ordered_constraint(&self, ty: &Type) -> bool {
        type_queries::satisfies_ordered_constraint(ty, |id| self.get_definition(id))
    }

    pub(crate) fn demoted_at_binding(ty: &Type) -> Type {
        ty.carry_spelling(Self::demoted_structure_at_binding(ty), |argument| {
            argument.demoted()
        })
    }

    fn demoted_structure_at_binding(ty: &Type) -> Type {
        match ty.kind() {
            TypeKind::Compound { kind, args, .. } if kind.carries_write_permission() => {
                let args = if args.iter().any(|arg| arg.demotion_changes()) {
                    args.iter().map(|arg| arg.demoted()).collect()
                } else {
                    args.clone()
                };
                TypeKind::Compound {
                    kind: *kind,
                    args,
                    writable: false,
                }
                .into()
            }
            TypeKind::Nominal { .. } => ty.shallow_demoted(),
            _ => ty.clone(),
        }
    }

    pub(crate) fn nominal_declares_writable_components(&self, id: &str) -> bool {
        type_queries::declares_writable_components(id, &|id| self.get_definition(id))
    }

    fn nominal_refuses_write_permission(&self, id: &str) -> bool {
        matches!(
            self.get_definition(id).map(|definition| &definition.body),
            Some(DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. })
        ) && !self.nominal_declares_writable_components(id)
    }

    pub(crate) fn normalized_annotation_type(&self, ty: &Type) -> Type {
        ty.map_children(|child| self.normalized_annotation_type(child))
            .edit_kind_keeping_spelling(|kind| self.normalize_annotation_kind(kind))
    }

    fn normalize_annotation_kind(&self, kind: &mut TypeKind) {
        match kind {
            TypeKind::Compound {
                kind,
                args: arguments,
                writable,
            } => {
                if *kind == CompoundKind::Ref
                    && *writable
                    && let Some((pointee, rest)) = arguments.split_first()
                {
                    *arguments = iter::once(type_queries::writable_ref_pointee(pointee, &|id| {
                        self.get_definition(id)
                    }))
                    .chain(rest.iter().cloned())
                    .collect();
                } else if kind.carries_write_permission()
                    && !*writable
                    && arguments.iter().any(|argument| argument.demotion_changes())
                {
                    *arguments = arguments
                        .iter()
                        .map(|argument| argument.demoted())
                        .collect();
                }
            }
            TypeKind::Nominal { id, writable, .. } => {
                *writable &= !self.nominal_refuses_write_permission(id.as_str());
            }
            TypeKind::Simple(_)
            | TypeKind::ImportNamespace(_)
            | TypeKind::Function(_)
            | TypeKind::Var { .. }
            | TypeKind::Uninferred
            | TypeKind::Parameter(_)
            | TypeKind::Never
            | TypeKind::Tuple(_)
            | TypeKind::Array { .. }
            | TypeKind::Error(_)
            | TypeKind::ReceiverPlaceholder => {}
        }
    }

    pub(crate) fn method_signatures_conflict(&self, left: &Type, right: &Type) -> bool {
        self.normalized_annotation_type(left) != self.normalized_annotation_type(right)
    }
    pub(crate) fn resolve_to_function_type(&self, ty: &Type) -> Option<Type> {
        type_queries::resolve_to_function_type(ty, |id| self.get_definition(id))
    }

    pub(crate) fn alias_chain<'a>(&'a self, ty: &'a Type) -> Vec<&'a Symbol> {
        let mut chain = Vec::new();
        let mut spelling = ty.spelling();
        while let Some(current) = spelling {
            chain.push(&current.alias);
            spelling = self
                .get_definition(&current.alias)
                .and_then(Definition::alias_target)
                .and_then(Type::spelling);
        }
        chain
    }

    pub(crate) fn nominal_name(&self, qualified_name: &str) -> Option<Symbol> {
        self.get_definition(qualified_name)?
            .ty
            .body
            .nominal_id()
            .cloned()
    }

    pub(crate) fn nominal_definition(&self, ty: &Type) -> Option<&Definition> {
        self.get_definition(ty.get_qualified_id()?)
    }

    pub(crate) fn get_own_methods(&self, qualified_name: &str) -> Option<&Methods> {
        self.get_definition(qualified_name)?.methods()
    }

    pub(crate) fn callee_type(&self, name: &CalleeName) -> Option<&TypeScheme> {
        match name {
            CalleeName::Definition(definition) => {
                self.get_definition(definition).map(|declared| &declared.ty)
            }
            CalleeName::Method(method) => self
                .get_method(&method.owner, &method.name)
                .map(|declared| &declared.ty),
        }
    }

    pub(crate) fn get_method(&self, qualified_type: &str, method: &str) -> Option<&Method> {
        let methods = self.get_own_methods(qualified_type)?;
        methods.get(method).or_else(|| {
            methods
                .values()
                .find(|candidate| candidate.source_name == method)
        })
    }

    pub(crate) fn is_ufcs_method(&self, qualified_type: &str, method: &str) -> bool {
        self.get_definition(qualified_type)
            .is_some_and(|definition| definition.is_ufcs_method(qualified_type, method))
    }

    pub(crate) fn is_interpolatable(&self, ty: &Type) -> bool {
        let TypeKind::Nominal { id, .. } = ty.kind() else {
            return true;
        };
        let Some(definition) = self.get_definition(id.as_str()) else {
            return true;
        };
        if !matches!(
            definition.body,
            DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. }
        ) {
            return true;
        }
        self.is_foreign_definition(definition, id.as_str())
            || self.has_stringer(definition, id.as_str())
    }

    fn is_foreign_definition(&self, definition: &Definition, qualified_name: &str) -> bool {
        if let Some(package) = self.package_for_qualified_name(qualified_name)
            && (package == PRELUDE_PACKAGE_ID || is_go_import(package))
        {
            return true;
        }
        definition
            .name_span
            .and_then(|span| self.get_file(span.file_id))
            .is_some_and(File::is_d_lis)
    }

    fn has_stringer(&self, definition: &Definition, qualified_name: &str) -> bool {
        if definition.is_pointer_backed_newtype() {
            return false;
        }
        if definition.is_display() {
            return true;
        }
        let Some(methods) = self.get_own_methods(qualified_name) else {
            return false;
        };
        ["string", "String"].iter().any(|name| {
            methods
                .get(*name)
                .is_some_and(|method| method.ty.body.is_stringer_signature(|ty| ty.clone()))
                && !definition.is_ufcs_method(qualified_name, name)
        })
    }

    pub(crate) fn get_all_methods(&self, ty: &Type) -> Methods {
        methods_for_type(ty, &FxHashMap::default(), |id| self.get_definition(id))
    }

    pub(crate) fn get_method_for_type(&self, ty: &Type, name: &str) -> Option<Method> {
        method_for_type(
            ty,
            &FxHashMap::default(),
            |id| self.get_definition(id),
            name,
        )
    }

    pub(crate) fn type_has_any_method(&self, ty: &Type) -> bool {
        type_has_any_method(ty, |id| self.get_definition(id))
    }
}

impl ConstantSource for Store {
    fn definition(&self, qualified_name: &str) -> Option<&Definition> {
        self.get_definition(qualified_name)
    }
}
