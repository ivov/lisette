use crate::lowering::abi::go_result_wrapping::WrapperOutcome;
use crate::lowering::abi::go_result_wrapping::{GoResultForm, NilGuard, WrapperTarget};
use crate::lowering::abi::layout_change::GoResultLayoutChange;
use crate::lowering::calls::call_site::CallSite;
use crate::lowering::calls::comma_ok::PairPayload;
use crate::lowering::calls::wrap_err::{FusedCall, WrapChain};
use crate::lowering::planner::queries::PlannerQueries;
use syntax::program::GoOptionRepresentation;

use crate::Planner;
use crate::lookup::facts::value_layout::{ResultProducer, ValueLayout};
use crate::lowering::abi::callable::CallableAbi;
use crate::lowering::abi::coercion_plan::{CoercionPlan, LayoutChange};
use crate::lowering::calls::call_plan::{CallPlan, CallableOrigin};
use crate::lowering::control_flow::propagation::plain_return;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::{Statement, assign, define_many};
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::values::GoExpression;
use crate::target::types::go_type::GoType;
use crate::target::types::return_abi::{CallableReturnAbi, LoweredReturnAbi, OptionReturnAbi};
use syntax::ast::Expression;
use syntax::program::SlotOrigin;
use syntax::types::Type;

#[derive(Clone, Copy)]
pub(in crate::lowering) struct LoweredProducer<'r> {
    pub(in crate::lowering) abi: &'r CallableReturnAbi,
    pub(in crate::lowering) producer: ResultProducer,
}

impl<'r> LoweredProducer<'r> {
    pub(in crate::lowering) fn of_call(abi: &'r CallableAbi, origin: CallableOrigin<'_>) -> Self {
        Self {
            abi: &abi.result,
            producer: origin.producer(),
        }
    }
}

impl Planner<'_> {
    pub(in crate::lowering) fn plan_go_abi_wrapped_call(
        &mut self,
        plan: &CallPlan<'_, '_>,
        result_ty: &Type,
    ) -> ValuePlan {
        let abi = &plan.resolved.abi;
        let origin = plan.resolved.origin;
        let change = self.queries().go_result_layout_change(abi, result_ty);
        let changed = change
            .as_ref()
            .is_some_and(|change| change.changes_layout());
        let call_plan = self.plan_call_expression(plan.site, None, ExpressionContext::value());
        let mut wrapped_in_place = false;
        let mut plan = call_plan.map_expression(|setup, call| {
            let shortcut = if changed {
                Err(call)
            } else {
                self.queries()
                    .wrap_go_result_in_place(call, abi, origin, result_ty)
            };

            let (wrap, value) = match shortcut {
                Ok(value) => (Vec::new(), value),
                Err(call) => {
                    let (wrap, outcome) = self.plan_abi_wrapping(
                        call,
                        LoweredProducer::of_call(abi, origin),
                        result_ty,
                        change,
                        WrapperTarget::FreshSlot,
                    );

                    (wrap, outcome.expect("wrapper produced no slot"))
                }
            };

            wrapped_in_place = wrap.is_empty() && !changed;
            setup.extend(wrap);
            value
        });

        if !wrapped_in_place {
            plan.make_observable();
        }
        plan
    }

    pub(in crate::lowering) fn plan_abi_wrapping(
        &mut self,
        call: GoExpression,
        producer: LoweredProducer<'_>,
        result_ty: &Type,
        change: Option<GoResultLayoutChange>,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, Option<GoExpression>) {
        let (changes, change) = match change {
            Some(GoResultLayoutChange::Payload(changes)) => (Some(changes), None),
            change => (None, change),
        };
        let changes = changes.as_ref();
        let named = |(statements, outcome): (Vec<Statement>, WrapperOutcome)| {
            (statements, outcome.map(GoExpression::identifier))
        };
        let change = match change {
            Some(GoResultLayoutChange::Whole(change)) => {
                let (statements, value) = change.lower(self, call);
                return place_wrapped_value(statements, value, target);
            }
            change => change,
        };
        let layout = self.facts.value_layout(result_ty, SlotOrigin::Lisette);
        let (statements, value) = match GoResultForm::of(producer.abi, producer.producer, &layout) {
            GoResultForm::Unwrapped => (Vec::new(), call),
            GoResultForm::Tuple { arity } => {
                let slot_layout_changes = match change {
                    Some(GoResultLayoutChange::Tuple(changes)) => Some(changes),
                    _ => None,
                };
                self.plan_tuple_result(call, arity, result_ty, slot_layout_changes.as_deref())
            }
            GoResultForm::BareError(parts) => {
                let error_change = changes.map(|changes| &changes.error);
                return named(self.lower_unit_result_wrapping(call, parts, error_change, target));
            }
            GoResultForm::Result { parts, abi } => {
                return named(self.lower_result_wrapping(call, parts, abi, changes, target));
            }
            GoResultForm::Partial { parts, encoding } => {
                return named(self.lower_partial_wrapping(call, parts, encoding, changes, target));
            }
            GoResultForm::CommaOk { parts, encoding } => {
                return named(self.lower_comma_ok_wrapping(call, parts, encoding, changes, target));
            }
            GoResultForm::Nullable(parts) => {
                return named(self.lower_nullable_wrapping(call, parts, target));
            }
            GoResultForm::Sentinel { parts, value } => {
                return named(self.lower_sentinel_wrapping(call, parts, value, target));
            }
        };

        place_wrapped_value(statements, value, target)
    }

    fn plan_tuple_result(
        &mut self,
        call: GoExpression,
        arity: usize,
        result_ty: &Type,
        slot_layout_changes: Option<&[LayoutChange]>,
    ) -> (Vec<Statement>, GoExpression) {
        let mut statements = Vec::new();
        let temps = self.create_temp_vars("ret", arity);
        statements.push(define_many(temps.clone(), call));
        let tuple = self.tuple_from_returns(&mut statements, temps, result_ty, slot_layout_changes);
        (statements, tuple)
    }

    pub(in crate::lowering) fn tuple_from_returns(
        &mut self,
        statements: &mut Vec<Statement>,
        temps: Vec<GoIdentifier>,
        tuple_ty: &Type,
        slot_layout_changes: Option<&[LayoutChange]>,
    ) -> GoExpression {
        let declared;
        let changes = match slot_layout_changes {
            Some(changes) => changes,
            None => {
                declared = self.queries().slot_layout_changes(
                    &self.facts.lowered_tuple_slot_layouts(tuple_ty),
                    &self.facts.value_layout(tuple_ty, SlotOrigin::Lisette),
                );
                &declared
            }
        };
        let values: Vec<GoExpression> = temps
            .into_iter()
            .zip(changes)
            .map(|(value, change)| {
                self.plan_layout_change(statements, GoExpression::identifier(value), change)
            })
            .collect();

        let go_type = self.queries().go_type(tuple_ty);
        self.plan_tuple_from_vars(statements, go_type, values)
    }

    pub(in crate::lowering) fn try_lower_abi_wrapped_call_to(
        &mut self,
        plan: &CallPlan<'_, '_>,
        result_ty: &Type,
        target: WrapperTarget<'_>,
    ) -> Option<Vec<Statement>> {
        let abi = &plan.resolved.abi;
        let origin = plan.resolved.origin;
        if matches!(
            abi.result.lowered(),
            None | Some(LoweredReturnAbi::Tuple { .. })
        ) {
            return None;
        }
        let change = self.queries().go_result_layout_change(abi, result_ty);
        let (mut statements, call) = self
            .plan_call_expression(plan.site, None, ExpressionContext::value())
            .into_parts();
        let producer = LoweredProducer::of_call(abi, origin);
        let (wrap, _) = self.plan_abi_wrapping(call, producer, result_ty, change, target);
        statements.extend(wrap);
        Some(statements)
    }

    pub(in crate::lowering) fn try_plan_go_call_discarded(
        &mut self,
        setup: &mut Vec<Statement>,
        call_expression: &Expression,
    ) -> Option<GoExpression> {
        let plan = self.queries().plan_call(CallSite::of(call_expression)?);
        let site = plan.site;
        if !plan.resolved.abi.result.is_lowered()
            && (!matches!(plan.resolved.origin, CallableOrigin::GoInterop)
                || self
                    .queries()
                    .call_result_keeps_layout(&plan, &call_expression.get_type()))
        {
            return None;
        }

        let (call_setup, call) = self
            .plan_call_expression(site, None, ExpressionContext::value())
            .into_parts();
        setup.extend(call_setup);

        Some(call)
    }

    pub(in crate::lowering) fn create_temp_vars(
        &mut self,
        hint: &'static str,
        count: usize,
    ) -> Vec<GoIdentifier> {
        (0..count).map(|_| self.fresh_declared(hint)).collect()
    }

    pub(in crate::lowering) fn plan_tuple_from_vars(
        &mut self,
        statements: &mut Vec<Statement>,
        go_type: GoType,
        values: Vec<GoExpression>,
    ) -> GoExpression {
        let constructor = GoExpression::tuple_literal(go_type, values);
        GoExpression::identifier(self.hoist_temp(statements, "tup", constructor))
    }
}

#[derive(Debug, Clone)]
pub(in crate::lowering) struct LoweredCall<'a> {
    pub(in crate::lowering) site: CallSite<'a>,
    pub(super) wraps: WrapChain<'a>,
    pub(in crate::lowering) shape: LoweredReturnAbi,
    pub(in crate::lowering) ok_ty: Type,
    pub(in crate::lowering) nil_guard: Option<NilGuard>,
    pub(in crate::lowering) change: Option<GoResultLayoutChange>,
}

#[derive(Debug, Clone)]
pub(in crate::lowering) struct RawPair {
    pub(in crate::lowering) value: Option<RawValueSlot>,
    pub(in crate::lowering) payload_layout_change: Option<LayoutChange>,
}

#[derive(Debug, Clone, Copy)]
pub(in crate::lowering) struct RawValueSlot {
    pub(in crate::lowering) nil_guard: Option<NilGuard>,
}

impl<'a> LoweredCall<'a> {
    pub(in crate::lowering) fn wraps_error(&self) -> bool {
        !self.wraps.is_empty()
    }

    pub(in crate::lowering) fn pair_payload(&self) -> PairPayload {
        if self.shape.has_flattened_payload() {
            PairPayload::Flat(self.ok_ty.clone())
        } else {
            PairPayload::from(self.nil_guard)
        }
    }

    pub(in crate::lowering) fn into_fused_call(self) -> FusedCall<'a> {
        FusedCall {
            payload: self.pair_payload(),
            site: self.site,
            wraps: self.wraps,
        }
    }

    pub(in crate::lowering) fn raw_pair(&self) -> Option<RawPair> {
        let has_value_slot = !matches!(self.shape, LoweredReturnAbi::BareError);
        if has_value_slot && self.ok_ty.is_unit() {
            return None;
        }
        let payload_layout_change = match &self.change {
            Some(GoResultLayoutChange::Payload(changes))
                if changes.error.is_identity()
                    && (changes.flattened().is_none() || changes.payload.is_identity()) =>
            {
                changes
                    .packed()
                    .filter(|change| change.changes_layout())
                    .cloned()
            }
            Some(GoResultLayoutChange::Payload(_)) => return None,
            _ => None,
        };

        Some(RawPair {
            value: has_value_slot.then_some(RawValueSlot {
                nil_guard: self.nil_guard,
            }),
            payload_layout_change,
        })
    }

    pub(in crate::lowering) fn is_result(&self) -> bool {
        matches!(
            self.shape,
            LoweredReturnAbi::Result { .. } | LoweredReturnAbi::BareError
        )
    }

    pub(in crate::lowering) fn changes_layout(&self) -> bool {
        self.change
            .as_ref()
            .is_some_and(|change| change.changes_layout())
    }
}

impl PlannerQueries<'_, '_> {
    fn wrap_go_result_in_place(
        &self,
        call: GoExpression,
        abi: &CallableAbi,
        origin: CallableOrigin<'_>,
        result_ty: &Type,
    ) -> Result<GoExpression, GoExpression> {
        let Some(
            shape @ (LoweredReturnAbi::Result { .. }
            | LoweredReturnAbi::Option(OptionReturnAbi::CommaOk { .. })),
        ) = abi.result.lowered()
        else {
            return Err(call);
        };
        let layout = self.facts.value_layout(result_ty, SlotOrigin::Lisette);
        match GoResultForm::of(&abi.result, origin.producer(), &layout) {
            GoResultForm::Result { parts, abi } => {
                let nil_guard = self.lowered_payload_nil_guard(shape, origin.producer(), result_ty);
                self.result_from_pair(call, &parts, abi.encoding, None, nil_guard)
            }
            GoResultForm::CommaOk { parts, encoding } => {
                self.option_from_comma_ok(call, &parts, encoding, None)
            }
            GoResultForm::Unwrapped
            | GoResultForm::Tuple { .. }
            | GoResultForm::BareError(_)
            | GoResultForm::Partial { .. }
            | GoResultForm::Nullable(_)
            | GoResultForm::Sentinel { .. } => Err(call),
        }
    }

    pub(in crate::lowering) fn go_result_layout_change(
        &self,
        abi: &CallableAbi,
        result_ty: &Type,
    ) -> Option<GoResultLayoutChange> {
        let CallableReturnAbi::Lowered(lowered) = &abi.result else {
            return self
                .whole_result_layout_change(abi, result_ty)
                .map(GoResultLayoutChange::Whole);
        };
        match lowered {
            LoweredReturnAbi::Option(OptionReturnAbi::Sentinel(_)) => None,
            LoweredReturnAbi::Tuple { .. } => Some(GoResultLayoutChange::Tuple(
                self.tuple_result_layout_changes(abi, result_ty),
            )),
            LoweredReturnAbi::Option(OptionReturnAbi::Nullable) => self
                .whole_result_layout_change(abi, result_ty)
                .map(GoResultLayoutChange::Whole),
            LoweredReturnAbi::BareError
            | LoweredReturnAbi::Result { .. }
            | LoweredReturnAbi::Partial { .. }
            | LoweredReturnAbi::Option(OptionReturnAbi::CommaOk { .. }) => {
                let layout = lowered
                    .has_flattened_payload()
                    .then(|| abi.function_layout(self.facts));
                self.payload_result_layout_change(
                    &abi.return_layout,
                    &self.facts.value_layout(result_ty, SlotOrigin::Lisette),
                    layout
                        .as_ref()
                        .and_then(|layout| layout.returns.flattened_payload_slots()),
                )
            }
        }
    }

    fn whole_result_layout_change(
        &self,
        abi: &CallableAbi,
        result_ty: &Type,
    ) -> Option<CoercionPlan> {
        let target = self.facts.value_layout(result_ty, SlotOrigin::Lisette);
        match abi.result {
            CallableReturnAbi::Value => {}
            CallableReturnAbi::Lowered(LoweredReturnAbi::Option(OptionReturnAbi::Nullable)) => {
                let (Some(source_payload), Some(target_payload)) =
                    (abi.return_layout.payload(), target.payload())
                else {
                    panic!(
                        "internal error: a nullable Option result {:?} into {target:?} has no payload",
                        abi.return_layout
                    );
                };
                if self
                    .resolve_layout_change(source_payload, target_payload)
                    .is_identity()
                {
                    return None;
                }
                let source = ValueLayout::Option {
                    option_type: result_ty.clone(),
                    representation: GoOptionRepresentation::Nullable,
                    payload: Box::new(source_payload.clone()),
                };
                let change = CoercionPlan::change(self, &source, &target);
                return change.changes_layout().then_some(change);
            }
            CallableReturnAbi::Void | CallableReturnAbi::Lowered(_) => return None,
        }
        let change = CoercionPlan::change(self, &abi.return_layout, &target);
        change.changes_layout().then_some(change)
    }

    fn tuple_result_layout_changes(
        &self,
        abi: &CallableAbi,
        result_ty: &Type,
    ) -> Vec<LayoutChange> {
        let layout = abi.function_layout(self.facts);
        self.slot_layout_changes(
            layout.returns.slots(),
            &self.facts.value_layout(result_ty, SlotOrigin::Lisette),
        )
    }

    pub(in crate::lowering) fn call_result_keeps_layout(
        &self,
        plan: &CallPlan<'_, '_>,
        ty: &Type,
    ) -> bool {
        self.go_result_layout_change(&plan.resolved.abi, ty)
            .is_none_or(|change| change.is_identity())
    }

    pub(in crate::lowering) fn call_returns_declared_slots(
        &self,
        plan: &CallPlan<'_, '_>,
        return_ty: &Type,
        shape: &LoweredReturnAbi,
    ) -> bool {
        plan.resolved
            .abi
            .function_layout(self.facts)
            .same_result_representation(&self.facts.function_layout(
                Vec::new(),
                &self.facts.value_layout(return_ty, SlotOrigin::Lisette),
                CallableReturnAbi::Lowered(shape.clone()),
                Some(return_ty),
            ))
    }

    pub(in crate::lowering) fn kept_layout_tuple_arity(
        &self,
        plan: &CallPlan<'_, '_>,
        ty: &Type,
    ) -> Option<usize> {
        let CallableReturnAbi::Lowered(LoweredReturnAbi::Tuple { arity }) =
            plan.resolved.abi.result
        else {
            return None;
        };
        self.call_result_keeps_layout(plan, ty).then_some(arity)
    }

    pub(in crate::lowering) fn lowered_call<'a>(
        &self,
        subject: &'a Expression,
    ) -> Option<LoweredCall<'a>> {
        let (call, wraps) = self.peel_wrap_err(subject);
        let plan = self.plan_call(CallSite::of(call)?);
        self.lowered_call_of(wraps, &plan)
    }

    pub(in crate::lowering) fn lowered_call_of<'a>(
        &self,
        wraps: WrapChain<'a>,
        plan: &CallPlan<'_, 'a>,
    ) -> Option<LoweredCall<'a>> {
        let shape = plan.resolved.abi.result.lowered()?.clone();
        if !matches!(
            shape,
            LoweredReturnAbi::Result { .. }
                | LoweredReturnAbi::BareError
                | LoweredReturnAbi::Option(_)
        ) {
            return None;
        }
        let ty = plan.site.expression.get_type();
        let ok_ty = ty.ok_type();
        let nil_guard =
            self.lowered_payload_nil_guard(&shape, plan.resolved.origin.producer(), &ty);

        let change = self.go_result_layout_change(&plan.resolved.abi, &ty);
        Some(LoweredCall {
            site: plan.site,
            wraps,
            shape,
            ok_ty,
            nil_guard,
            change,
        })
    }
}

fn place_wrapped_value(
    mut statements: Vec<Statement>,
    value: GoExpression,
    target: WrapperTarget<'_>,
) -> (Vec<Statement>, Option<GoExpression>) {
    let outcome = match target {
        WrapperTarget::FreshSlot => Some(value),
        WrapperTarget::Slot(name) => {
            let slot = GoExpression::identifier(name.clone());
            statements.push(assign(slot.clone(), value));
            Some(slot)
        }
        WrapperTarget::Return => {
            statements.push(plain_return(value));
            None
        }
    };
    (statements, outcome)
}
