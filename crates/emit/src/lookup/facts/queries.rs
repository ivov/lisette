use crate::lookup::facts::emit_facts::EmitFacts;
use crate::target::ir::prelude as fallible;
use crate::target::ir::values::GoExpression;
use crate::target::names::go_name::{GoExport, MemberSpelling};
use crate::target::names::source_name::SourceName;
use crate::target::types::enum_layout::VariantLayout;
use rustc_hash::FxHashSet;
use syntax::ast::{Expression, Literal, Pattern, RestPattern, StructFieldDefinition, StructFields};
use syntax::attributes;
use syntax::go_names;
use syntax::package_id::{is_go_import, is_prelude_symbol};
use syntax::program::{Definition, DefinitionBody, constructor_fields};
use syntax::program::{FieldSelection, GoHint};
use syntax::resolution::DotAccessResolution;
use syntax::resolution::NativeTypeKind;
use syntax::resolution::ReceiverCoercion;
use syntax::type_queries;
use syntax::types::TypeKind;
use syntax::types::{CompoundKind, build_substitution_map};
use syntax::types::{Symbol, Type};

pub(crate) struct ResolvedNominal<'a> {
    pub(crate) id: Symbol,
    pub(crate) definition: &'a Definition,
}

pub(crate) fn is_scalar_literal(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Literal {
            literal: Literal::Integer { .. }
                | Literal::Float { .. }
                | Literal::Imaginary(_)
                | Literal::Boolean(_)
                | Literal::String { .. }
                | Literal::Char(_),
            ..
        }
    )
}

pub(crate) fn is_order_sensitive(expression: &Expression) -> bool {
    !(is_scalar_literal(expression) || matches!(expression, Expression::Identifier { .. }))
}

pub(crate) fn contains_call(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Call { .. } | Expression::Task { .. }
    ) || expression.children().into_iter().any(contains_call)
}

impl<'a> EmitFacts<'a> {
    pub(crate) fn field_read_cannot_panic(&self, ty: &Type) -> bool {
        !self.is_nilable_go_type(ty) && !ty.is_variable() && !ty.is_uninferred()
    }

    pub(crate) fn is_enum_field_recursive(&self, ty: &Type, variant: &str, index: usize) -> bool {
        self.enum_variant_layout(ty, variant)
            .and_then(|variant_layout| variant_layout.fields.get(index))
            .is_some_and(|field| field.is_recursive())
    }

    fn enum_variant_layout(&self, ty: &Type, variant: &str) -> Option<&'a VariantLayout> {
        let TypeKind::Nominal { id, .. } = ty.receiver_shape().into_kind() else {
            return None;
        };
        if is_prelude_symbol(&id) {
            return None;
        }
        Some(self.enum_layout(&id).variant(variant))
    }

    pub(crate) fn enum_struct_field_index(
        &self,
        ty: &Type,
        variant: &str,
        field_name: &str,
    ) -> Option<usize> {
        let TypeKind::Nominal { id, .. } = ty.kind() else {
            return None;
        };
        let index = constructor_fields(id, Some(variant), ty, self.type_query_lookup())
            .unwrap_or_else(|| panic!("internal error: `{id}` has no variant `{variant}`"))
            .fields
            .iter()
            .position(|field| field.name == field_name)
            .unwrap_or_else(|| {
                panic!(
                    "internal error: the variant `{variant}` of `{id}` has no field `{field_name}`"
                )
            });
        Some(index)
    }

    pub(crate) fn resolve_nominal(&self, ty: &Type) -> Option<ResolvedNominal<'a>> {
        let TypeKind::Nominal { id, .. } = ty.receiver_shape().into_kind() else {
            return None;
        };
        let definition = self.definition(&id);
        Some(ResolvedNominal { id, definition })
    }

    pub(crate) fn embedded_field(
        &self,
        struct_ty: &Type,
        field_name: &str,
    ) -> Option<&StructFieldDefinition> {
        let resolved = self.resolve_nominal(struct_ty)?;
        self.struct_field(resolved.id.as_str(), field_name)
            .filter(|field| field.is_embedded())
    }

    pub(crate) fn field_access(
        &self,
        base: GoExpression,
        ty: &Type,
        field: String,
    ) -> GoExpression {
        if self.field_read_cannot_panic(ty) {
            GoExpression::value_field(base, field)
        } else {
            GoExpression::selector(base, field)
        }
    }

    pub(crate) fn is_tuple_struct_type(&self, ty: &Type) -> bool {
        self.resolve_nominal(ty).is_some_and(|resolved| {
            matches!(
                &resolved.definition.body,
                DefinitionBody::Struct {
                    fields: StructFields::Tuple(_),
                    ..
                }
            )
        })
    }

    pub(crate) fn newtype_field_type(&self, ty: &Type) -> Option<Type> {
        type_queries::newtype_field_type(&ty.receiver_shape(), self.type_query_lookup())
    }

    pub(crate) fn as_enum(&self, ty: &Type) -> Option<Symbol> {
        let resolved = self.resolve_nominal(ty)?;
        matches!(&resolved.definition.body, DefinitionBody::Enum { .. }).then_some(resolved.id)
    }

    pub(crate) fn enum_tuple_field_name(&self, ty: &Type, variant: &str, index: usize) -> String {
        let ty = &ty.receiver_shape();
        if let Some(variants) = fallible::tagged_payload_fields(ty) {
            return variants
                .iter()
                .find(|tagged| tagged.name == variant)
                .and_then(|tagged| tagged.fields.get(index))
                .unwrap_or_else(|| {
                    panic!("internal error: `{variant}` of `{ty:?}` has no field {index}")
                })
                .to_string();
        }

        if let Some(field) = self
            .enum_variant_layout(ty, variant)
            .and_then(|variant_layout| variant_layout.fields.get(index))
        {
            return field.go_name.clone();
        }

        unreachable!("enum `{ty:?}` has no layout for field {index} of `{variant}`")
    }

    pub(crate) fn dot_receiver_coercion(
        &self,
        receiver: &Expression,
        member: &str,
    ) -> Option<ReceiverCoercion> {
        self.checked(receiver).receiver_change().filter(|coercion| {
            *coercion != ReceiverCoercion::AutoAddress
                || !self.has_go_value_receiver(&receiver.get_type(), member)
        })
    }

    pub(crate) fn has_go_value_receiver(&self, receiver_ty: &Type, method: &str) -> bool {
        receiver_ty
            .strip_refs()
            .nominal_id()
            .filter(|owner| is_go_import(owner))
            .and_then(|owner| self.method(owner, method))
            .is_some_and(|method| method.go_hints.contains(&GoHint::ValueMethodSet))
    }

    pub(crate) fn has_stringer_signature(&self, id: &Symbol, method_name: &str) -> bool {
        self.method(id, method_name)
            .is_some_and(|method| method.ty.body.is_stringer_signature(Type::clone))
            && self.emits_go_method(id, method_name)
    }

    pub(crate) fn struct_fields(
        &self,
        ty: &Type,
    ) -> Option<Vec<(ecow::EcoString, FieldSelection)>> {
        let stripped = ty.strip_refs();
        let TypeKind::Nominal { id, .. } = stripped.kind() else {
            return None;
        };
        let constructor = constructor_fields(id, None, &stripped, self.type_query_lookup())?;
        let owner = id.clone();
        let substitutions = build_substitution_map(constructor.generics, &constructor.type_args);
        Some(
            constructor
                .fields
                .into_iter()
                .map(|field| {
                    let selection = FieldSelection {
                        owner: owner.clone(),
                        declared_ty: field.declared_ty.clone(),
                        substitutions: substitutions.clone(),
                    };
                    (field.name.clone(), selection)
                })
                .collect(),
        )
    }

    pub(crate) fn short_declaration_keeps_type(&self, ty: &Type) -> bool {
        !self.is_go_named_function_type(ty)
            && !self.is_interface(ty)
            && !ty.is_unknown()
            && !(ty.is_nominal() && self.underlying_simple_kind(ty).is_some())
    }

    pub(crate) fn dot_member_go_name(
        &self,
        expression: &Expression,
        expression_ty: &Type,
        member: &str,
        resolution: &DotAccessResolution,
        spelling: MemberSpelling,
    ) -> String {
        if let Some(package) = expression_ty.as_import_namespace() {
            return self.package_member_go_name(package, member);
        }
        let canonical_ty = expression_ty.receiver_shape();
        match resolution {
            DotAccessResolution::StructField {
                is_exported,
                declaring_type,
            } => {
                if let Some(name) = declaring_type
                    .as_ref()
                    .and_then(|owner| self.field_go_attribute(owner.as_str(), member))
                {
                    return name;
                }
                let export = if *is_exported {
                    GoExport::Exported
                } else {
                    GoExport::Unexported
                };
                return self.struct_field_go_name(&canonical_ty, member, export);
            }
            DotAccessResolution::InstanceMethod { is_exported, .. } => {
                let export = if *is_exported {
                    GoExport::Exported
                } else {
                    GoExport::Unexported
                };
                return self.method_selector_go_name(
                    canonical_ty.get_qualified_id(),
                    member,
                    export,
                    spelling,
                );
            }
            DotAccessResolution::Unresolved
            | DotAccessResolution::BuiltinConstructor
            | DotAccessResolution::TupleStructField { .. }
            | DotAccessResolution::TupleElement { .. }
            | DotAccessResolution::PackageMember { .. }
            | DotAccessResolution::EnumVariant { .. }
            | DotAccessResolution::InstanceMethodValue { .. }
            | DotAccessResolution::StaticMethod { .. } => {}
        }
        let export = self.resolve_go_export(expression, &canonical_ty, member);
        self.member_go_name(&canonical_ty, member, export)
    }

    pub(crate) fn receiver_method_go_name(
        &self,
        receiver: &Type,
        method: &str,
        export: GoExport,
        spelling: MemberSpelling,
    ) -> String {
        let owner = receiver.strip_refs();
        self.method_selector_go_name(owner.get_qualified_id(), method, export, spelling)
    }

    pub(crate) fn receiver_go_target(&self, ty: &Type) -> Type {
        self.peel_go_alias(&ty.strip_refs())
    }

    pub(crate) fn is_go_abi_type(&self, ty: &Type) -> bool {
        self.resolve_nominal(ty)
            .is_some_and(|resolved| self.is_go_imported_type(resolved.id.as_str()))
    }

    fn field_is_public(&self, struct_ty: &Type, field_name: &str) -> bool {
        let resolved = self
            .resolve_nominal(struct_ty)
            .unwrap_or_else(|| panic!("internal error: `{struct_ty:?}` is not a named type"));
        self.member_is_public(&resolved, field_name)
            .unwrap_or_else(|| {
                panic!(
                    "internal error: `{}` has no member `{field_name}`",
                    resolved.id
                )
            })
    }

    fn member_is_public(&self, resolved: &ResolvedNominal<'_>, name: &str) -> Option<bool> {
        if let DefinitionBody::Struct { fields, .. } = &resolved.definition.body {
            if let Some(field) = fields.iter().find(|field| field.name == name) {
                return Some(go_names::struct_field_is_exported(
                    field,
                    resolved.definition.is_serialized(),
                ));
            }
            if let Some(method) = self.method(&resolved.id, name) {
                return Some(method.visibility.is_public());
            }
            return fields
                .iter()
                .filter(|field| field.is_embedded())
                .filter_map(|field| self.resolve_nominal(&field.ty))
                .find_map(|embedded| self.member_is_public(&embedded, name));
        }
        self.method(&resolved.id, name)
            .map(|method| method.visibility.is_public())
    }

    pub(crate) fn resolve_go_export(
        &self,
        expression: &Expression,
        expression_ty: &Type,
        member: &str,
    ) -> GoExport {
        if compute_is_exported_context(expression, expression_ty)
            || self.field_is_public(expression_ty, member)
            || self.method_needs_export(member)
        {
            GoExport::Exported
        } else {
            GoExport::Unexported
        }
    }

    fn struct_field_is_exported(&self, ty: &Type, field: &str) -> bool {
        self.field_is_public(ty, field) || type_uses_exported_members(ty)
    }

    fn struct_field(&self, type_id: &str, name: &str) -> Option<&'a StructFieldDefinition> {
        self.find_definition(type_id)?
            .fields()?
            .iter()
            .find(|field| field.name == name)
    }

    fn field_go_attribute(&self, type_id: &str, name: &str) -> Option<String> {
        let field = self.struct_field(type_id, name)?;
        attributes::declared_go_name(field.attributes()).map(str::to_string)
    }

    pub(crate) fn promoted_field_access(
        &self,
        base: GoExpression,
        ty: &Type,
        resolution: &DotAccessResolution,
        field: String,
    ) -> GoExpression {
        let path = self.promotion_path(ty, resolution);
        if path.is_empty() {
            return self.field_access(base, ty, field);
        }
        path.into_iter()
            .chain([field])
            .fold(base, GoExpression::selector)
    }

    fn promotion_path(&self, ty: &Type, resolution: &DotAccessResolution) -> Vec<String> {
        let Some(declaring) = resolution.declaring_type() else {
            return Vec::new();
        };
        let Some(root) = self.resolve_nominal(ty).map(|resolved| resolved.id) else {
            return Vec::new();
        };
        let mut visited: FxHashSet<Symbol> = FxHashSet::from_iter([root.clone()]);
        let mut level: Vec<(Symbol, Vec<(String, bool)>)> = vec![(root, Vec::new())];
        while !level.is_empty() {
            if let Some(index) = level.iter().position(|(id, _)| id == declaring) {
                return level
                    .swap_remove(index)
                    .1
                    .into_iter()
                    .take_while(|(_, accessible)| *accessible)
                    .map(|(segment, _)| segment)
                    .collect();
            }
            level = level
                .iter()
                .flat_map(|(id, path)| self.embed_steps(id, path))
                .filter(|(target, _)| visited.insert(target.clone()))
                .collect();
        }
        Vec::new()
    }

    fn embed_steps(
        &self,
        id: &Symbol,
        path: &[(String, bool)],
    ) -> Vec<(Symbol, Vec<(String, bool)>)> {
        let Some(fields) = self
            .find_definition(id.as_str())
            .and_then(Definition::fields)
        else {
            return Vec::new();
        };
        fields
            .iter()
            .filter(|field| field.is_embedded())
            .filter_map(|embed| {
                let target = self.resolve_nominal(&embed.ty)?;
                let segment = if is_go_import(id.as_str()) {
                    embed.name.to_string()
                } else {
                    self.declared_field_go_name(id, embed)
                };
                let accessible = segment.starts_with(char::is_uppercase)
                    || self
                        .package_for_qualified_name(id.as_str())
                        .is_some_and(|package| self.is_current_package(package));
                let mut step = path.to_vec();
                step.push((segment, accessible));
                Some((target.id, step))
            })
            .collect()
    }

    pub(crate) fn struct_field_go_name(
        &self,
        ty: &Type,
        field: &str,
        semantic_export: GoExport,
    ) -> String {
        if let Some(name) = self
            .resolve_nominal(ty)
            .and_then(|resolved| self.field_go_attribute(resolved.id.as_str(), field))
        {
            return name;
        }
        let export = if semantic_export == GoExport::Unexported
            && self.struct_field_is_exported(ty, field)
        {
            GoExport::Exported
        } else {
            semantic_export
        };

        self.member_go_name(ty, field, export)
    }
}

pub(crate) fn go_name_for_binding(pattern: &Pattern) -> Option<SourceName> {
    let name = match pattern {
        Pattern::Identifier { identifier, .. } => identifier,
        Pattern::AsBinding { name, .. } => name,
        Pattern::Literal { .. }
        | Pattern::Unit { .. }
        | Pattern::EnumVariant { .. }
        | Pattern::Struct { .. }
        | Pattern::Tuple { .. }
        | Pattern::WildCard { .. }
        | Pattern::Slice { .. }
        | Pattern::Or { .. } => return None,
    };
    Some(SourceName::new(name))
}

pub(crate) fn go_name_for_rest_binding(rest: &RestPattern) -> Option<SourceName> {
    let RestPattern::Bind { name, .. } = rest else {
        return None;
    };
    Some(SourceName::new(name))
}

fn type_uses_exported_members(ty: &Type) -> bool {
    let TypeKind::Nominal { id, .. } = ty.strip_refs().into_kind() else {
        return false;
    };
    is_prelude_symbol(&id) || is_go_import(&id)
}

fn compute_is_exported_context(expression: &Expression, expression_ty: &Type) -> bool {
    let is_import_namespace_identifier = matches!(
        expression,
        Expression::Identifier { ty, .. } if ty.as_import_namespace().is_some()
    );
    is_import_namespace_identifier || type_uses_exported_members(expression_ty)
}

pub(crate) fn is_clone_container(ty: &Type) -> bool {
    matches!(
        ty.kind(),
        TypeKind::Compound {
            kind: CompoundKind::Slice | CompoundKind::EnumeratedSlice | CompoundKind::Map,
            ..
        }
    )
}

pub(crate) fn dereference_refs(ty: &Type, mut value: GoExpression) -> GoExpression {
    let mut current = ty.clone();
    while current.is_ref() {
        value = GoExpression::dereference(value);
        current = current.inner().expect("Ref<T> must have inner");
    }
    value
}

pub(crate) fn reads_value_member(
    resolution: &DotAccessResolution,
    base: &Expression,
    base_ty: &Type,
) -> bool {
    resolution.is_field_read()
        && resolution.declaring_type().is_none()
        && base.deref_inner().is_none()
        && !base_ty.is_ref()
}

pub(crate) fn embedded_type_ids(field: &StructFieldDefinition) -> Vec<String> {
    let inner = field.ty.strip_refs();
    [field.ty.spelling(), inner.spelling()]
        .into_iter()
        .flatten()
        .map(|spelling| spelling.alias.to_string())
        .chain(
            inner
                .without_spelling()
                .get_qualified_id()
                .map(str::to_string),
        )
        .collect()
}

pub(crate) fn first_type_argument(ty: &Type) -> Option<Type> {
    ty.receiver_shape().get_type_params()?.first().cloned()
}

pub(crate) fn native_kind(ty: &Type) -> Option<NativeTypeKind> {
    NativeTypeKind::from_type(&ty.receiver_shape())
}

pub(crate) fn native_shape(ty: &Type) -> Option<NativeTypeKind> {
    native_kind(ty).filter(|kind| *kind != NativeTypeKind::Array)
}

pub(crate) fn is_native_shape(ty: &Type, kind: NativeTypeKind) -> bool {
    native_shape(ty).is_some_and(|shape| shape == kind)
}
