use std::iter;
use std::mem::take;
use std::sync::Arc;
use syntax::collections::DenseMap;
use syntax::constant::ConstantSource;

use rustc_hash::FxHashMap;

use syntax::ast::{EnumVariant, Expression, StructFieldDefinition, StructKind};
use syntax::program::{
    Definition, DefinitionBody, EnumVariants, EqualityIndex, File, GoMethodPolicy, Interface,
    Method, Methods, PRELUDE_PACKAGE_ID, Package, TestIndex, UninferredExports, is_go_import,
    method_for_type, methods_for_type, type_has_any_method,
};
use syntax::types::{CompoundKind, SimpleKind, Symbol, Type};
use syntax::{EcoString, types};

pub use crate::model::closed_domain::{ClosedDomain, ClosedMember, DomainValue};
pub use syntax::ENTRY_PACKAGE_ID;

#[cfg(test)]
mod clone_tests;
#[cfg(test)]
mod closed_domain_tests;
pub const ENTRY_FILE_ID: u32 = 0;
pub(crate) const PRELUDE_FILE_ID: u32 = 1;

/// Synthetic, internal package id. The `**` prefix is reserved: imports beginning with
/// it are rejected during package-graph processing, so no user package can collide here.
pub(crate) const TEST_PRELUDE_PACKAGE_ID: &str = "**test_prelude";

pub struct PackageMetadataMut<'a> {
    pub definitions: &'a mut DenseMap<Symbol, Definition>,
    pub unsupported_go_symbols: &'a mut FxHashMap<EcoString, String>,
    pub uninferred_exports: &'a mut Option<UninferredExports>,
}

#[derive(Clone)]
pub struct Store {
    /// `Arc` so registration workers share a read view; [`Arc::make_mut`]
    /// writes stay zero-copy while a package has a single owner.
    packages: FxHashMap<String, Arc<Package>>,
    /// Avoids scanning every package on the hot file-lookup path (see #1227).
    file_packages: FxHashMap<u32, String>,
    /// Go package ID -> package name from the typedef `// Package:` directive.
    pub go_package_names: FxHashMap<String, String>,
    /// File ID counter. Starts at 2 because 0 is reserved for entry, 1 for prelude.
    next_file_id: u32,
    pub equality_index: EqualityIndex,
    pub test_index: TestIndex,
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
            next_file_id: 2, // 0 = entrypoint, 1 = prelude
            equality_index: Default::default(),
            test_index: Default::default(),
            go_method_policy: GoMethodPolicy::default(),
        }
    }

    pub fn new_file_id(&mut self) -> u32 {
        let id = self.next_file_id;
        self.next_file_id += 1;
        id
    }

    pub(crate) fn reserve_file_ids(&mut self, count: u32) -> u32 {
        let first = self.next_file_id;
        self.next_file_id += count;
        first
    }

    /// Creates the entry package (empty for a library, whose root files load as siblings).
    pub(crate) fn init_entry_package(&mut self) {
        self.add_package(ENTRY_PACKAGE_ID);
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

    pub fn packages(&self) -> &FxHashMap<String, Arc<Package>> {
        &self.packages
    }

    pub fn take_packages(&mut self) -> FxHashMap<String, Arc<Package>> {
        self.file_packages.clear();
        take(&mut self.packages)
    }

    pub(crate) fn take_package(&mut self, id: &str) -> Option<Arc<Package>> {
        let package = self.packages.remove(id)?;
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

    pub fn edit_package(&mut self, package_id: &str) -> Option<PackageMetadataMut<'_>> {
        let Package {
            id: _,
            files: _,
            definitions,
            unsupported_go_symbols,
            uninferred_exports,
        } = Arc::make_mut(self.packages.get_mut(package_id)?);
        Some(PackageMetadataMut {
            definitions,
            unsupported_go_symbols,
            uninferred_exports,
        })
    }

    /// Inserts a worker-built package (e.g. cache-decoded).
    pub(crate) fn insert_prebuilt_package(&mut self, package: Package) {
        self.insert_shared_package(Arc::new(package));
    }

    /// `Arc`-bump snapshot for a registration worker, which inserts its own
    /// detached package before use.
    pub(crate) fn registration_view(&self) -> Store {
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
            |id| self.get_definition(id),
        );
        self.go_method_policy = policy;
    }

    pub fn get_definition(&self, qualified_name: &str) -> Option<&Definition> {
        let package_name = self.package_for_qualified_name(qualified_name)?;

        self.get_package(package_name)?
            .definitions
            .get(qualified_name)
    }

    /// Whether a definition was declared in a `.test.lis` file. Production
    /// contexts must not resolve such definitions.
    pub fn is_test_definition(&self, definition: &Definition) -> bool {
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

    pub fn variants_of(&self, qualified_name: &str) -> Option<&EnumVariants> {
        match &self.get_definition(qualified_name)?.body {
            DefinitionBody::Enum { variants, .. } => Some(variants),
            _ => None,
        }
    }

    pub fn variant_of(&self, enum_qualified: &str, variant_name: &str) -> Option<&EnumVariant> {
        self.variants_of(enum_qualified)?.by_name(variant_name)
    }

    pub(crate) fn is_nominal_defined_type(&self, qualified_name: &str) -> bool {
        match self.get_definition(qualified_name) {
            Some(def) => def.is_newtype(),
            None => false,
        }
    }

    pub(crate) fn fields_of(&self, qualified_name: &str) -> Option<&[StructFieldDefinition]> {
        self.get_definition(qualified_name)?.fields()
    }

    pub fn struct_kind(&self, qualified_name: &str) -> Option<StructKind> {
        match &self.get_definition(qualified_name)?.body {
            DefinitionBody::Struct { fields, .. } => Some(fields.kind()),
            _ => None,
        }
    }

    pub fn deep_struct_kind(&self, ty: &Type) -> Option<StructKind> {
        self.struct_kind(self.unaliased(ty).into_type().get_qualified_id()?)
    }

    pub(crate) fn get_type(&self, qualified_name: &str) -> Option<&Type> {
        self.get_definition(qualified_name)
            .map(|definition| &definition.ty)
    }

    pub fn get_interface(&self, qualified_name: &str) -> Option<&Interface> {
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

    pub fn is_interface(&self, ty: &Type) -> bool {
        matches!(ty, Type::Nominal { id, .. } if self.get_interface(id.as_str()).is_some())
    }

    pub fn interface_of(&self, ty: &Type) -> Option<Type> {
        let unaliased = self.unaliased(ty).into_type();
        self.is_interface(&unaliased).then_some(unaliased)
    }

    pub fn is_nilable_go_type(&self, ty: &Type) -> bool {
        types::is_nilable_go_type(ty, |id| self.get_definition(id))
    }

    pub fn partial_ok_is_nilable(&self, ty: &Type) -> bool {
        types::partial_ok_is_nilable(ty, |id| self.get_definition(id))
    }

    pub fn receiver_generic_context(&self, receiver_ty: &Type) -> Vec<(EcoString, Vec<Type>)> {
        let stripped = receiver_ty.strip_refs();
        let Type::Nominal { id, params, .. } = &stripped else {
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
                let Type::Parameter(name) = param else {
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

    pub fn receiver_shape(&self, ty: &Type) -> Type {
        types::receiver_shape(ty, |id| self.get_definition(id))
    }

    pub fn underlying_type(&self, ty: &Type) -> Option<Type> {
        types::underlying_type(ty, |id| self.get_definition(id))
    }

    pub fn peel_underlying(&self, ty: &Type) -> Type {
        types::peel_underlying(ty, |id| self.get_definition(id))
    }

    pub fn underlying_simple_kind(&self, ty: &Type) -> Option<SimpleKind> {
        types::underlying_simple_kind(ty, |id| self.get_definition(id))
    }

    pub fn underlying_numeric_type(&self, ty: &Type) -> Option<Type> {
        types::underlying_numeric_type(ty, |id| self.get_definition(id))
    }

    pub fn literal_adaptation_target(&self, ty: &Type) -> Option<Type> {
        types::literal_adaptation_target(ty, |id| self.get_definition(id))
    }

    pub fn is_numeric_compatible_with(&self, left: &Type, right: &Type) -> bool {
        types::is_numeric_compatible_with(left, right, |id| self.get_definition(id))
    }

    pub fn is_aliased_numeric_type(&self, ty: &Type) -> bool {
        types::is_aliased_numeric_type(ty, |id| self.get_definition(id))
    }

    pub fn has_underlying_numeric_type(&self, ty: &Type) -> bool {
        self.underlying_numeric_type(ty).is_some()
    }

    pub fn has_underlying_rune(&self, ty: &Type) -> bool {
        self.underlying_numeric_type(ty)
            .is_some_and(|ty| ty.is_rune())
    }

    pub fn has_underlying_byte(&self, ty: &Type) -> bool {
        self.underlying_numeric_type(ty)
            .is_some_and(|ty| ty.is_simple(SimpleKind::Byte) || ty.is_simple(SimpleKind::Uint8))
    }

    pub fn has_byte_or_rune_slice_underlying(&self, ty: &Type) -> bool {
        types::has_byte_or_rune_slice_underlying(ty, |id| self.get_definition(id))
    }

    pub fn is_orderable(&self, ty: &Type) -> bool {
        types::is_orderable(ty, |id| self.get_definition(id))
    }

    pub fn satisfies_ordered_constraint(&self, ty: &Type) -> bool {
        types::satisfies_ordered_constraint(ty, |id| self.get_definition(id))
    }

    pub fn resolves_to_unknown(&self, ty: &Type) -> bool {
        types::resolves_to_unknown(ty, |id| self.get_definition(id))
    }

    pub fn resolves_to_unit(&self, ty: &Type) -> bool {
        types::resolves_to_unit(ty, |id| self.get_definition(id))
    }

    pub fn contains_unknown(&self, ty: &Type) -> bool {
        types::contains_unknown(ty, |id| self.get_definition(id))
    }

    pub fn contains_write_permission(&self, ty: &Type) -> bool {
        types::contains_write_permission(ty, |id| self.get_definition(id))
    }

    pub fn parameter_grants_write(&self, ty: &Type) -> bool {
        types::parameter_grants_write(ty, |id| self.get_definition(id))
    }

    pub fn demoted(&self, ty: &Type) -> Type {
        types::demoted(ty, &|id| self.get_definition(id))
    }

    pub fn demotion_changes(&self, ty: &Type) -> bool {
        types::demotion_changes(ty, &|id| self.get_definition(id))
    }

    /// Binding demotion: the top-level hop and the nominal flag only.
    pub fn demoted_at_binding(&self, ty: &Type) -> Type {
        match ty {
            Type::Compound { kind, args, .. } if kind.carries_write_permission() => {
                let args = if args.iter().any(|arg| self.demotion_changes(arg)) {
                    args.iter().map(|arg| self.demoted(arg)).collect()
                } else {
                    args.clone()
                };
                Type::Compound {
                    kind: *kind,
                    args,
                    writable: false,
                }
            }
            Type::Nominal { id, params, .. } => {
                let cleared = Type::Nominal {
                    id: id.clone(),
                    params: params.clone(),
                    writable: false,
                };
                let peeled = self.unaliased(&cleared).into_type();
                if peeled == cleared {
                    return cleared;
                }
                let demoted = self.demoted_at_binding(&peeled);
                if demoted == peeled { cleared } else { demoted }
            }
            other => other.clone(),
        }
    }

    pub fn nominal_declares_writable_components(&self, id: &str) -> bool {
        types::declares_writable_components(id, &|id| self.get_definition(id))
    }

    /// The conversion path demotes a refused qualifier once the body exists.
    fn nominal_refuses_write_permission(&self, id: &str) -> bool {
        matches!(
            self.get_definition(id).map(|definition| &definition.body),
            Some(DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. })
        ) && !self.nominal_declares_writable_components(id)
    }

    /// Canonical form for a type built from an annotation.
    pub fn normalized_annotation_type(
        &self,
        ty: &Type,
        aliases: &mut FxHashMap<Type, Type>,
    ) -> Type {
        let mut mapped = ty.map_children(|child| self.normalized_annotation_type(child, aliases));
        match &mut mapped {
            Type::Compound {
                kind,
                args: arguments,
                writable,
            } => {
                if *kind == CompoundKind::Ref && *writable {
                    if let Some((pointee, rest)) = arguments.split_first() {
                        *arguments = iter::once(types::writable_ref_pointee(pointee, &|id| {
                            self.get_definition(id)
                        }))
                        .chain(rest.iter().cloned())
                        .collect();
                    }
                } else if kind.carries_write_permission()
                    && !*writable
                    && arguments
                        .iter()
                        .any(|argument| self.demotion_changes(argument))
                {
                    *arguments = arguments
                        .iter()
                        .map(|argument| self.demoted(argument))
                        .collect();
                }
            }
            Type::Nominal { .. } if self.unaliased_cached(ty, aliases).into_type().is_never() => {
                return Type::Never;
            }
            Type::Nominal { id, writable, .. } => {
                *writable &= !self.nominal_refuses_write_permission(id.as_str());
            }
            Type::Simple(_)
            | Type::ImportNamespace(_)
            | Type::Function(_)
            | Type::Var { .. }
            | Type::Uninferred
            | Type::Ignored
            | Type::Forall { .. }
            | Type::Parameter(_)
            | Type::Never
            | Type::Tuple(_)
            | Type::Array { .. }
            | Type::Error(_)
            | Type::ReceiverPlaceholder => {}
        }
        mapped
    }

    pub fn resolve_to_function_type(&self, ty: &Type) -> Option<Type> {
        types::resolve_to_function_type(ty, |id| self.get_definition(id))
    }

    pub fn peel_refs_and_aliases(&self, ty: &Type) -> (Type, bool) {
        (self.receiver_shape(ty), self.is_reference(ty))
    }

    pub fn is_reference(&self, ty: &Type) -> bool {
        types::is_reference(ty, |id| self.get_definition(id))
    }

    pub fn points_to_ref(&self, ty: &Type) -> bool {
        types::points_to_ref(ty, |id| self.get_definition(id))
    }

    pub fn is_option_or_result(&self, ty: &Type) -> bool {
        types::is_option_or_result(ty, |id| self.get_definition(id))
    }

    /// The definition that a type names, after following aliases.
    pub(crate) fn resolved_definition(&self, ty: &Type) -> Option<&Definition> {
        let ty = match ty {
            Type::Forall { body, .. } => body,
            other => other,
        };
        self.get_definition(self.unaliased(ty).into_type().get_qualified_id()?)
    }

    pub fn get_own_methods(&self, qualified_name: &str) -> Option<&Methods> {
        self.get_definition(qualified_name)?.methods()
    }

    pub fn get_method(&self, qualified_type: &str, method: &str) -> Option<&Method> {
        let methods = self.get_own_methods(qualified_type)?;
        methods.get(method).or_else(|| {
            methods
                .values()
                .find(|candidate| candidate.source_name == method)
        })
    }

    pub fn is_ufcs_method(&self, qualified_type: &str, method: &str) -> bool {
        self.get_definition(qualified_type)
            .is_some_and(|definition| definition.is_ufcs_method(method))
    }

    pub fn is_interpolatable(&self, ty: &Type) -> bool {
        let peeled = self.unaliased(ty).into_type();
        let Type::Nominal { id, .. } = &peeled else {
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
        if self.is_pointer_backed_newtype(definition) {
            return false;
        }
        if definition.is_display() {
            return true;
        }
        let Some(methods) = self.get_own_methods(qualified_name) else {
            return false;
        };
        ["string", "String"].iter().any(|name| {
            methods.get(*name).is_some_and(|method| {
                method
                    .ty
                    .is_stringer_signature(|ty| self.unaliased(ty).into_type())
            }) && !definition.is_ufcs_method(name)
        })
    }

    fn is_pointer_backed_newtype(&self, definition: &Definition) -> bool {
        definition.is_pointer_backed_newtype(|id| self.get_definition(id))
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
