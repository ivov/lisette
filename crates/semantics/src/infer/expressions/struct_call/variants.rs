use crate::infer::core::context::InferCtx;
use crate::infer::expressions::struct_call::fields::index_by_name;
use crate::infer::expressions::struct_call::{LiteralTarget, StructLiteral, StructishCtx};
use crate::model::store::Store;
use crate::task::EnvResolve;
use syntax::ast::{EnumFieldDefinition, Expression, StructSpread};
use syntax::program::{AliasKind, Definition, DefinitionBody};
use syntax::types::{SubstitutionMap, Type, unqualified_name};

pub(super) struct ResolvedVariant {
    fields: Vec<EnumFieldDefinition>,
    substitutions: SubstitutionMap,
    ty: Type,
    via_alias: bool,
}

impl InferCtx<'_> {
    pub(super) fn as_alias_variant(
        &mut self,
        store: &Store,
        name: &str,
    ) -> Option<ResolvedVariant> {
        let (type_part, variant_name) = name.rsplit_once('.')?;
        let qualified_name = self.lookup_qualified_name(store, type_part)?;
        let Definition {
            ty: alias_ty,
            body:
                DefinitionBody::TypeAlias {
                    alias: AliasKind::Transparent { .. },
                    generics: alias_generics,
                    ..
                },
            ..
        } = store.get_definition(&qualified_name)?
        else {
            return None;
        };
        let via_alias = alias_generics.is_empty();
        let alias_ty = alias_ty.clone();
        let underlying = store.unaliased(&alias_ty).into_type();
        let Type::Nominal { id: enum_id, .. } = &underlying else {
            return None;
        };
        let variant = store.variant_of(enum_id, variant_name)?;
        if !variant.fields.is_struct() {
            return None;
        }
        let variant_fields: Vec<_> = variant.fields.iter().cloned().collect();

        let (instantiated_ty, mut map) = self.instantiate(&alias_ty);
        let instantiated_target = store.unaliased(&instantiated_ty).into_type();
        let enum_ty = match instantiated_target {
            Type::Function(f) => (*f.return_type).clone(),
            other => other,
        };
        if let Type::Nominal { params, .. } = &enum_ty
            && let Some(generics) = store
                .get_definition(enum_id)
                .and_then(|definition| definition.body.generics())
        {
            for (generic, arg) in generics.iter().zip(params) {
                map.insert(generic.name.clone(), arg.clone());
            }
        }
        Some(ResolvedVariant {
            fields: variant_fields,
            substitutions: map,
            ty: enum_ty,
            via_alias,
        })
    }

    pub(super) fn as_variant(&mut self, store: &Store, name: &str) -> Option<ResolvedVariant> {
        let ty = self.lookup_type(store, name)?;
        let (value_constructor_type, map) = self.instantiate(&ty);

        let pattern_ty = match value_constructor_type {
            Type::Function(f) => (*f.return_type).clone(),
            Type::Nominal { .. } => value_constructor_type,
            _ => return None,
        };

        let resolved_ty = pattern_ty.resolve_in(&self.env);
        let variant_name = unqualified_name(name);

        let Type::Nominal { id, .. } = &resolved_ty else {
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
            ty: pattern_ty,
            via_alias: false,
        })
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
            fields: field_assignments,
            spread,
            span,
        } = literal;
        let ResolvedVariant {
            fields: variant_fields,
            substitutions: map,
            ty: enum_ty,
            via_alias,
        } = target;
        let store = self.store;
        // The expected type unifies after the grant, so a binding captures the promoted form.
        let resolved_enum = enum_ty.resolve_in(&self.env);
        if let Type::Nominal { id, .. } = &resolved_enum {
            let variant_last = unqualified_name(&variant_name);
            let qualified = id.with_segment(variant_last).to_string();
            self.track_name_usage(store, &qualified, &span, span.byte_length);
        }

        let new_spread = self.infer_struct_spread(spread, &enum_ty);

        let declared = index_by_name(&variant_fields, |f| f.name.as_str());
        let (new_field_assignments, matched_fields) = self.infer_structish_fields(
            StructishCtx {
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
            self.sink.push(diagnostics::infer::enum_variant_spread(
                spread_expression.get_span(),
            ));
        }

        self.record_construction_context(&enum_ty, &declared_ty, span);

        self.mark_writable_initializer_uses(
            variant_fields
                .iter()
                .filter(|f| self.store.demotion_changes(&f.ty))
                .map(|f| &f.name),
            &new_field_assignments,
        );

        // The same construction grant as struct literals.
        let grant = self.construction_grants_write(
            variant_fields.iter().map(|f| (&f.name, &f.ty)),
            &new_field_assignments,
            &new_spread,
        );
        let enum_ty = if self.record_construction_grant(span, grant) {
            enum_ty.resolve_in(&self.env).make_writable()
        } else {
            enum_ty
        };

        self.unify(expected_ty, &enum_ty, &span);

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
            field_assignments: new_field_assignments,
            spread: new_spread,
            ty: enum_ty,
            span,
        }
    }
}
