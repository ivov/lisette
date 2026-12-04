use crate::model::facts::obligations::{ValueUseObligation, ValueUseObligations};
use crate::settle::value_uses::adaptation::Mismatch;
use crate::settle::value_uses::positions::{LoopSlot, fallible_block_source, passes_slot_inward};
use crate::settle::value_uses::uninferred::{
    Uninferred, UninferredKind, has_unhinted_variable_or_uninferred,
};
use rustc_hash::{FxHashMap, FxHashSet};
use std::mem;

use syntax::ast::{Expression, ExpressionId, MatchArm, Span};
use syntax::program::{
    Adaptation, CallOperation, CalleeName, CheckedBodiesBuilder, CheckedCallee, CheckedValueUse,
    ConformanceWitness, MethodName, ReceiverCoercion, ValueUseKey, is_go_import, resolved_callee,
    resolved_instantiation,
};
use syntax::types::{CompoundKind, Type};

use crate::infer::core::context::InferCtx;
use crate::infer::rules::never;
use crate::model::store::Store;
use crate::settle::unresolved::variables_reported_as_uninferred;
use crate::task::internal_error::report_internal_error;
use diagnostics::LisetteDiagnostic;

use crate::infer::core::obligations::{supplying_interface_method, unaliased_callee};

mod adaptation;
mod equality;
mod positions;
mod uninferred;

pub(crate) fn check_value_uses(ctx: &mut InferCtx<'_>, items: &[Expression], file_id: u32) {
    let ValueUseObligations {
        uses: obligations,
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
        obligations: FxHashMap::with_capacity_and_hasher(obligations.len(), Default::default()),
        callees: callees.into_iter().collect(),
        receiver_coercions: receiver_coercions.into_iter().collect(),
        bodies: CheckedBodiesBuilder::default(),
        failures: Vec::new(),
        mismatches: Vec::new(),
        valueless_type_arguments: Vec::new(),
        uninferred: Vec::new(),
        loop_slots: Vec::new(),
        failure_slots: Vec::new(),
        delegated_witnesses: Vec::new(),
        delegation_converts: Vec::new(),
        discards_next: false,
        lambdas_in_go_function_slots: Vec::new(),
        keeps_uses: ctx.state.keeps_all_checked_bodies
            || ctx.facts.files_with_unspellable_types().contains(&file_id),
        error_depth: 0,
    };

    for obligation in obligations {
        let key = obligation.key;
        if checker.obligations.insert(key, obligation).is_some() {
            report_internal_error(
                &ctx.sink,
                None,
                &format!("two obligations share the key {key:?}"),
            );
        }
    }
    for item in items {
        checker.check_discarded_use(item);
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
    record_selected_equalities(ctx, items, &mut bodies);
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
    items: &[Expression],
    bodies: &mut CheckedBodiesBuilder,
) {
    let mut equalities = Vec::new();
    for item in items {
        equality::select_equalities(
            ctx.store,
            ctx.cursor.package_id(),
            bodies.records(),
            item,
            &mut equalities,
        );
    }
    for (expression, recipe) in equalities {
        ctx.facts.add_selected_equality(expression, recipe.clone());
        bodies.insert_equality(expression, recipe);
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

fn method_value_operation(store: &Store, method: &MethodName) -> CallOperation {
    let (owner, member) = (method.owner.as_str(), method.name.as_str());
    let Some(method) = store.get_method(owner, member) else {
        return CallOperation::Function;
    };
    let takes_receiver = method
        .ty
        .unwrap_forall()
        .get_function_params()
        .and_then(<[_]>::first)
        .is_some_and(|receiver| {
            matches!(receiver.ty.strip_refs(), Type::Nominal { id, .. } if id.as_str() == owner)
        });
    if !takes_receiver {
        CallOperation::Function
    } else if store.is_ufcs_method(owner, member) {
        CallOperation::UfcsFunction
    } else {
        CallOperation::ReceiverMethod {
            is_public: method.visibility.is_public(),
        }
    }
}

struct ValueUseChecker<'s> {
    store: &'s Store,
    obligations: FxHashMap<ValueUseKey, ValueUseObligation>,
    callees: FxHashMap<ValueUseKey, CheckedCallee>,
    receiver_coercions: FxHashMap<ValueUseKey, ReceiverCoercion>,
    bodies: CheckedBodiesBuilder,
    failures: Vec<(Span, &'static str)>,
    mismatches: Vec<Mismatch>,
    valueless_type_arguments: Vec<LisetteDiagnostic>,
    uninferred: Vec<Uninferred>,
    loop_slots: Vec<Option<LoopSlot>>,
    failure_slots: Vec<Type>,
    delegated_witnesses: Vec<ConformanceWitness>,
    delegation_converts: Vec<bool>,
    discards_next: bool,
    lambdas_in_go_function_slots: Vec<ExpressionId>,
    keeps_uses: bool,
    error_depth: usize,
}

impl ValueUseChecker<'_> {
    fn check_value_use(&mut self, expression: &Expression, inherited: Option<Type>) {
        self.check_converting_use(expression, inherited);
    }

    fn check_converting_use(
        &mut self,
        expression: &Expression,
        inherited: Option<Type>,
    ) -> Option<bool> {
        let expression = expression.unwrap_parens();
        if expression.type_ref().is_some_and(Type::is_error) {
            self.obligations.remove(&ValueUseKey::value(expression));
            self.check_child_uses(expression, &Type::ignored());
            return None;
        }
        if matches!(expression, Expression::Lambda { .. })
            && has_unhinted_variable_or_uninferred(&expression.get_type())
        {
            self.collect_uninferred(
                expression.get_span(),
                &expression.get_type(),
                UninferredKind::Closure,
                "this closure has an unresolved type",
            );
        }
        let key = ValueUseKey::value(expression);
        let is_discarded = mem::take(&mut self.discards_next);
        let (recorded, mut witnesses) = match self.obligations.remove(&key) {
            Some(obligation) => (Some(obligation.slot), obligation.witnesses),
            None => {
                self.fail(expression.get_span(), "this value has no checked slot");
                (None, Vec::new())
            }
        };

        let is_inherited = inherited.is_some();
        let Some(slot) = inherited.or(recorded) else {
            self.check_child_uses(expression, &Type::ignored());
            return None;
        };
        let is_discarded = is_discarded || slot.is_ignored();
        let use_slot = if is_discarded {
            Type::ignored()
        } else {
            self.value_slot(slot, expression)
        };
        if passes_slot_inward(expression) {
            let mark = self.delegated_witnesses.len();
            self.delegated_witnesses.extend(witnesses);
            self.delegation_converts.push(false);
            self.check_child_uses(expression, &use_slot);
            let converts = self.delegation_converts.pop().unwrap_or(false);
            self.delegated_witnesses.truncate(mark);
            self.keep_use(
                is_discarded,
                use_slot,
                Adaptation::Delegated { converts },
                expression,
            );
            self.mark_delegation_converts(is_inherited, converts);
            return Some(converts);
        }
        if is_inherited {
            witnesses.extend(self.delegated_witnesses.iter().cloned());
        }
        let adaptation = self.check_adaptation(
            &fallible_block_source(self.store, expression, &use_slot),
            &use_slot,
            expression.get_span(),
            &witnesses,
            false,
        );

        let converts = adaptation.converts();
        self.mark_delegation_converts(is_inherited, converts);
        self.check_child_uses(expression, &use_slot);
        self.keep_use(is_discarded, use_slot, adaptation, expression);
        Some(converts)
    }

    fn keep_use(
        &mut self,
        is_discarded: bool,
        use_slot: Type,
        adaptation: Adaptation,
        expression: &Expression,
    ) {
        let slot = if is_discarded {
            expression.get_type()
        } else {
            use_slot
        };
        self.keep_checked_use(slot, adaptation, expression);
    }

    fn value_slot(&mut self, slot: Type, expression: &Expression) -> Type {
        if self.store.unaliased(&slot).into_type().is_error() {
            return expression.get_type();
        }
        match slot {
            Type::Never => expression.get_type(),
            Type::Var { .. }
                if expression
                    .type_ref()
                    .is_some_and(|value_type| value_type.is_never() || value_type.is_error()) =>
            {
                expression.get_type()
            }
            slot if has_unhinted_variable_or_uninferred(&slot) => {
                self.collect_uninferred(
                    expression.get_span(),
                    &slot,
                    UninferredKind::Value,
                    "this value goes into a slot of unresolved type",
                );
                expression.get_type()
            }
            slot => slot,
        }
    }

    fn check_discarded_use(&mut self, expression: &Expression) {
        self.discards_next = true;
        self.check_value_use(expression, None);
    }

    fn check_branch_uses(
        &mut self,
        consequence: &Expression,
        alternative: Option<&Expression>,
        slot: &Type,
    ) {
        match alternative {
            Some(alternative) => {
                self.check_value_use(consequence, Some(slot.clone()));
                self.check_value_use(alternative, Some(slot.clone()));
            }
            None => self.check_discarded_use(consequence),
        }
    }

    fn check_unadapted_use(&mut self, expression: &Expression) {
        if self.check_converting_use(expression, None) == Some(true) {
            self.fail(
                expression.get_span(),
                "this position takes its value as it is, but the value converts",
            );
        }
    }

    fn mark_delegation_converts(&mut self, is_inherited: bool, converts: bool) {
        if is_inherited
            && converts
            && let Some(delegation) = self.delegation_converts.last_mut()
        {
            *delegation = true;
        }
    }

    fn check_match_arm_uses(&mut self, arms: &[MatchArm], slot: &Type) {
        for arm in arms {
            if let Some(guard) = &arm.guard {
                self.check_unadapted_use(guard);
            }
            self.check_value_use(&arm.expression, Some(slot.clone()));
        }
    }

    fn in_failure_slot(&mut self, slot: Option<Type>, walk: impl FnOnce(&mut Self)) {
        let pushed = slot.is_some();
        self.failure_slots.extend(slot);
        walk(self);
        if pushed {
            self.failure_slots.pop();
        }
    }

    fn check_function_body(&mut self, function: &Expression, body: &Expression) {
        let failure_slot = match function.get_type().unwrap_forall() {
            Type::Function(function) => Some((*function.return_type).clone()),
            Type::Error(reported) => Some(Type::Error(*reported)),
            _ => None,
        };
        self.in_failure_slot(failure_slot, |checker| {
            checker.in_loop(None, |checker| checker.check_value_use(body, None));
        });
    }

    fn in_loop(&mut self, slot: Option<LoopSlot>, walk: impl FnOnce(&mut Self)) {
        self.loop_slots.push(slot);
        walk(self);
        self.loop_slots.pop();
    }

    fn check_explicit_source_use(
        &mut self,
        key: ValueUseKey,
        span: Span,
        reason: &'static str,
        is_cast: bool,
    ) {
        let Some(ValueUseObligation {
            source: Some(source),
            slot,
            witnesses,
            ..
        }) = self.obligations.remove(&key)
        else {
            self.fail(span, reason);
            return;
        };
        let adaptation = self.check_adaptation(&source, &slot, span, &witnesses, is_cast);
        self.bodies.insert_use(
            key,
            CheckedValueUse {
                slot,
                adaptation,
                span,
            },
        );
    }

    fn check_callee(&mut self, callee: &Expression) {
        let callee = callee.unwrap_value_wrappers();
        let key = ValueUseKey::value(callee);
        let Some(checked) = self.callees.get(&key).cloned() else {
            self.fail(callee.get_span(), "this call has no selected operation");
            return;
        };
        let declared = checked
            .name
            .as_ref()
            .and_then(|name| self.declared_type(name));
        if let Some(diagnostic) =
            never::type_argument_without_values(self.store, callee, &checked, declared)
        {
            self.valueless_type_arguments.push(diagnostic);
        }
        if let Some(Type::Forall { vars, .. }) = checked
            .name
            .as_ref()
            .and_then(|name| self.declared_type(name))
            && vars
                .iter()
                .any(|name| checked.type_arguments.get(name).is_none())
        {
            self.fail(callee.get_span(), "this call has no checked type arguments");
        }
        self.bodies.insert_callee(key, checked);
    }

    fn check_function_value(&mut self, expression: &Expression) {
        let key = ValueUseKey::value(expression);
        if self.bodies.records().callee(&key).is_some()
            || self
                .store
                .resolve_to_function_type(expression.get_type().unwrap_forall())
                .is_none()
        {
            return;
        }
        let name = resolved_callee(expression).map(|name| unaliased_callee(self.store, name));
        let checked = CheckedCallee {
            operation: name
                .as_ref()
                .and_then(CalleeName::method)
                .map_or(CallOperation::Function, |method| {
                    method_value_operation(self.store, method)
                }),
            name,
            type_arguments: resolved_instantiation(expression)
                .cloned()
                .unwrap_or_default(),
            copies_storage: false,
            binds_receiver: false,
            interface_method: supplying_interface_method(self.store, expression, Type::clone),
            span: expression.get_span(),
        };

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

    fn check_receiver_use(&mut self, receiver: &Expression, change: ReceiverCoercion) {
        let receiver = receiver.unwrap_parens();
        let key = ValueUseKey::value(receiver);
        if !self.obligations.contains_key(&key) {
            self.fail(receiver.get_span(), "this receiver has no checked slot");
        }
        let source = receiver.get_type();
        let slot = match change {
            ReceiverCoercion::AutoAddress => Type::Compound {
                kind: CompoundKind::Ref,
                args: vec![source.clone()].into(),
                writable: false,
            },
            ReceiverCoercion::AutoDeref => {
                match self.store.unaliased(&source).into_type().inner() {
                    Some(pointee) => pointee,
                    None => {
                        self.fail(
                            receiver.get_span(),
                            "this receiver reads through no reference",
                        );
                        source.clone()
                    }
                }
            }
        };

        self.keep_checked_use(slot, Adaptation::Receiver(change), receiver);
        self.check_child_uses(receiver, &source);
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
