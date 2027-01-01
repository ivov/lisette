use crate::lookup::facts::callables::CallableDeclaration;
use crate::lookup::facts::definition_key::{DeclaredName, known_definition, type_query_lookup};
use crate::lookup::facts::queries::{is_clone_container, is_native_shape};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import, is_prelude_symbol};
use syntax::program::{
    CallOperation, CheckedExpression, CheckedValueUse, EqualityRecipe, FieldSelection,
    GoReturnForm, PatternPosition, ValueUseKey, go_return_form, interface_declares_any_method,
};
use syntax::resolution::CalleeName;
use syntax::type_queries;

use crate::target::ir::values::Stability;
use ecow::EcoString;
use syntax::ast::{BindingId, Expression, Span};
use syntax::imports::{ImportKey, unaliased_binding_name};
use syntax::package_id::PackageId;
use syntax::program::{AliasKind, Definition, DefinitionBody, EmitInput, Method};
use syntax::resolution::NativeTypeKind;
use syntax::types;
use syntax::types::{CompoundKind, RangeKind, SimpleKind};
use syntax::types::{Symbol, Type};

use crate::lookup::facts::catalog::{GoAbiCatalog, GoSlotDescriptor};
use crate::lookup::facts::context::LineIndex;
use crate::lookup::facts::context::SharedEmitContext;
use crate::target::ir::prelude::is_prelude_container_type;
use crate::target::names::go_name::{self, GoExport};
use crate::target::types::enum_layout::{EnumForm, EnumLayout};
use syntax::types::TypeKind;

#[derive(Clone)]
pub(crate) struct EmitFacts<'a> {
    input: &'a EmitInput,
    shared: &'a SharedEmitContext<'a>,
    current_package: PackageId,
    unexported_types: Arc<FxHashSet<Symbol>>,
}

pub(crate) enum IndexedForm<'e> {
    Element,
    LiteralRange(LiteralRange<'e>),
    StoredRange(RangeKind),
}

#[derive(Clone, Copy)]
pub(crate) struct LiteralRange<'e> {
    pub(crate) start: Option<&'e Expression>,
    pub(crate) end: Option<&'e Expression>,
    pub(crate) inclusive: bool,
}

impl<'e> LiteralRange<'e> {
    pub(crate) fn of(expression: &'e Expression) -> Option<Self> {
        let Expression::Range {
            start,
            end,
            inclusive,
            ..
        } = expression
        else {
            return None;
        };
        Some(Self {
            start: start.as_deref(),
            end: end.as_deref(),
            inclusive: *inclusive,
        })
    }
}

impl<'a> EmitFacts<'a> {
    pub(crate) fn new(
        input: &'a EmitInput,
        shared: &'a SharedEmitContext<'a>,
        current_package: PackageId,
    ) -> Self {
        Self {
            input,
            shared,
            current_package,
            unexported_types: Arc::default(),
        }
    }

    pub(crate) fn with_unexported_types(self, unexported_types: FxHashSet<Symbol>) -> Self {
        Self {
            unexported_types: Arc::new(unexported_types),
            ..self
        }
    }

    pub(crate) fn is_exposed_private_type(&self, type_id: &str) -> bool {
        self.input.exposed_private_types.contains(type_id)
    }

    pub(crate) fn type_export(&self, type_id: &str) -> GoExport {
        if self.unexported_types.contains(type_id) {
            GoExport::Unexported
        } else {
            GoExport::Exported
        }
    }

    pub(crate) fn type_go_name(&self, type_id: &str) -> String {
        go_name::declared_type_go_name(type_id, self.type_export(type_id)).into_owned()
    }

    pub(crate) fn type_member_go_name(&self, package: &str, name: &str) -> String {
        if package == PRELUDE_PACKAGE_ID || is_go_import(package) {
            go_name::escape_keyword(name).into_owned()
        } else {
            self.type_go_name(&Symbol::from_parts(package, name))
        }
    }

    pub(crate) fn enum_tag_type(&self, enum_id: &str) -> String {
        go_name::enum_tag_type(enum_id, self.type_export(enum_id))
    }

    pub(crate) fn enum_tag_constant(&self, enum_id: &str, variant_name: &str) -> String {
        let tag_type =
            (self.enum_form(enum_id) == EnumForm::Struct).then(|| self.enum_tag_type(enum_id));
        go_name::enum_tag_constant(
            enum_id,
            variant_name,
            self.type_export(enum_id),
            tag_type.as_deref(),
        )
    }

    pub(crate) fn enum_make_function(&self, enum_id: &str, variant_name: &str) -> String {
        go_name::enum_make_function(enum_id, variant_name, self.type_export(enum_id))
    }

    pub(crate) fn package_for_qualified_name<'b>(&self, id: &'b str) -> Option<&'b str>
    where
        'a: 'b,
    {
        types::package_for_qualified_name(id, |package| self.input.go_package_ids.contains(package))
    }

    pub(crate) fn callable(&self, name: &CalleeName) -> CallableDeclaration<'a> {
        match name {
            CalleeName::Definition(id) => CallableDeclaration::Definition(self.definition(id)),
            CalleeName::Method(method) => {
                CallableDeclaration::Method(self.known_method(&method.owner, &method.name))
            }
        }
    }

    pub(crate) fn definition(&self, id: &Symbol) -> &'a Definition {
        known_definition(&self.input.definitions, id)
    }

    pub(crate) fn find_definition(&self, id: &str) -> Option<&'a Definition> {
        self.input.definitions.get(id)
    }

    pub(crate) fn type_query_lookup(&self) -> impl Copy + Fn(&str) -> Option<&'a Definition> + 'a {
        type_query_lookup(&self.input.definitions)
    }

    pub(crate) fn call_operation(&self, expression: &Expression) -> Option<&'a CallOperation> {
        let Expression::Call {
            expression: callee, ..
        } = expression
        else {
            return None;
        };

        Some(&self.checked(callee).callee().operation)
    }

    pub(crate) fn checked<'e>(&self, expression: &'e Expression) -> CheckedExpression<'e, 'a> {
        self.input.checked_bodies.occurrence(expression)
    }

    pub(crate) fn indexed_form<'e>(&self, index: &'e Expression) -> IndexedForm<'e> {
        if let Some(range) = LiteralRange::of(index) {
            return IndexedForm::LiteralRange(range);
        }
        match self.checked(index).range_kind() {
            Some(kind) => IndexedForm::StoredRange(kind),
            None => IndexedForm::Element,
        }
    }

    pub(crate) fn value_use_slot(&self, expression: &Expression) -> Option<&'a Type> {
        expression.value_type()?;
        let value_use = self
            .input
            .checked_bodies
            .value_use(&ValueUseKey::value(expression))
            .expect("the checker records the use of every value");
        Some(&value_use.slot)
    }

    pub(crate) fn value_uses(
        &self,
    ) -> impl Iterator<Item = (&'a ValueUseKey, &'a CheckedValueUse)> {
        self.input.checked_bodies.uses()
    }

    pub(crate) fn is_interface_pattern(&self, pattern: Span) -> bool {
        matches!(
            self.input.pattern_positions.position(pattern),
            PatternPosition::Interface(_)
        )
    }

    pub(crate) fn pattern_field(&self, name_span: Span) -> &'a FieldSelection {
        self.input.checked_bodies.pattern_field(name_span)
    }

    pub(crate) fn variant_pattern_fields(&self, pattern_span: Span) -> Vec<&'a FieldSelection> {
        self.input
            .checked_bodies
            .variant_pattern_fields(pattern_span)
    }

    pub(crate) fn method(&self, owner: &Symbol, name: &str) -> Option<&'a Method> {
        self.definition(owner).methods()?.get(name)
    }

    pub(crate) fn known_method(&self, owner: &Symbol, name: &str) -> &'a Method {
        self.method(owner, name)
            .unwrap_or_else(|| panic!("internal error: `{owner}` has no method `{name}`"))
    }

    pub(crate) fn alias_emits_nothing(&self, name: DeclaredName<'_>) -> bool {
        self.type_parameter_alias_index(&self.qualified_current(name))
            .is_some()
    }

    pub(crate) fn type_parameter_alias_index(&self, id: &Symbol) -> Option<usize> {
        self.type_parameter_alias_index_inner(id, &mut FxHashSet::default())
    }

    fn type_parameter_alias_index_inner(
        &self,
        id: &Symbol,
        visiting: &mut FxHashSet<Symbol>,
    ) -> Option<usize> {
        let DefinitionBody::TypeAlias {
            generics,
            alias: AliasKind::Transparent { target, .. },
            ..
        } = &self.definition(id).body
        else {
            return None;
        };

        if !visiting.insert(id.clone()) {
            return None;
        }
        let mut target = target;
        while let TypeKind::Nominal { id, params, .. } = target.kind() {
            let index = self.type_parameter_alias_index_inner(id, visiting)?;
            target = params.get(index)?;
        }
        visiting.remove(id);
        let TypeKind::Parameter(name) = target.kind() else {
            return None;
        };
        generics.iter().position(|generic| generic.name == *name)
    }

    pub(crate) fn underlying_simple_kind(&self, ty: &Type) -> Option<SimpleKind> {
        type_queries::underlying_simple_kind(ty, self.type_query_lookup())
    }

    pub(crate) fn is_lisette_enum(&self, ty: &Type) -> bool {
        type_queries::is_lisette_enum(ty, self.type_query_lookup())
    }

    pub(crate) fn nominal_zero(&self, ty: &Type) -> NominalZero {
        let TypeKind::Nominal { id, params, .. } = ty.kind() else {
            return NominalZero::Opaque;
        };
        let go_import = is_go_import(id.as_str());
        if id == "prelude.Option" {
            return NominalZero::OptionNone {
                payload: params.first().cloned(),
            };
        }
        if go_import && (self.is_interface(ty) || self.resolve_to_function_type(ty).is_some()) {
            return NominalZero::GoZero;
        }
        if !go_import && matches!(self.definition(id).body, DefinitionBody::Enum { .. }) {
            return NominalZero::LisetteEnum;
        }
        if let Some(underlying) = self.newtype_field_type(ty) {
            return NominalZero::Newtype(underlying);
        }
        if go_import {
            return NominalZero::GoImported;
        }
        if let Some(fields) = self.struct_fields(ty) {
            return NominalZero::Struct(fields);
        }
        NominalZero::Opaque
    }

    fn fields_keep_go_zero(&self, fields: &[(EcoString, FieldSelection)]) -> bool {
        fields
            .iter()
            .all(|(_, selection)| self.go_zero_is_lisette_zero(&selection.field_ty()))
    }

    pub(crate) fn go_zero_is_lisette_zero(&self, ty: &Type) -> bool {
        match ty.kind() {
            TypeKind::Simple(_) | TypeKind::Parameter(_) => true,
            TypeKind::Compound { kind, .. } => {
                matches!(kind, CompoundKind::Slice | CompoundKind::EnumeratedSlice)
            }
            TypeKind::Tuple(elements) => elements.iter().all(|e| self.go_zero_is_lisette_zero(e)),
            TypeKind::Array { length, element } => {
                *length == 0 || self.go_zero_is_lisette_zero(element)
            }
            TypeKind::Nominal { .. } => match self.nominal_zero(ty) {
                NominalZero::OptionNone { .. } | NominalZero::GoZero | NominalZero::LisetteEnum => {
                    true
                }
                NominalZero::Newtype(underlying) => self.go_zero_is_lisette_zero(&underlying),
                NominalZero::Struct(fields) => self.fields_keep_go_zero(&fields),
                NominalZero::GoImported => self
                    .struct_fields(ty)
                    .is_some_and(|fields| self.fields_keep_go_zero(&fields)),
                NominalZero::Opaque => false,
            },
            TypeKind::ImportNamespace(_)
            | TypeKind::Function(_)
            | TypeKind::Var { .. }
            | TypeKind::Uninferred
            | TypeKind::Never
            | TypeKind::Error(_)
            | TypeKind::ReceiverPlaceholder => false,
        }
    }

    pub(crate) fn converts(&self, expression: &Expression) -> bool {
        self.checked(expression).value_use().adaptation.converts()
    }

    pub(crate) fn peel_go_alias(&self, ty: &Type) -> Type {
        let mut current = ty.clone();
        let mut seen: FxHashSet<Symbol> = FxHashSet::default();
        while let Some(spelling) = current.spelling() {
            if self.declares_go_function_type(&current) || !seen.insert(spelling.alias.clone()) {
                break;
            }
            let Some(target) = self
                .definition(&spelling.alias)
                .instantiate_alias_target(&spelling.args, current.is_writable())
            else {
                break;
            };
            current = target.clone();
        }
        current
    }

    pub(crate) fn without_go_aliases(&self, ty: &Type) -> Type {
        self.peel_go_alias(ty)
            .map_children(|child| self.without_go_aliases(child))
    }

    pub(crate) fn is_transparent_alias(&self, ty: &Type) -> bool {
        ty.spelling().is_some() && self.peel_go_alias(ty).spelling().is_none()
    }

    pub(crate) fn is_lisette_named_function_type(&self, ty: &Type) -> bool {
        let TypeKind::Nominal { id, .. } = ty.kind() else {
            return false;
        };
        !is_go_import(id)
            && (self.type_query_lookup())(id.as_str())
                .and_then(Definition::newtype_field)
                .is_some_and(Type::is_function)
    }

    pub(crate) fn accepts_any_value(&self, slot: &Type) -> bool {
        slot.is_unknown()
            || (self.is_interface(slot)
                && !interface_declares_any_method(slot, self.type_query_lookup()))
    }

    pub(crate) fn is_go_named_function_type(&self, ty: &Type) -> bool {
        self.declares_go_function_type(&self.peel_go_alias(ty))
    }

    fn declares_go_function_type(&self, ty: &Type) -> bool {
        let named = match (ty.spelling(), ty.kind()) {
            (Some(spelling), _) => &spelling.alias,
            (None, TypeKind::Nominal { id, .. }) => id,
            (None, _) => return false,
        };
        is_go_import(named) && self.resolve_to_function_type(ty).is_some()
    }

    pub(crate) fn same_type(&self, left: &Type, right: &Type) -> bool {
        self.without_go_aliases(left)
            .same_spelling_as(&self.without_go_aliases(right))
    }

    pub(crate) fn same_types(&self, left: &[Type], right: &[Type]) -> bool {
        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(left, right)| self.same_type(left, right))
    }

    pub(crate) fn go_return_form(&self, ty: &Type) -> GoReturnForm {
        go_return_form(ty, self.type_query_lookup())
    }

    pub(crate) fn is_reference_underneath(&self, ty: &Type) -> bool {
        self.underlying_type(ty).is_ref()
    }

    pub(crate) fn is_function_underneath(&self, ty: &Type) -> bool {
        self.underlying_type(ty).is_function()
    }

    pub(crate) fn is_map_underneath(&self, ty: &Type) -> bool {
        is_native_shape(&self.underlying_type(ty), NativeTypeKind::Map)
    }

    pub(crate) fn may_arrive_in_adapter(&self, ty: &Type) -> bool {
        let target = ty.strip_refs().without_spelling();
        matches!(target.kind(), TypeKind::Nominal { .. }) && !self.accepts_any_value(&target)
    }

    pub(crate) fn is_interface(&self, ty: &Type) -> bool {
        type_queries::as_interface(ty, self.type_query_lookup()).is_some()
    }

    pub(crate) fn is_nilable_go_type(&self, ty: &Type) -> bool {
        is_nilable_go_type(&self.input.definitions, ty)
    }

    pub(crate) fn nil_can_mean_absent(&self, ty: &Type) -> bool {
        type_queries::nil_can_mean_absent(ty, self.type_query_lookup())
    }

    pub(crate) fn go_nil_form(&self, ty: &Type) -> type_queries::GoNilForm {
        type_queries::go_nil_form(ty, self.type_query_lookup())
    }

    pub(in crate::lookup::facts) fn underlying_type(&self, ty: &Type) -> Type {
        type_queries::underlying_type(ty, self.type_query_lookup())
    }

    pub(crate) fn partial_ok_is_nilable(&self, ty: &Type) -> bool {
        type_queries::partial_ok_is_nilable(ty, self.type_query_lookup())
    }

    pub(crate) fn resolve_to_function_type(&self, ty: &Type) -> Option<Type> {
        type_queries::resolve_to_function_type(ty, self.type_query_lookup())
    }

    pub(crate) fn function_alias_declaration(&self, ty: &Type) -> Option<Type> {
        self.resolve_to_function_type(self.alias_declaration(ty)?)
    }

    pub(crate) fn mentions_function_alias(&self, ty: &Type) -> bool {
        if self.function_alias_declaration(ty).is_some() {
            return true;
        }
        let Some(TypeKind::Function(function)) =
            self.resolve_to_function_type(ty).map(Type::into_kind)
        else {
            return false;
        };
        function
            .params
            .iter()
            .any(|param| self.mentions_function_alias(&param.ty))
            || self.mentions_function_alias(&function.return_type)
    }

    pub(crate) fn alias_declaration(&self, ty: &Type) -> Option<&Type> {
        let id = match (ty.spelling(), ty.kind()) {
            (Some(spelling), _) => &spelling.alias,
            (None, TypeKind::Nominal { id, .. }) => id,
            (None, _) => return None,
        };
        let DefinitionBody::TypeAlias {
            alias: AliasKind::Transparent { target, .. },
            ..
        } = &self.definition(id).body
        else {
            return None;
        };

        Some(target)
    }

    pub(crate) fn is_unused_import(&self, key: ImportKey) -> bool {
        self.input.unused_imports.is_unused_import(key)
    }

    pub(in crate::lookup) fn binding_read_stability(&self, id: BindingId) -> Stability {
        if !self.input.bindings.is_mutated(id) {
            Stability::Fixed
        } else if !self.input.bindings.is_alias_mutated(id) {
            Stability::StableAcrossCalls
        } else {
            Stability::Observable
        }
    }

    pub(crate) fn hidden_binding(&self, id: BindingId) -> Option<BindingId> {
        self.input.bindings.hidden_binding(id)
    }

    pub(crate) fn emits_go_method(&self, qualified_type: &Symbol, method: &str) -> bool {
        self.method(qualified_type, method).is_some()
            && !self
                .definition(qualified_type)
                .is_ufcs_method(qualified_type, method)
    }

    pub(crate) fn synthesized_field_equalities(&self, id: &str) -> &'a [EqualityRecipe] {
        self.input.equality_index.synthesized_fields(id)
    }

    pub(crate) fn synthesizes_equals(&self, id: &str) -> bool {
        self.input.equality_index.is_synthesized(id)
    }

    pub(crate) fn is_test(&self, qualified_name: &str) -> bool {
        self.input.test_index.contains_qualified(qualified_name)
    }

    pub(crate) fn current_package(&self) -> &str {
        &self.current_package
    }

    pub(crate) fn is_current_package(&self, package: &str) -> bool {
        package == self.current_package.as_str()
    }

    pub(crate) fn is_foreign_package(&self, package: &str) -> bool {
        !self.is_current_package(package) && package != PRELUDE_PACKAGE_ID
    }

    pub(crate) fn is_entry_package(&self, package: &str) -> bool {
        package == self.input.entry_package_id
    }

    pub(crate) fn entry_package_name(&self) -> &str {
        self.shared.entry_package_name
    }

    pub(crate) fn declared_type_go_name(&self, name: DeclaredName<'_>) -> String {
        self.type_go_name(&self.qualified_current(name))
    }

    pub(crate) fn qualified_current(&self, name: DeclaredName<'_>) -> Symbol {
        Symbol::from_parts(&self.current_package, name.as_str())
    }

    pub(crate) fn go_module(&self) -> &str {
        self.shared.go_module
    }

    pub(crate) fn go_import_path(&self, package: &str) -> String {
        if package == go_name::TEST_PRELUDE_PACKAGE {
            return go_name::TESTKIT_IMPORT_PATH.to_string();
        }
        if self.is_entry_package(package) {
            return self.shared.go_module.to_string();
        }
        go_name::package_go_path(self.shared.go_module, package)
    }

    pub(crate) fn unaliased_qualifier(&self, package: &str) -> String {
        let name = unaliased_binding_name(package, self.go_package_names());
        go_name::rendered_qualifier(&self.go_import_path(package), name.to_string())
    }

    pub(crate) fn is_unaliased_qualifier(&self, name: &str) -> bool {
        self.shared
            .globals
            .unaliased_qualifiers(|| {
                let packages: FxHashSet<&str> = self
                    .input
                    .definitions
                    .keys()
                    .filter_map(|id| self.package_for_qualified_name(id))
                    .collect();
                packages
                    .into_iter()
                    .map(|package| self.unaliased_qualifier(package))
                    .collect()
            })
            .contains(name)
    }

    pub(crate) fn go_package_names(&self) -> &'a FxHashMap<String, String> {
        &self.input.go_package_names
    }

    pub(crate) fn method_needs_export(&self, method: &str) -> bool {
        self.shared.globals.method_policy.exports_method(method)
    }

    pub(crate) fn method_uses_tagged_return(&self, method: &str) -> bool {
        self.shared
            .globals
            .method_policy
            .tagged_method_names
            .contains(&go_name::snake_to_camel(method))
    }

    pub(crate) fn method_returns_partial(&self, owner: &Symbol, method: &str) -> bool {
        self.method(owner, method)
            .and_then(|method| method.ty.body.get_function_ret())
            .is_some_and(|return_ty| self.go_return_form(return_ty) == GoReturnForm::Partial)
    }

    pub(crate) fn enum_layout(&self, enum_id: &Symbol) -> &'a EnumLayout {
        self.shared
            .globals
            .enum_layouts()
            .get(enum_id)
            .unwrap_or_else(|| panic!("internal error: `{enum_id}` has no enum layout"))
    }

    pub(crate) fn enum_form(&self, enum_id: &str) -> EnumForm {
        self.shared
            .globals
            .enum_layouts()
            .get(enum_id)
            .map_or(EnumForm::Struct, |layout| layout.form)
    }

    pub(crate) fn variant_enum_id<'e>(&self, symbol: &'e str) -> Option<&'e str>
    where
        'a: 'e,
    {
        let package = self
            .package_for_qualified_name(symbol)
            .unwrap_or_else(|| panic!("internal error: `{symbol}` names no package"));
        let member = &symbol[package.len() + 1..];
        let (enum_id, variant) = match member.rsplit_once('.') {
            Some((owner, variant)) => {
                debug_assert!(!owner.is_empty());
                (&symbol[..symbol.len() - variant.len() - 1], variant)
            }
            None if package == PRELUDE_PACKAGE_ID => {
                let constructor_ty = &self.find_definition(symbol)?.ty.body;
                let enum_ty = constructor_ty
                    .as_function_type()
                    .map_or(constructor_ty, |function| function.return_type.as_ref());
                let TypeKind::Nominal { id, .. } = enum_ty.kind() else {
                    return None;
                };
                (id.as_str(), member)
            }
            None => return None,
        };
        let DefinitionBody::Enum { variants, .. } = &self.find_definition(enum_id)?.body else {
            return None;
        };
        variants.contains_name(variant).then_some(enum_id)
    }

    pub(crate) fn variant_make_function<'e>(&self, symbol: &'e str) -> Option<(&'e str, String)>
    where
        'a: 'e,
    {
        let enum_id = self.variant_enum_id(symbol)?;
        let make_function = self.enum_make_function(enum_id, types::unqualified_name(symbol));
        Some((enum_id, make_function))
    }

    pub(crate) fn go_abi_catalog(&self) -> &'a GoAbiCatalog {
        self.shared.globals.go_abi_catalog()
    }

    pub(crate) fn go_callable_parameter(
        &self,
        qualified_name: &CalleeName,
        index: usize,
    ) -> Option<&GoSlotDescriptor> {
        self.shared
            .globals
            .go_abi_catalog()
            .callable_parameter(qualified_name, index)
    }

    pub(crate) fn go_callable_return_slot(
        &self,
        qualified_name: &CalleeName,
    ) -> Option<&GoSlotDescriptor> {
        self.shared
            .globals
            .go_abi_catalog()
            .callable_return_slot(qualified_name)
    }

    pub(crate) fn go_field(&self, owner: &str, field: &str) -> Option<&GoSlotDescriptor> {
        self.shared.globals.go_abi_catalog().field(owner, field)
    }

    pub(crate) fn go_variable(&self, qualified_name: &str) -> Option<&GoSlotDescriptor> {
        self.shared
            .globals
            .go_abi_catalog()
            .variable(qualified_name)
    }

    pub(crate) fn is_go_imported_type(&self, qualified_name: &str) -> bool {
        self.shared
            .globals
            .go_abi_catalog()
            .is_imported_type(qualified_name)
    }

    pub(crate) fn tests_enabled(&self) -> bool {
        self.shared.emit_tests
    }

    pub(crate) fn line_break_between(&self, from: &Span, to: &Span) -> bool {
        self.input
            .files
            .get(&from.file_id)
            .and_then(|file| {
                file.source
                    .get(from.byte_offset as usize..to.byte_offset as usize)
            })
            .is_some_and(|text| text.contains('\n'))
    }

    pub(crate) fn sourcemap(&self) -> bool {
        self.shared.line_indexes.is_some()
    }

    pub(crate) fn line_index(&self, file_id: u32) -> Option<&LineIndex> {
        let index = self.shared.line_indexes.as_ref()?.get(&file_id);
        if index.is_none() {
            let file = self
                .input
                .files
                .get(&file_id)
                .unwrap_or_else(|| panic!("internal error: no file has the id {file_id}"));
            assert!(
                file.is_d_lis(),
                "internal error: `{}` has no line index",
                file.display_path
            );
        }
        index
    }
}

fn is_nilable_go_type(definitions: &FxHashMap<Symbol, Definition>, ty: &Type) -> bool {
    type_queries::is_nilable_go_type(ty, type_query_lookup(definitions))
}

pub(crate) enum NominalZero {
    OptionNone { payload: Option<Type> },
    GoZero,
    LisetteEnum,
    Newtype(Type),
    GoImported,
    Struct(Vec<(EcoString, FieldSelection)>),
    Opaque,
}

pub(crate) fn prelude_container_arguments(ty: &Type) -> Option<Vec<Type>> {
    if !ty.is_nominal() || !is_prelude_container_type(ty) {
        return None;
    }
    ty.get_type_params().map(<[Type]>::to_vec)
}

pub(crate) fn has_no_go_value(ty: &Type) -> bool {
    ty.is_unit() || ty.is_variable() || ty.is_uninferred()
}

pub(crate) fn receiver_array_length(ty: &Type) -> Option<u64> {
    let TypeKind::Array { length, .. } = ty.receiver_shape().into_kind() else {
        return None;
    };
    Some(length)
}

pub(crate) fn clone_container(ty: &Type) -> Option<Type> {
    let shape = ty.receiver_shape();
    is_clone_container(&shape).then_some(shape)
}

pub(crate) fn is_lowered_result_type(ty: &Type) -> bool {
    prelude_container_arguments(ty).is_some()
        || ty
            .tuple_elements()
            .is_some_and(|elements| elements.len() >= 2)
}

pub(crate) fn receiver_tuple_elements(ty: &Type) -> Option<Vec<Type>> {
    let TypeKind::Tuple(elements) = ty.receiver_shape().into_kind() else {
        return None;
    };
    Some(elements)
}

pub(crate) fn receiver_nominal_id(ty: &Type) -> Option<Symbol> {
    let TypeKind::Nominal { id, .. } = ty.receiver_shape().into_kind() else {
        return None;
    };
    Some(id)
}

pub(crate) fn is_prelude_nominal(ty: &Type) -> bool {
    matches!(ty.receiver_shape().into_kind(), TypeKind::Nominal { id, .. } if is_prelude_symbol(&id))
}

pub(crate) fn produces_no_go_value(expression: &Expression) -> bool {
    expression.type_ref().is_none_or(has_no_go_value)
}
