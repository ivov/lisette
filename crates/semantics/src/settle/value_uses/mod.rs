use crate::model::facts::obligations::{
    CalleeObligation, EqualityObligation, EqualityUse, ValueSourceKind, ValueUseMode,
    ValueUseObligation, ValueUseObligations,
};
use crate::settle::value_uses::adaptation::Mismatch;
use crate::settle::value_uses::uninferred::{
    Uninferred, UninferredKind, has_unhinted_variable_or_uninferred,
};
use rustc_hash::{FxHashMap, FxHashSet};

use syntax::ast::{Expression, ExpressionId, Span};
use syntax::program::{
    Adaptation, CalleeName, CheckedBodiesBuilder, CheckedValueUse, ReceiverCoercion, ValueUseKey,
    is_go_import,
};
use syntax::types::{CompoundKind, Type};

use crate::infer::core::context::InferCtx;
use crate::infer::rules::never;
use crate::model::store::Store;
use crate::settle::unresolved::variables_reported_as_uninferred;
use crate::types::comparability::select_equality;
use diagnostics::LisetteDiagnostic;

mod adaptation;
mod graph;
mod uninferred;

pub(crate) fn check_value_uses(ctx: &mut InferCtx<'_>, items: &[Expression], file_id: u32) {
    let ValueUseObligations {
        uses: obligations,
        suppliers,
        failure_targets,
        equalities,
        callees,
        receiver_coercions,
        selected_witnesses: _,
        implicit_units,
        operand_conversions,
        struct_literals,
        field_selections,
        rejected_values,
    } = ctx.facts.take_value_uses();

    let mut checker = ValueUseChecker {
        store: ctx.store,
        obligations,
        destinations: suppliers
            .iter()
            .flat_map(|(owner, values)| {
                values
                    .iter()
                    .map(move |value| (*value, ValueUseKey::value_id(*owner)))
            })
            .collect(),
        suppliers,
        slots: FxHashMap::default(),
        adaptations: FxHashMap::default(),
        callees,
        receiver_coercions: receiver_coercions.into_iter().collect(),
        bodies: CheckedBodiesBuilder::default(),
        failures: Vec::new(),
        mismatches: Vec::new(),
        valueless_type_arguments: Vec::new(),
        uninferred: Vec::new(),
        lambdas_in_go_function_slots: Vec::new(),
        keeps_uses: ctx.state.keeps_all_checked_bodies
            || ctx.facts.files_with_unspellable_types().contains(&file_id),
        error_depth: 0,
    };

    for item in items {
        checker.check_expression(item);
    }
    for (key, source, target) in failure_targets {
        if checker.store.unaliased(&source).into_type().demoted()
            == checker.store.unaliased(&target).into_type().demoted()
        {
            checker.bodies.insert_forwarded_failure_id(key.expression());
        }
    }
    let ValueUseChecker {
        mut bodies,
        mut failures,
        mut mismatches,
        valueless_type_arguments,
        mut uninferred,
        lambdas_in_go_function_slots,
        keeps_uses,
        ..
    } = checker;

    for (if_let, unit) in implicit_units {
        bodies.insert_implicit_unit(if_let, unit);
    }
    for (binary, conversion) in operand_conversions {
        bodies.insert_operand_conversion(binary, conversion);
    }
    for (literal, record) in struct_literals {
        bodies.insert_struct_literal(literal, record);
    }
    for (key, selection) in field_selections {
        bodies.insert_field_selection(key, selection);
    }
    record_selected_equalities(ctx, equalities, &mut bodies);
    for (key, callee) in bodies.records().callees() {
        ctx.facts
            .add_selected_operation(key.expression(), callee.operation.clone());
    }
    let mut rejected = ctx.sink.error_label_spans(file_id);
    rejected.extend(rejected_values);
    let is_rejected = |span: &Span| rejected.iter().any(|error| overlaps(error, span));
    failures.retain(|(span, _)| !is_rejected(span));
    mismatches.retain(|mismatch| !is_rejected(&mismatch.span));
    uninferred.retain(|value| !is_rejected(&value.span));
    if !valueless_type_arguments.is_empty() {
        for diagnostic in valueless_type_arguments {
            ctx.sink.push(diagnostic);
        }
        return;
    }
    if rejected.is_empty() && failures.is_empty() && mismatches.is_empty() && uninferred.is_empty()
    {
        ctx.facts
            .add_lambdas_in_go_function_slots(lambdas_in_go_function_slots);
        if keeps_uses {
            ctx.facts.merge_checked_bodies(bodies);
        }
    }
    report_uninferred_values(ctx, uninferred);
    report_value_use_failures(ctx, mismatches, failures);
}

fn record_selected_equalities(
    ctx: &mut InferCtx<'_>,
    obligations: Vec<EqualityObligation>,
    bodies: &mut CheckedBodiesBuilder,
) {
    use syntax::program::EqualityRecipe;
    for obligation in obligations {
        let ty = match obligation.kind {
            EqualityUse::Collection(kind) => {
                let ty = ctx.store.unaliased(&obligation.ty.strip_refs()).into_type();
                if !matches!(&ty, Type::Compound { kind: actual, .. } if *actual == kind) {
                    continue;
                }
                ty
            }
            EqualityUse::Assertion => obligation.ty,
        };
        let recipe = select_equality(ctx.store, &ty, ctx.cursor.package_id(), &[]);
        if matches!(obligation.kind, EqualityUse::Assertion) && recipe == EqualityRecipe::Operator {
            continue;
        }
        ctx.facts
            .add_selected_equality(obligation.expression, recipe.clone());
        bodies.insert_equality(obligation.expression, recipe);
    }
}

fn overlaps(left: &Span, right: &Span) -> bool {
    left.byte_offset < right.byte_offset + right.byte_length.max(1)
        && right.byte_offset < left.byte_offset + left.byte_length.max(1)
}

fn report_uninferred_values(ctx: &mut InferCtx<'_>, uninferred: Vec<Uninferred>) {
    let mut reported_variables = if uninferred.is_empty() {
        FxHashSet::default()
    } else {
        variables_reported_as_uninferred(ctx)
    };
    for value in uninferred {
        let is_new = value.variables.iter().fold(false, |is_new, variable| {
            reported_variables.insert(*variable) | is_new
        });
        if !is_new {
            continue;
        }
        ctx.sink.push(match value.kind {
            UninferredKind::Closure => diagnostics::infer::closure_not_inferred(value.span),
            UninferredKind::Value => diagnostics::infer::type_must_be_known(value.span),
        });
    }
}

fn report_value_use_failures(
    ctx: &mut InferCtx<'_>,
    mismatches: Vec<Mismatch>,
    failures: Vec<(Span, &'static str)>,
) {
    for mismatch in mismatches {
        let expected = mismatch.slot.to_string();
        let found = mismatch.source.to_string();
        ctx.sink.push(match (&mismatch.source, &mismatch.slot) {
            (Type::Function(source), Type::Function(slot))
                if source.return_type.is_never() && !slot.return_type.is_never() =>
            {
                diagnostics::infer::never_function_value(&expected, &found, mismatch.span)
            }
            _ => diagnostics::infer::no_go_conversion(&expected, &found, mismatch.span),
        });
    }
    for (span, reason) in failures {
        ctx.sink
            .push(diagnostics::infer::unchecked_value_use(reason, span));
    }
}

struct ValueUseChecker<'s> {
    store: &'s Store,
    obligations: FxHashMap<ValueUseKey, ValueUseObligation>,
    callees: FxHashMap<ValueUseKey, CalleeObligation>,
    receiver_coercions: FxHashMap<ValueUseKey, ReceiverCoercion>,
    bodies: CheckedBodiesBuilder,
    failures: Vec<(Span, &'static str)>,
    mismatches: Vec<Mismatch>,
    valueless_type_arguments: Vec<LisetteDiagnostic>,
    uninferred: Vec<Uninferred>,
    suppliers: FxHashMap<ExpressionId, Vec<ValueUseKey>>,
    destinations: FxHashMap<ValueUseKey, ValueUseKey>,
    slots: FxHashMap<ValueUseKey, Type>,
    adaptations: FxHashMap<ValueUseKey, Adaptation>,
    lambdas_in_go_function_slots: Vec<ExpressionId>,
    keeps_uses: bool,
    error_depth: usize,
}

impl ValueUseChecker<'_> {
    fn check_expression(&mut self, expression: &Expression) {
        let expression = expression.unwrap_parens();
        let is_error = expression.type_ref().is_some_and(Type::is_error);
        if !is_error {
            self.check_recorded_use(expression);
        }
        self.error_depth += usize::from(is_error);
        self.check_callee(ValueUseKey::value(expression));
        if !matches!(expression, Expression::Interface { .. }) {
            expression.for_each_child(|child| self.check_expression(child));
        }
        for key in [
            ValueUseKey::cast_operand(expression.id()),
            ValueUseKey::propagated_error(expression),
        ] {
            if let Some(obligation) = self.obligations.get(&key).cloned() {
                let adaptation = self.adaptation(key);
                self.bodies.insert_use(
                    key,
                    CheckedValueUse {
                        slot: obligation.slot,
                        adaptation,
                        span: obligation.span,
                    },
                );
            }
        }
        self.error_depth -= usize::from(is_error);
    }

    fn check_recorded_use(&mut self, expression: &Expression) {
        let key = ValueUseKey::value(expression);
        let Some(obligation) = self.obligations.get(&key).cloned() else {
            self.fail(expression.get_span(), "this value has no checked slot");
            return;
        };
        if obligation.source_kind == ValueSourceKind::Closure
            && has_unhinted_variable_or_uninferred(&expression.get_type())
        {
            self.collect_uninferred(
                obligation.span,
                &expression.get_type(),
                UninferredKind::Closure,
                "this closure has an unresolved type",
            );
        }
        let use_slot = self.effective_slot(key);
        let adaptation = self.adaptation(key);
        if obligation.mode == ValueUseMode::Unadapted
            && !self.receiver_coercions.contains_key(&key)
            && adaptation.converts()
        {
            self.fail(
                obligation.span,
                "this position takes its value as it is, but the value converts",
            );
        }
        let slot = if use_slot.is_ignored() {
            expression.get_type()
        } else {
            use_slot
        };
        let slot = match self.receiver_coercions.get(&key).copied() {
            Some(change) => self.receiver_slot(&expression.get_type(), change, obligation.span),
            None => slot,
        };
        self.keep_checked_use(slot, adaptation, expression);
    }

    fn check_callee(&mut self, key: ValueUseKey) {
        let Some(obligation) = self.callees.get(&key).cloned() else {
            return;
        };
        let checked = obligation.selected;
        let declared = checked
            .name
            .as_ref()
            .and_then(|name| self.declared_type(name))
            .cloned();
        if let Some(label) = obligation.call_label {
            if let Some(diagnostic) =
                never::type_argument_without_values(self.store, &label, &checked, declared.as_ref())
            {
                self.valueless_type_arguments.push(diagnostic);
            }
            if let Some(Type::Forall { vars, .. }) = declared
                && vars
                    .iter()
                    .any(|name| checked.type_arguments.get(name).is_none())
            {
                self.fail(checked.span, "this call has no checked type arguments");
            }
        } else if self
            .obligations
            .get(&key)
            .map(|value| &value.source)
            .and_then(|ty| self.store.resolve_to_function_type(ty.unwrap_forall()))
            .is_none()
        {
            return;
        }
        self.bodies.insert_callee(key, checked);
    }

    fn declared_type(&self, name: &CalleeName) -> Option<&Type> {
        match name {
            CalleeName::Definition(definition) => self
                .store
                .get_definition(definition)
                .map(|declared| &declared.ty),
            CalleeName::Method(method) => self
                .store
                .get_method(&method.owner, &method.name)
                .map(|declared| &declared.ty),
        }
    }

    fn receiver_slot(&mut self, source: &Type, change: ReceiverCoercion, span: Span) -> Type {
        match change {
            ReceiverCoercion::AutoAddress => Type::Compound {
                kind: CompoundKind::Ref,
                args: vec![source.clone()].into(),
                writable: false,
            },
            ReceiverCoercion::AutoDeref => self
                .store
                .unaliased(source)
                .into_type()
                .inner()
                .unwrap_or_else(|| {
                    self.fail(span, "this receiver reads through no reference");
                    source.clone()
                }),
        }
    }

    fn keep_checked_use(&mut self, slot: Type, adaptation: Adaptation, expression: &Expression) {
        if matches!(expression, Expression::Lambda { .. })
            && matches!(&slot, Type::Nominal { id, .. } if is_go_import(id))
            && self.store.resolve_to_function_type(&slot).is_some()
        {
            self.lambdas_in_go_function_slots
                .push(ValueUseKey::value(expression).expression());
        }
        if !self.keeps_uses {
            return;
        }
        self.bodies.insert_use(
            ValueUseKey::value(expression),
            CheckedValueUse {
                slot,
                adaptation,
                span: expression.get_span(),
            },
        );
    }

    fn fail(&mut self, span: Span, reason: &'static str) {
        if self.error_depth == 0 {
            self.failures.push((span, reason));
        }
    }
}
