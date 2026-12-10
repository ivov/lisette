use crate::infer::expressions::struct_call::fields::index_by_name;
use crate::types::{relate, zero};
use diagnostics::infer;
use diagnostics::resolve;
use rustc_hash::FxHashSet;

use crate::task::{EnvResolve, TypeOwner};
use crate::types::zero::MapZero;
use ecow::EcoString;
use syntax::ast::{
    Expression, ExpressionId, OwnerName, Span, StructCallResolution, StructFieldAssignment,
    StructFields, StructSpread,
};
use syntax::package_id::is_go_import;
use syntax::program::{AliasKind, CheckedStructLiteral, Definition, DefinitionBody, FieldKey};
use syntax::types::{
    ErrorReported, SubstitutionMap, Type, TypeScheme, contains_unknown, substitute,
};

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::permission::{ConstructionGrant, MissingFieldSource};
use crate::infer::expressions::qualified_path::{Construction, ConstructorShape};

mod fields;
mod variants;

struct LiteralFields<'a, F> {
    field_assignments: &'a [StructFieldAssignment],
    target_ty: &'a Type,
    owner_name: &'a str,
    spread: &'a StructSpread,
    span: Span,
    all_fields: F,
    map: &'a SubstitutionMap,
}

struct StructLiteral {
    name: EcoString,
    name_span: Span,
    fields: Vec<StructFieldAssignment>,
    spread: StructSpread,
    span: Span,
}

struct LiteralTarget<'a> {
    map: &'a SubstitutionMap,
    instance: &'a Type,
    via_alias: bool,
}

impl StructLiteral {
    fn with_type(self, ty: Type, id: ExpressionId, resolution: StructCallResolution) -> Expression {
        Expression::StructCall {
            id,
            name: self.name,
            name_span: self.name_span,
            field_assignments: self.fields,
            spread: self.spread,
            resolution,
            ty,
            span: self.span,
        }
    }
}

struct ResolvedStruct {
    owner: TypeOwner,
    ty: TypeScheme,
    fields: StructFields,
}

fn struct_resolution(owner: &TypeOwner) -> StructCallResolution {
    StructCallResolution::Struct {
        name: owner.target.clone(),
        owner: owner.written.clone(),
    }
}

impl InferCtx<'_> {
    pub(super) fn infer_struct_call(
        &mut self,
        expression: Expression,
        expected_ty: &Type,
    ) -> Expression {
        let Expression::StructCall {
            name,
            name_span,
            field_assignments,
            spread,
            span,
            ..
        } = expression
        else {
            unreachable!("infer_struct_call called with non-StructCall expression");
        };
        let literal = StructLiteral {
            name,
            name_span,
            fields: field_assignments,
            spread,
            span,
        };

        let store = self.store;

        if let Some(resolved) = self.as_struct(&literal) {
            return self.infer_struct_call_for_struct(literal, resolved, expected_ty);
        }

        if let Some(owner) = self.resolve_type_owner_path(store, &literal.name)
            && let Some(Definition {
                ty: alias_ty,
                body:
                    DefinitionBody::TypeAlias {
                        alias, generics, ..
                    },
                ..
            }) = store.get_definition(&owner.target)
            && matches!(alias, AliasKind::Opaque(_))
            && literal.fields.is_empty()
        {
            let via_alias = generics.is_empty();
            let alias_ty = alias_ty.clone();
            self.track_name_usage(
                store,
                owner.written.symbol(),
                &literal.name,
                literal.name_span,
            );
            let (instantiated_ty, _) = self.instantiate(&alias_ty);
            self.unify(expected_ty, &instantiated_ty, &literal.span);
            let from_package = self.cursor.package_id().to_string();
            if self
                .has_zero(&instantiated_ty, &from_package, MapZero::Built)
                .is_err()
            {
                self.sink
                    .push(infer::hidden_state_no_zero(&instantiated_ty, literal.span));
            }
            let id = self.fresh_expression_id();
            self.facts.add_struct_literal(
                id,
                CheckedStructLiteral {
                    unset_fields: Vec::new(),
                    via_alias,
                },
            );
            return literal.with_type(instantiated_ty, id, struct_resolution(&owner));
        }

        if let Some(reported) =
            self.report_generic_alias_qualifier(&literal.name, literal.name_span)
        {
            return self.reject_struct_call(literal, expected_ty, reported);
        }

        if let Some(resolved) = self
            .as_qualified_variant(&literal.name, literal.span, expected_ty)
            .or_else(|| self.as_variant(&literal.name))
        {
            return self.infer_struct_call_for_enum_variant(literal, resolved, expected_ty);
        }

        let reported = if let Some(error) =
            self.unsupported_go_name_error(store, &literal.name, literal.span)
        {
            self.sink.report(error)
        } else if self.may_name_uninferred_export(store, &literal.name) {
            self.sink
                .delay_error("a struct from a package that was not inferred has no diagnostic")
        } else if self.names_self_outside_impl(&literal.name) {
            self.sink
                .report(resolve::self_value_not_supported(literal.span))
        } else {
            self.sink
                .report(resolve::struct_not_found(&literal.name, literal.span))
        };
        self.reject_struct_call(literal, expected_ty, reported)
    }

    fn reject_struct_call(
        &mut self,
        literal: StructLiteral,
        expected_ty: &Type,
        reported: ErrorReported,
    ) -> Expression {
        let error_ty = Type::error(reported);
        self.unify(expected_ty, &error_ty, &literal.span);
        self.infer_unresolved_struct_values(literal, &error_ty)
            .with_type(
                error_ty,
                self.fresh_expression_id(),
                StructCallResolution::Unresolved,
            )
    }

    fn infer_unresolved_struct_values(
        &mut self,
        literal: StructLiteral,
        error_ty: &Type,
    ) -> StructLiteral {
        let fields = literal
            .fields
            .into_iter()
            .map(|field| {
                let value = self.with_value_context(|s| s.infer_expression(*field.value, error_ty));
                StructFieldAssignment {
                    value: Box::new(value),
                    ..field
                }
            })
            .collect();
        let spread = self.infer_struct_spread(literal.spread, error_ty);
        StructLiteral {
            fields,
            spread,
            ..literal
        }
    }

    fn as_struct(&mut self, literal: &StructLiteral) -> Option<ResolvedStruct> {
        let store = self.store;
        let named = self.named_struct(&literal.name)?;
        self.track_name_usage(
            store,
            named.owner.written.symbol(),
            &literal.name,
            literal.name_span,
        );
        Some(ResolvedStruct {
            ty: named.definition.ty.clone(),
            fields: named.fields.clone(),
            owner: named.owner,
        })
    }

    fn infer_struct_call_for_struct(
        &mut self,
        literal: StructLiteral,
        target: ResolvedStruct,
        expected_ty: &Type,
    ) -> Expression {
        let (struct_call_ty, map) = self.instantiate_struct_target(&target, expected_ty, &literal);
        let StructLiteral {
            name: struct_name,
            name_span,
            fields: field_assignments,
            spread,
            span,
        } = literal;

        let qualified_name = &target.owner.target;
        let struct_fields = &target.fields;
        let store = self.store;
        let via_alias = target.owner.is_specialized_alias();

        let new_spread = self.infer_struct_spread(spread, &struct_call_ty);

        let struct_package = store
            .package_for_qualified_name(qualified_name)
            .unwrap_or(qualified_name);
        let is_cross_package = self.is_cross_package_literal(struct_package, &struct_name);
        let is_go_imported = is_go_import(qualified_name);
        let denies_zero =
            self.report_go_struct_without_zero(&target, &new_spread, &struct_call_ty, span);

        let declared = index_by_name(struct_fields.as_slice(), |f| f.name.as_str());
        let (new_field_assignments, matched_fields) = self.infer_literal_fields(
            LiteralFields {
                field_assignments: &field_assignments,
                target_ty: &struct_call_ty,
                owner_name: &struct_name,
                spread: &new_spread,
                span,
                all_fields: struct_fields.iter().map(|f| (&f.name, &f.ty)),
                map: &map,
            },
            |checker, assignment| {
                let def = *declared.get(assignment.name.as_str())?;
                if is_cross_package && !def.visibility.is_public() {
                    checker.sink.push(resolve::private_field_access(
                        &assignment.name,
                        &struct_name,
                        struct_package,
                        assignment.name_span,
                    ));
                }
                checker.facts.add_usage(assignment.name_span, def.name_span);
                Some(&def.ty)
            },
        );

        if let StructSpread::Autofill { span: spread_span } = &new_spread
            && !denies_zero
        {
            self.check_struct_autofill_fields(
                &target,
                &struct_name,
                &matched_fields,
                &map,
                *spread_span,
            );
        }

        if let Some(spread_span) = new_spread.span()
            && is_cross_package
            && !is_go_imported
        {
            self.report_private_spread_field(
                &target,
                &struct_name,
                &matched_fields,
                &new_spread,
                spread_span,
            );
        }

        let struct_call_ty = self.grant_struct_construction(
            struct_fields,
            &new_field_assignments,
            &new_spread,
            struct_call_ty,
            span,
        );

        let final_expected = expected_ty.resolve_in(&self.env);
        self.unify(&final_expected, &struct_call_ty, &span);

        let id = self.fresh_expression_id();
        self.record_struct_literal(
            id,
            struct_fields.iter().map(|f| (&f.name, &f.ty)),
            &new_field_assignments,
            LiteralTarget {
                map: &map,
                instance: &struct_call_ty,
                via_alias,
            },
        );
        Expression::StructCall {
            id,
            name: struct_name,
            name_span,
            field_assignments: new_field_assignments,
            spread: new_spread,
            resolution: struct_resolution(&target.owner),
            ty: struct_call_ty,
            span,
        }
    }

    fn is_cross_package_literal(&self, struct_package: &str, struct_name: &str) -> bool {
        struct_package != self.cursor.package_id()
            || struct_name
                .split_once('.')
                .is_some_and(|(prefix, _)| self.imports.namespace(prefix).is_some())
    }

    fn instantiate_struct_target(
        &mut self,
        target: &ResolvedStruct,
        expected_ty: &Type,
        literal: &StructLiteral,
    ) -> (Type, SubstitutionMap) {
        let span = literal.span;
        let declared_ty = expected_ty.resolve_in(&self.env);
        let (struct_call_ty, map) = self.instantiate(&target.ty);

        self.constrain_construction(
            &target.owner,
            expected_ty,
            &struct_call_ty,
            Construction::new(&literal.name, None, ConstructorShape::Record, span),
        );

        let peeled_expected = expected_ty.resolve_in(&self.env);
        if relate::same_definition(&peeled_expected, &struct_call_ty)
            && !contains_unknown(&peeled_expected)
        {
            let _ = self.unify_speculatively(|this| {
                this.try_unify(&peeled_expected, &struct_call_ty, &span)
            });
        }
        if !matches!(&target.owner.written, OwnerName::Alias(alias) if is_go_import(alias)) {
            self.record_construction_obligations(
                &literal.name,
                &struct_call_ty,
                Some(&declared_ty),
                span,
            );
        }
        (struct_call_ty, map)
    }

    fn report_go_struct_without_zero(
        &mut self,
        target: &ResolvedStruct,
        spread: &StructSpread,
        struct_call_ty: &Type,
        span: Span,
    ) -> bool {
        let denies_zero = is_go_import(&target.owner.target)
            && !matches!(spread, StructSpread::From(_))
            && self
                .store
                .get_definition(&target.owner.target)
                .is_some_and(|def| zero::go_struct_denies_zero(def, &target.fields));
        if denies_zero {
            self.sink
                .push(infer::hidden_state_no_zero(struct_call_ty, span));
        }
        denies_zero
    }

    fn check_struct_autofill_fields(
        &mut self,
        target: &ResolvedStruct,
        struct_name: &str,
        matched_fields: &FxHashSet<EcoString>,
        map: &SubstitutionMap,
        spread_span: Span,
    ) {
        let is_go_imported = is_go_import(&target.owner.target);
        self.check_autofill_fields(
            struct_name,
            target
                .fields
                .iter()
                .filter(|f| !(is_go_imported && zero::is_hidden_embed_field(f)))
                .map(|f| (&f.name, &f.ty)),
            matched_fields,
            map,
            spread_span,
        );
    }

    fn report_private_spread_field(
        &mut self,
        target: &ResolvedStruct,
        struct_name: &str,
        matched_fields: &FxHashSet<EcoString>,
        spread: &StructSpread,
        spread_span: Span,
    ) {
        let owning_package = self
            .store
            .package_for_qualified_name(&target.owner.target)
            .unwrap_or(&target.owner.target);
        let Some(field) = target
            .fields
            .iter()
            .find(|field| !matched_fields.contains(&field.name) && !field.visibility.is_public())
        else {
            return;
        };
        let diag = match spread {
            StructSpread::Autofill { .. } => resolve::private_field_autofill(
                &field.name,
                struct_name,
                owning_package,
                spread_span,
            ),
            _ => {
                resolve::private_field_spread(&field.name, struct_name, owning_package, spread_span)
            }
        };

        self.sink.push(diag);
    }

    fn grant_struct_construction(
        &mut self,
        struct_fields: &StructFields,
        assignments: &[StructFieldAssignment],
        spread: &StructSpread,
        struct_call_ty: Type,
        span: Span,
    ) -> Type {
        self.mark_writable_initializer_uses(
            struct_fields
                .iter()
                .filter(|f| f.ty.demotion_changes())
                .map(|f| &f.name),
            assignments,
        );

        let grant = self.construction_grant(
            struct_fields.iter().map(|f| (&f.name, &f.ty)),
            assignments,
            spread,
        );
        if self.apply_construction_grant(span, grant) {
            struct_call_ty.make_writable()
        } else {
            struct_call_ty
        }
    }

    fn mark_writable_initializer_uses<'f>(
        &mut self,
        mut_field_names: impl Iterator<Item = &'f EcoString>,
        assignments: &[StructFieldAssignment],
    ) {
        let assignments = index_by_name(assignments, |a| a.name.as_str());
        for name in mut_field_names {
            if let Some(assignment) = assignments.get(name.as_str())
                && let Some((binding_id, _)) = self.binding_for_place(&assignment.value)
            {
                self.facts.mark_alias_mutated(binding_id);
            }
        }
    }

    fn construction_grant<'f>(
        &self,
        fields: impl Iterator<Item = (&'f EcoString, &'f Type)>,
        assignments: &[StructFieldAssignment],
        spread: &StructSpread,
    ) -> ConstructionGrant {
        let missing = match spread {
            StructSpread::Autofill { .. } => MissingFieldSource::Zero,
            StructSpread::From(base) => MissingFieldSource::Spread(base),
            StructSpread::None => MissingFieldSource::Absent,
        };
        let assignments = index_by_name(assignments, |a| a.name.as_str());
        self.components_grant_write(
            fields.map(|(name, ty)| {
                let value = assignments.get(name.as_str()).map(|a| a.value.as_ref());
                (name.to_string(), ty.clone(), value)
            }),
            missing,
        )
    }

    fn record_struct_literal<'f>(
        &mut self,
        id: ExpressionId,
        fields: impl Iterator<Item = (&'f EcoString, &'f Type)>,
        assignments: &[StructFieldAssignment],
        target: LiteralTarget<'_>,
    ) {
        let LiteralTarget {
            map,
            instance,
            via_alias,
        } = target;
        let assigned = index_by_name(assignments, |a| a.name.as_str());
        let mut unset_fields = Vec::new();
        let mut seen = FxHashSet::default();
        for (name, ty) in fields {
            if !seen.insert(name) {
                continue;
            }
            self.record_field_selection(FieldKey::Literal(id, name.clone()), ty, instance);
            if !assigned.contains_key(name.as_str()) {
                unset_fields.push((name.clone(), substitute(ty, map)));
            }
        }
        self.facts.add_struct_literal(
            id,
            CheckedStructLiteral {
                unset_fields,
                via_alias,
            },
        );
    }

    fn infer_struct_spread(&mut self, spread: StructSpread, target_ty: &Type) -> StructSpread {
        match spread {
            StructSpread::None => StructSpread::None,
            StructSpread::From(s) => {
                let inferred =
                    self.with_value_context(|checker| checker.infer_expression(*s, target_ty));
                StructSpread::From(Box::new(inferred))
            }
            StructSpread::Autofill { span } => StructSpread::Autofill { span },
        }
    }
}
