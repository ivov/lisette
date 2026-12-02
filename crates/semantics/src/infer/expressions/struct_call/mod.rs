use crate::infer::core::aliasing;
use crate::infer::expressions::struct_call::fields::index_by_name;
use crate::types::{relate, zero};
use rustc_hash::FxHashSet;

use crate::task::EnvResolve;
use crate::types::zero::MapZero;
use ecow::EcoString;
use syntax::ast::{
    Expression, ExpressionId, Span, StructFieldAssignment, StructFields, StructSpread,
};
use syntax::program::{
    AliasKind, CheckedStructLiteral, Definition, DefinitionBody, FieldKey, is_go_import,
};
use syntax::types::{SubstitutionMap, Type, substitute};

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::permission::{ConstructionGrant, MissingFieldSource};
use crate::model::store::Store;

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
    fn with_type(self, ty: Type, id: ExpressionId) -> Expression {
        Expression::StructCall {
            id,
            name: self.name,
            field_assignments: self.fields,
            spread: self.spread,
            ty,
            span: self.span,
        }
    }
}

struct ResolvedStruct {
    qualified_name: EcoString,
    ty: Type,
    fields: StructFields,
    alias_underlying: Option<Type>,
}

impl InferCtx<'_> {
    pub(super) fn infer_struct_call(
        &mut self,
        expression: Expression,
        expected_ty: &Type,
    ) -> Expression {
        let Expression::StructCall {
            name,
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
            fields: field_assignments,
            spread,
            span,
        };
        let store = self.store;

        if let Some(resolved) = self
            .as_struct(store, &literal)
            .or_else(|| self.as_alias_struct(store, &literal.name))
        {
            return self.infer_struct_call_for_struct(literal, resolved, expected_ty);
        }

        if let Some(qualified_name) = self.lookup_qualified_name(store, &literal.name)
            && let Some(qualified_name) = store.unaliased_name(&qualified_name)
            && let Some(Definition {
                ty: alias_ty,
                body:
                    DefinitionBody::TypeAlias {
                        alias, generics, ..
                    },
                ..
            }) = store.get_definition(&qualified_name)
            && matches!(alias, AliasKind::Opaque(_))
            && literal.fields.is_empty()
        {
            let via_alias = generics.is_empty();
            let alias_ty = alias_ty.clone();
            let (instantiated_ty, _) = self.instantiate(&alias_ty);
            self.unify(expected_ty, &instantiated_ty, &literal.span);
            let from_package = self.cursor.package_id().to_string();
            if self
                .has_zero(&instantiated_ty, &from_package, MapZero::Built)
                .is_err()
            {
                self.sink.push(diagnostics::infer::hidden_state_no_zero(
                    &instantiated_ty,
                    literal.span,
                ));
            }
            let id = self.fresh_expression_id();
            self.facts.add_struct_literal(
                id,
                CheckedStructLiteral {
                    unset_fields: Vec::new(),
                    via_alias,
                },
            );
            return literal.with_type(instantiated_ty, id);
        }

        if let Some(resolved) = self
            .as_alias_variant(store, &literal.name)
            .or_else(|| self.as_variant(store, &literal.name))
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
        } else {
            self.sink.report(diagnostics::infer::struct_not_found(
                &literal.name,
                literal.span,
            ))
        };
        let error_ty = Type::Error(reported);
        self.unify(expected_ty, &error_ty, &literal.span);
        self.infer_unresolved_struct_values(literal, &error_ty)
            .with_type(error_ty, self.fresh_expression_id())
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

    fn as_struct(&mut self, store: &Store, literal: &StructLiteral) -> Option<ResolvedStruct> {
        let qualified_name = self.lookup_qualified_name(store, &literal.name)?;
        let Definition {
            ty: struct_ty,
            body:
                DefinitionBody::Struct {
                    fields: struct_fields,
                    ..
                },
            ..
        } = store.get_definition(&qualified_name)?
        else {
            return None;
        };
        let struct_ty = struct_ty.clone();
        let struct_fields = struct_fields.clone();

        self.track_name_usage(
            store,
            &qualified_name,
            &literal.span,
            literal.name.len() as u32,
        );
        Some(ResolvedStruct {
            qualified_name,
            ty: struct_ty,
            fields: struct_fields,
            alias_underlying: None,
        })
    }

    fn as_alias_struct(&self, store: &Store, name: &str) -> Option<ResolvedStruct> {
        let qualified_name = self.lookup_qualified_name(store, name)?;
        let Definition {
            ty: alias_ty,
            body: DefinitionBody::TypeAlias { alias, .. },
            ..
        } = store.get_definition(&qualified_name)?
        else {
            return None;
        };
        let alias_ty = alias_ty.clone();
        let is_opaque = matches!(alias, AliasKind::Opaque(_));

        let underlying = (!is_opaque).then(|| store.unaliased(&alias_ty).into_type());
        let Some(Type::Nominal { id: struct_id, .. }) = &underlying else {
            return None;
        };
        let Definition {
            ty: struct_ty,
            body:
                DefinitionBody::Struct {
                    fields: struct_fields,
                    ..
                },
            ..
        } = store.get_definition(struct_id)?
        else {
            return None;
        };
        let struct_ty = struct_ty.clone();
        let struct_fields = struct_fields.clone();
        let struct_id_str: EcoString = struct_id.into();
        let alias_underlying = if matches!(&alias_ty, Type::Forall { .. }) {
            None
        } else {
            underlying
        };
        Some(ResolvedStruct {
            qualified_name: struct_id_str,
            ty: struct_ty,
            fields: struct_fields,
            alias_underlying,
        })
    }

    fn infer_struct_call_for_struct(
        &mut self,
        literal: StructLiteral,
        target: ResolvedStruct,
        expected_ty: &Type,
    ) -> Expression {
        let declared_ty = expected_ty.resolve_in(&self.env);
        let StructLiteral {
            name: struct_name,
            fields: field_assignments,
            spread,
            span,
        } = literal;
        let qualified_name = &target.qualified_name;
        let struct_fields = &target.fields;
        let store = self.store;
        let (struct_call_ty, map) = self.instantiate_struct_target(&target, expected_ty, span);
        let via_alias = target.alias_underlying.is_some();

        let new_spread = self.infer_struct_spread(spread, &struct_call_ty);

        let struct_package = store
            .package_for_qualified_name(qualified_name)
            .unwrap_or(qualified_name);
        let is_cross_package = struct_package != self.cursor.package_id()
            || struct_name
                .split_once('.')
                .is_some_and(|(prefix, _)| self.imports.namespace(prefix).is_some());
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
                    checker.sink.push(diagnostics::infer::private_field_access(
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

        let final_expected = self.unaliased_resolved(expected_ty);
        self.unify(&final_expected, &struct_call_ty, &span);
        self.mark_construction_typed_by_context(&struct_call_ty, &declared_ty, span);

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
            field_assignments: new_field_assignments,
            spread: new_spread,
            ty: struct_call_ty,
            span,
        }
    }

    fn instantiate_struct_target(
        &mut self,
        target: &ResolvedStruct,
        expected_ty: &Type,
        span: Span,
    ) -> (Type, SubstitutionMap) {
        let (struct_call_ty, map) = self.instantiate(&target.ty);

        if let Some(underlying) = &target.alias_underlying {
            self.unify(&struct_call_ty, underlying, &span);
        }

        let peeled_expected = self.unaliased_resolved(expected_ty);
        if relate::same_definition(&peeled_expected, &struct_call_ty)
            && !self.store.contains_unknown(&peeled_expected)
        {
            let _ = self.unify_speculatively(|this| {
                this.try_unify(&peeled_expected, &struct_call_ty, &span)
            });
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
        let denies_zero = is_go_import(&target.qualified_name)
            && !matches!(spread, StructSpread::From(_))
            && self
                .store
                .get_definition(&target.qualified_name)
                .is_some_and(|def| zero::go_struct_denies_zero(def, &target.fields));
        if denies_zero {
            self.sink.push(diagnostics::infer::hidden_state_no_zero(
                struct_call_ty,
                span,
            ));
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
        let is_go_imported = is_go_import(&target.qualified_name);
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
            .package_for_qualified_name(&target.qualified_name)
            .unwrap_or(&target.qualified_name);
        let Some(field) = target
            .fields
            .iter()
            .find(|field| !matched_fields.contains(&field.name) && !field.visibility.is_public())
        else {
            return;
        };
        let diag = match spread {
            StructSpread::Autofill { .. } => diagnostics::infer::private_field_in_autofill(
                &field.name,
                struct_name,
                owning_package,
                spread_span,
            ),
            _ => diagnostics::infer::private_field_in_spread(
                &field.name,
                struct_name,
                owning_package,
                spread_span,
            ),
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
                .filter(|f| self.store.demotion_changes(&f.ty))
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
                && let Some(root) = aliasing::place_root_name(assignment.value.unwrap_parens())
                && let Some(binding_id) = self.scopes.lookup_binding_id(&root)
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
