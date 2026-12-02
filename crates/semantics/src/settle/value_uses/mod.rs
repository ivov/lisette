use crate::model::facts::deferred::{ValueUseObligation, ValueUseObligations};
use crate::settle::value_uses::adaptation::Mismatch;
use crate::settle::value_uses::positions::{LoopSlot, delegates, fallible_block_source};
use crate::settle::value_uses::uninferred::{Uninferred, UninferredKind, is_unresolved};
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
use crate::infer::core::equality;
use crate::infer::rules::never;
use crate::input::diagnostics::report_internal_error;
use crate::model::store::Store;
use crate::settle::unresolved::variables_reported_by_deferred_pass;
use diagnostics::LisetteDiagnostic;

use crate::infer::core::obligations::{supplying_interface_method, unaliased_callee};

mod adaptation;
mod positions;
mod uninferred;

/// Turn the frozen obligations of one file into published adaptations, once every value use passes the check.
pub(crate) fn finalize_value_uses(ctx: &mut InferCtx<'_>, items: &[Expression], file_id: u32) {
    let ValueUseObligations {
        uses: obligations,
        callees,
        receivers,
        selected_witnesses: _,
        implicit_units,
        operand_conversions,
        struct_literals,
        field_selections,
    } = ctx.facts.take_value_uses();
    let mut finalizer = Finalizer {
        store: ctx.store,
        obligations: FxHashMap::with_capacity_and_hasher(obligations.len(), Default::default()),
        callees: callees.into_iter().collect(),
        receivers: receivers.into_iter().collect(),
        bodies: CheckedBodiesBuilder::default(),
        failures: Vec::new(),
        mismatches: Vec::new(),
        valueless_type_arguments: Vec::new(),
        uninferred: Vec::new(),
        loop_slots: Vec::new(),
        failure_slots: Vec::new(),
        delegated_witnesses: Vec::new(),
        delegations: Vec::new(),
        discards_next: false,
        lambdas_in_go_function_slots: Vec::new(),
        keeps_uses: ctx.state.keeps_all_checked_bodies
            || ctx.facts.files_with_unspellable_types().contains(&file_id),
    };
    for obligation in obligations {
        let key = obligation.key;
        if finalizer.obligations.insert(key, obligation).is_some() {
            report_internal_error(
                &ctx.sink,
                None,
                &format!("two obligations share the key {key:?}"),
            );
        }
    }
    for item in items {
        finalizer.discarded_use(item);
    }
    let Finalizer {
        mut bodies,
        failures,
        mismatches,
        valueless_type_arguments,
        uninferred,
        lambdas_in_go_function_slots,
        keeps_uses,
        ..
    } = finalizer;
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
    for (key, callee) in bodies.records().callees() {
        ctx.facts
            .add_selected_operation(key.expression(), callee.operation.clone());
    }
    let has_errors = ctx
        .sink
        .any(|diagnostic| diagnostic.is_error() && diagnostic.file_id() == Some(file_id));
    if has_errors {
        return;
    }
    if !valueless_type_arguments.is_empty() {
        for diagnostic in valueless_type_arguments {
            ctx.sink.push(diagnostic);
        }
        return;
    }
    if failures.is_empty() && mismatches.is_empty() && uninferred.is_empty() {
        ctx.facts
            .add_lambdas_in_go_function_slots(lambdas_in_go_function_slots);
        if keeps_uses {
            ctx.facts.merge_checked_bodies(bodies);
        }
    }
    let mut reported_variables = if uninferred.is_empty() {
        FxHashSet::default()
    } else {
        variables_reported_by_deferred_pass(ctx)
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

/// The operation that a function value naming the declaration `definition` runs when it is called.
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

struct Finalizer<'s> {
    store: &'s Store,
    obligations: FxHashMap<ValueUseKey, ValueUseObligation>,
    callees: FxHashMap<ValueUseKey, CheckedCallee>,
    receivers: FxHashMap<ValueUseKey, ReceiverCoercion>,
    bodies: CheckedBodiesBuilder,
    failures: Vec<(Span, &'static str)>,
    mismatches: Vec<Mismatch>,
    valueless_type_arguments: Vec<LisetteDiagnostic>,
    uninferred: Vec<Uninferred>,
    loop_slots: Vec<Option<LoopSlot>>,
    failure_slots: Vec<Type>,
    /// The conformances that enclosing delegating constructs selected for the value they produce.
    delegated_witnesses: Vec<ConformanceWitness>,
    /// For each enclosing delegating construct, whether a value it produces converts.
    delegations: Vec<bool>,
    /// Whether the position of the next value use discards its value.
    discards_next: bool,
    lambdas_in_go_function_slots: Vec<ExpressionId>,
    keeps_uses: bool,
}

impl Finalizer<'_> {
    /// Check one value use, in the slot that a delegating parent passes down if any.
    fn value_use(&mut self, expression: &Expression, inherited: Option<Type>) {
        self.converting_use(expression, inherited);
    }

    /// Check one value use, and tell whether its adaptation converts, when the walk publishes one.
    fn converting_use(&mut self, expression: &Expression, inherited: Option<Type>) -> Option<bool> {
        let expression = expression.unwrap_parens();
        if matches!(expression, Expression::Lambda { .. }) && is_unresolved(&expression.get_type())
        {
            self.not_inferred(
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
            self.positions(expression, &Type::ignored());
            return None;
        };
        // A discarded value keeps its own type, and the values that a discarded construct produces are discarded too.
        let is_discarded = is_discarded || slot.is_ignored();
        let use_slot = if is_discarded {
            Type::ignored()
        } else {
            self.value_slot(slot, expression)
        };
        if delegates(expression) {
            let mark = self.delegated_witnesses.len();
            self.delegated_witnesses.extend(witnesses);
            self.delegations.push(false);
            self.positions(expression, &use_slot);
            let converts = self.delegations.pop().unwrap_or(false);
            self.delegated_witnesses.truncate(mark);
            self.publish_use(
                is_discarded,
                use_slot,
                Adaptation::Delegated { converts },
                expression,
            );
            self.mark_produced(is_inherited, converts);
            return Some(converts);
        }
        if is_inherited {
            witnesses.extend(self.delegated_witnesses.iter().cloned());
        }
        let adaptation = self.adaptation(
            &fallible_block_source(self.store, expression, &use_slot),
            &use_slot,
            expression.get_span(),
            &witnesses,
            false,
        );
        let converts = adaptation.converts();
        self.mark_produced(is_inherited, converts);
        self.positions(expression, &use_slot);
        self.publish_use(is_discarded, use_slot, adaptation, expression);
        Some(converts)
    }

    fn publish_use(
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
        self.publish(slot, adaptation, expression);
    }

    /// The slot that `expression` goes into, where a slot that no value reaches or that already reported an error takes the type of the value.
    fn value_slot(&mut self, slot: Type, expression: &Expression) -> Type {
        match slot {
            Type::Never | Type::Error(_) => expression.get_type(),
            // A value that never arrives, or that already reported an error, constrains no slot.
            Type::Var { .. }
                if expression
                    .type_ref()
                    .is_some_and(|value_type| value_type.is_never() || value_type.is_error()) =>
            {
                expression.get_type()
            }
            slot if is_unresolved(&slot) => {
                self.not_inferred(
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

    /// Check a value use whose value its position discards, such as a loop body.
    fn discarded_use(&mut self, expression: &Expression) {
        self.discards_next = true;
        self.value_use(expression, None);
    }

    /// Check the branches of an `if`, which discards the value of a branch with no alternative.
    fn branches(
        &mut self,
        consequence: &Expression,
        alternative: Option<&Expression>,
        slot: &Type,
    ) {
        match alternative {
            Some(alternative) => {
                self.value_use(consequence, Some(slot.clone()));
                self.value_use(alternative, Some(slot.clone()));
            }
            None => self.discarded_use(consequence),
        }
    }

    /// Check a value use in a position that takes the value as it is, such as a match subject.
    fn unadapted_use(&mut self, expression: &Expression) {
        if self.converting_use(expression, None) == Some(true) {
            self.fail(
                expression.get_span(),
                "this position takes its value as it is, but the value converts",
            );
        }
    }

    /// Tell the delegating construct that this produced value converts, when it does.
    fn mark_produced(&mut self, is_inherited: bool, converts: bool) {
        if is_inherited
            && converts
            && let Some(delegation) = self.delegations.last_mut()
        {
            *delegation = true;
        }
    }

    fn match_arms(&mut self, arms: &[MatchArm], slot: &Type) {
        for arm in arms {
            if let Some(guard) = &arm.guard {
                self.unadapted_use(guard);
            }
            self.value_use(&arm.expression, Some(slot.clone()));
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

    fn function_body(&mut self, function: &Expression, body: &Expression) {
        let failure_slot = match function.get_type().unwrap_forall() {
            Type::Function(function) => Some((*function.return_type).clone()),
            Type::Error(reported) => Some(Type::Error(*reported)),
            _ => None,
        };
        self.in_failure_slot(failure_slot, |finalizer| {
            finalizer.in_loop(None, |finalizer| finalizer.value_use(body, None));
        });
    }

    /// Walk a loop body, where a `break` value goes into `slot`.
    fn in_loop(&mut self, slot: Option<LoopSlot>, walk: impl FnOnce(&mut Self)) {
        self.loop_slots.push(slot);
        walk(self);
        self.loop_slots.pop();
    }

    fn special_use(&mut self, key: ValueUseKey, span: Span, reason: &'static str, is_cast: bool) {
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
        let adaptation = self.adaptation(&source, &slot, span, &witnesses, is_cast);
        self.bodies.insert_use(
            key,
            CheckedValueUse {
                slot,
                adaptation,
                span,
            },
        );
    }

    /// Publish the selected operation of a callee.
    fn callee(&mut self, callee: &Expression) {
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

    /// Publish the declaration that a function value names, when no call selected it.
    fn function_value(&mut self, expression: &Expression) {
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

    /// The declared type of the function or method `definition`.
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

    /// A method receiver whose address the method takes, or whose reference it reads through.
    fn receiver_use(&mut self, receiver: &Expression, change: ReceiverCoercion) {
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
        self.publish(slot, Adaptation::Receiver(change), receiver);
        self.positions(receiver, &source);
    }

    fn publish(&mut self, slot: Type, adaptation: Adaptation, expression: &Expression) {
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
        self.failures.push((span, reason));
    }
}
