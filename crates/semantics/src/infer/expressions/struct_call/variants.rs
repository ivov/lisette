use crate::infer::core::context::InferCtx;
use crate::infer::expressions::qualified_path::{Construction, ConstructorShape};
use crate::infer::expressions::struct_call::fields::index_by_name;
use crate::infer::expressions::struct_call::{LiteralFields, LiteralTarget, StructLiteral};
use crate::task::{EnvResolve, TypeOwner};
use diagnostics::infer;
use syntax::ast::{
    EnumFieldDefinition, Expression, OwnerName, Span, StructCallResolution, StructSpread,
};
use syntax::types::{SubstitutionMap, Type, TypeKind, unqualified_name};

pub(super) struct ResolvedVariant {
    fields: Vec<EnumFieldDefinition>,
    substitutions: SubstitutionMap,
    ty: Type,
    owner: Option<TypeOwner>,
}

impl InferCtx<'_> {
    pub(super) fn as_qualified_variant(
        &mut self,
        name: &str,
        span: Span,
        expected_ty: &Type,
    ) -> Option<ResolvedVariant> {
        let store = self.store;
        let (owner, owner_path, variant_name) = self.resolve_qualifier_owner(store, name)?;
        let variant = store.variant_of(&owner.target, variant_name)?;
        if !variant.fields.is_struct() {
            return None;
        }
        let variant_fields: Vec<_> = variant.fields.iter().cloned().collect();
        let (enum_ty, map) = self.instantiate(&store.get_definition(&owner.target)?.ty);
        let enum_ty = self.constrain_construction(
            &owner,
            expected_ty,
            &enum_ty,
            Construction::new(
                owner_path,
                Some(variant_name),
                ConstructorShape::Record,
                span,
            ),
        );
        Some(ResolvedVariant {
            fields: variant_fields,
            substitutions: map,
            ty: enum_ty,
            owner: Some(owner),
        })
    }

    pub(super) fn as_variant(&mut self, name: &str) -> Option<ResolvedVariant> {
        let store = self.store;
        let ty = self.lookup_type(store, name)?;
        let (value_constructor_type, map) = self.instantiate(&ty);

        let enum_ty = match value_constructor_type.kind() {
            TypeKind::Function(f) => (*f.return_type).clone(),
            TypeKind::Nominal { .. } => value_constructor_type,
            _ => return None,
        };

        let resolved_ty = enum_ty.resolve_in(&self.env);
        let variant_name = unqualified_name(name);

        let TypeKind::Nominal { id, .. } = resolved_ty.kind() else {
            return None;
        };
        let variant = store.variant_of(id, variant_name)?;
        if !variant.fields.is_struct() {
            return None;
        }
        let variant_fields: Vec<_> = variant.fields.iter().cloned().collect();
        Some(ResolvedVariant {
            fields: variant_fields,
            substitutions: map,
            ty: enum_ty,
            owner: None,
        })
    }

    fn variant_literal_resolution(
        &mut self,
        enum_ty: &Type,
        variant_name: &str,
        name_span: Span,
        owner: Option<OwnerName>,
    ) -> StructCallResolution {
        let TypeKind::Nominal { id, .. } = enum_ty.resolve_in(&self.env).into_kind() else {
            return StructCallResolution::Unresolved;
        };
        let qualified = id.with_segment(unqualified_name(variant_name));
        let store = self.store;
        self.track_name_usage(store, &qualified, variant_name, name_span);
        StructCallResolution::Variant {
            name: qualified,
            owner: owner.unwrap_or(OwnerName::Type(id)),
        }
    }

    pub(super) fn infer_struct_call_for_enum_variant(
        &mut self,
        literal: StructLiteral,
        target: ResolvedVariant,
        expected_ty: &Type,
    ) -> Expression {
        let declared_ty = expected_ty.resolve_in(&self.env);
        let StructLiteral {
            name: variant_name,
            name_span,
            fields: field_assignments,
            spread,
            span,
        } = literal;

        let ResolvedVariant {
            fields: variant_fields,
            substitutions: map,
            ty: enum_ty,
            owner,
        } = target;

        let via_alias = owner.as_ref().is_some_and(TypeOwner::is_specialized_alias);
        let resolution = self.variant_literal_resolution(
            &enum_ty,
            &variant_name,
            name_span,
            owner.map(|owner| owner.written),
        );

        let new_spread = self.infer_struct_spread(spread, &enum_ty);

        let declared = index_by_name(&variant_fields, |f| f.name.as_str());
        let (new_field_assignments, matched_fields) = self.infer_literal_fields(
            LiteralFields {
                field_assignments: &field_assignments,
                target_ty: &enum_ty,
                owner_name: &variant_name,
                spread: &new_spread,
                span,
                all_fields: variant_fields.iter().map(|f| (&f.name, &f.ty)),
                map: &map,
            },
            |checker, assignment| {
                let definition = *declared.get(assignment.name.as_str())?;
                checker
                    .facts
                    .add_usage(assignment.name_span, definition.name_span);
                Some(&definition.ty)
            },
        );

        if let StructSpread::Autofill { span: spread_span } = &new_spread {
            self.check_autofill_fields(
                &variant_name,
                variant_fields.iter().map(|f| (&f.name, &f.ty)),
                &matched_fields,
                &map,
                *spread_span,
            );
        }

        if let StructSpread::From(spread_expression) = &new_spread {
            self.sink
                .push(infer::enum_variant_spread(spread_expression.get_span()));
        }

        self.mark_writable_initializer_uses(
            variant_fields
                .iter()
                .filter(|f| f.ty.demotion_changes())
                .map(|f| &f.name),
            &new_field_assignments,
        );

        let grant = self.construction_grant(
            variant_fields.iter().map(|f| (&f.name, &f.ty)),
            &new_field_assignments,
            &new_spread,
        );
        let enum_ty = if self.apply_construction_grant(span, grant) {
            enum_ty.resolve_in(&self.env).make_writable()
        } else {
            enum_ty
        };

        self.unify(expected_ty, &enum_ty, &span);

        if let TypeKind::Nominal { id, .. } = enum_ty.resolve_in(&self.env).into_kind() {
            self.record_construction_obligations(&id, &enum_ty, Some(&declared_ty), span);
        }

        let id = self.fresh_expression_id();
        self.record_struct_literal(
            id,
            variant_fields.iter().map(|f| (&f.name, &f.ty)),
            &new_field_assignments,
            LiteralTarget {
                map: &map,
                instance: &enum_ty,
                via_alias,
            },
        );
        Expression::StructCall {
            id,
            name: variant_name,
            name_span,
            field_assignments: new_field_assignments,
            spread: new_spread,
            resolution,
            ty: enum_ty,
            span,
        }
    }
}
