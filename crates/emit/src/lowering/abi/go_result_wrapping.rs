use crate::Planner;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::value_layout::{FallibleLayout, ResultProducer, ValueLayout};
use crate::lowering::abi::coercion_plan::LayoutChange;
use crate::lowering::abi::layout_change::PayloadLayoutChanges;
use syntax::program::GoOptionRepresentation;

use crate::lowering::control_flow::propagation::plain_return;
use crate::lowering::planner::queries::PlannerQueries;
use crate::target::ir::bodies::{
    ElseArm, IfPlan, LoweredBlock, LoweredStatement, Statement, assign, declare, define,
    define_many,
};
use crate::target::ir::go_expression::{GoBinaryOperator, GoUnaryOperator};
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::prelude::{Fallible, partial_variant, prelude_call};
use crate::target::ir::values::GoExpression;
use crate::target::names::go_name::GeneratedPackage;
use crate::target::types::go_type::GoType;
use crate::target::types::return_abi::{
    CallableReturnAbi, LoweredReturnAbi, OptionReturnAbi, PayloadLayout,
};
use syntax::program::SlotOrigin;
use syntax::type_queries::GoNilForm;
use syntax::types::Type;

pub(in crate::lowering) fn nil_condition(value: GoExpression) -> GoExpression {
    GoExpression::binary(value, GoBinaryOperator::Equal, GoExpression::nil())
}

pub(in crate::lowering) fn non_nil_condition(value: GoExpression) -> GoExpression {
    GoExpression::binary(value, GoBinaryOperator::NotEqual, GoExpression::nil())
}

fn nil_interface_condition(value: GoExpression) -> GoExpression {
    GoExpression::call(
        GoExpression::generated(GeneratedPackage::Prelude, "IsNilInterface"),
        vec![value],
    )
}

#[derive(Debug, Clone, Copy)]
pub(in crate::lowering) enum NilGuard {
    Pointer,
    Interface,
    Sentinel(i64),
}

impl NilGuard {
    pub(in crate::lowering) fn nil_condition(self, value: GoExpression) -> GoExpression {
        match self {
            NilGuard::Pointer => nil_condition(value),
            NilGuard::Interface => nil_interface_condition(value),
            NilGuard::Sentinel(sentinel) => GoExpression::binary(
                value,
                GoBinaryOperator::Equal,
                GoExpression::integer(i128::from(sentinel)),
            ),
        }
    }

    pub(in crate::lowering) fn non_nil_condition(self, value: GoExpression) -> GoExpression {
        match self {
            NilGuard::Pointer => non_nil_condition(value),
            NilGuard::Interface => {
                GoExpression::unary(GoUnaryOperator::Not, nil_interface_condition(value))
            }
            NilGuard::Sentinel(sentinel) => GoExpression::binary(
                value,
                GoBinaryOperator::NotEqual,
                GoExpression::integer(i128::from(sentinel)),
            ),
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::lowering) enum WrapperTarget<'a> {
    FreshSlot,
    Slot(&'a GoIdentifier),
    Return,
}

pub(in crate::lowering) type WrapperOutcome = Option<GoIdentifier>;

pub(super) enum ResolvedSink {
    Slot(GoIdentifier),
    Return,
}

pub(in crate::lowering) struct ResultParts<'l> {
    layout: &'l ValueLayout,
    fallible: Fallible,
    payload: &'l ValueLayout,
    error: &'l ValueLayout,
}

pub(in crate::lowering) struct PartialParts<'l> {
    payload: &'l ValueLayout,
    error: &'l ValueLayout,
}

pub(in crate::lowering) struct OptionParts<'l> {
    layout: &'l ValueLayout,
    fallible: Fallible,
    payload: &'l ValueLayout,
}

#[derive(Clone, Copy)]
pub(in crate::lowering) struct GoResultAbi {
    pub(in crate::lowering) encoding: PayloadLayout,
    pub(in crate::lowering) producer: ResultProducer,
}

pub(in crate::lowering) enum GoResultForm<'l> {
    Unwrapped,
    Tuple {
        arity: usize,
    },
    BareError(ResultParts<'l>),
    Result {
        parts: ResultParts<'l>,
        abi: GoResultAbi,
    },
    Partial {
        parts: PartialParts<'l>,
        encoding: PayloadLayout,
    },
    CommaOk {
        parts: OptionParts<'l>,
        encoding: PayloadLayout,
    },
    Nullable(OptionParts<'l>),
    Sentinel {
        parts: OptionParts<'l>,
        value: i64,
    },
}

impl<'l> GoResultForm<'l> {
    pub(in crate::lowering) fn of(
        abi: &CallableReturnAbi,
        producer: ResultProducer,
        layout: &'l ValueLayout,
    ) -> Self {
        let Some(lowered) = abi.lowered() else {
            return Self::Unwrapped;
        };
        let result_parts = |fallible, payload, error| ResultParts {
            layout,
            fallible,
            payload,
            error,
        };
        let option_parts = |fallible, payload| OptionParts {
            layout,
            fallible,
            payload,
        };
        match (lowered, layout.fallible_layout()) {
            (LoweredReturnAbi::Tuple { arity }, _) => Self::Tuple { arity: *arity },
            (
                LoweredReturnAbi::BareError,
                Some(FallibleLayout::Result {
                    fallible,
                    payload,
                    error,
                }),
            ) => Self::BareError(result_parts(fallible, payload, error)),
            (
                LoweredReturnAbi::Result { payload: encoding },
                Some(FallibleLayout::Result {
                    fallible,
                    payload,
                    error,
                }),
            ) => Self::Result {
                parts: result_parts(fallible, payload, error),
                abi: GoResultAbi {
                    encoding: *encoding,
                    producer,
                },
            },
            (
                LoweredReturnAbi::Partial { payload: encoding },
                Some(FallibleLayout::Partial { payload, error }),
            ) => Self::Partial {
                parts: PartialParts { payload, error },
                encoding: *encoding,
            },
            (
                LoweredReturnAbi::Option(OptionReturnAbi::CommaOk { payload: encoding }),
                Some(FallibleLayout::Option { fallible, payload }),
            ) => Self::CommaOk {
                parts: option_parts(fallible, payload),
                encoding: *encoding,
            },
            (
                LoweredReturnAbi::Option(OptionReturnAbi::Nullable),
                Some(FallibleLayout::Option { fallible, payload }),
            ) => Self::Nullable(option_parts(fallible, payload)),
            (
                LoweredReturnAbi::Option(OptionReturnAbi::Sentinel(value)),
                Some(FallibleLayout::Option { fallible, payload }),
            ) => Self::Sentinel {
                parts: option_parts(fallible, payload),
                value: *value,
            },
            (lowered, _) => {
                unreachable!("the Go return ABI {lowered:?} does not fit the layout {layout:?}")
            }
        }
    }
}

struct PairBranches<'a> {
    sink: ResolvedSink,
    type_params: Option<GoType>,
    error: GoExpression,
    payload: GoExpression,
    changes: Option<&'a PayloadLayoutChanges>,
}

#[derive(Clone, Copy)]
struct ReturnedPayload<'c> {
    layout: PayloadLayout,
    slot_changes: Option<&'c [LayoutChange]>,
}

fn returned_payload(
    layout: PayloadLayout,
    changes: Option<&PayloadLayoutChanges>,
) -> ReturnedPayload<'_> {
    ReturnedPayload {
        layout,
        slot_changes: changes.and_then(PayloadLayoutChanges::flattened),
    }
}

struct CommaOkReturns {
    condition: GoExpression,
    value: GoExpression,
}

fn error_branch(error: GoExpression, then_body: LoweredBlock, else_arm: ElseArm) -> Statement {
    LoweredStatement::If(IfPlan::plain(non_nil_condition(error), then_body, else_arm)).into()
}

fn leaf_statement(sink: &ResolvedSink, value: GoExpression) -> Statement {
    match sink {
        ResolvedSink::Slot(name) => assign(GoExpression::identifier(name.clone()), value),
        ResolvedSink::Return => plain_return(value),
    }
}

pub(super) fn leaf_block(sink: &ResolvedSink, value: GoExpression) -> LoweredBlock {
    LoweredBlock {
        statements: vec![leaf_statement(sink, value)],
    }
}

impl Planner<'_> {
    pub(super) fn push_wrapper_slot(
        &mut self,
        statements: &mut Vec<Statement>,
        target: WrapperTarget<'_>,
        type_str: &GoType,
        name_hint: &'static str,
    ) -> (ResolvedSink, WrapperOutcome) {
        match target {
            WrapperTarget::FreshSlot => {
                let variable = self.fresh_declared(name_hint);
                statements.push(declare(variable.clone(), type_str.clone()));
                (ResolvedSink::Slot(variable.clone()), Some(variable))
            }
            WrapperTarget::Slot(name) => {
                statements.push(declare(name.clone(), type_str.clone()));
                self.scope.declare_go_name(name.spelling());
                let owned = name.clone();
                (ResolvedSink::Slot(owned.clone()), Some(owned))
            }
            WrapperTarget::Return => (ResolvedSink::Return, None),
        }
    }

    fn push_go_returns(
        &mut self,
        statements: &mut Vec<Statement>,
        call: GoExpression,
        payload: &ValueLayout,
        returned: ReturnedPayload<'_>,
    ) -> (GoIdentifier, GoExpression) {
        if returned.layout.is_flattened()
            && let Some(elements) = payload.tuple_elements()
        {
            let payload_vars = self.create_temp_vars("ret", elements.len());
            let error_variable = self.fresh_declared("ret");
            let mut all_vars = payload_vars.clone();
            all_vars.push(error_variable.clone());
            statements.push(define_many(all_vars, call));
            let tuple = self.tuple_from_returns(
                statements,
                payload_vars,
                payload.logical_type(),
                returned.slot_changes,
            );

            (error_variable, tuple)
        } else {
            let value_var = self.fresh_declared("ret");
            let error_variable = self.fresh_declared("ret");
            statements.push(define_many(
                vec![value_var.clone(), error_variable.clone()],
                call,
            ));
            (error_variable, GoExpression::identifier(value_var))
        }
    }

    pub(super) fn push_simple_wrapper_value(
        &mut self,
        statements: &mut Vec<Statement>,
        target: WrapperTarget<'_>,
        name_hint: &'static str,
        value: GoExpression,
    ) -> WrapperOutcome {
        match target {
            WrapperTarget::FreshSlot => Some(self.hoist_temp(statements, name_hint, value)),
            WrapperTarget::Slot(name) => {
                self.scope.declare_go_name(name.spelling());
                statements.push(define(name.clone(), value));
                Some(name.clone())
            }
            WrapperTarget::Return => {
                statements.push(plain_return(value));
                None
            }
        }
    }

    pub(in crate::lowering) fn lower_partial_wrapping(
        &mut self,
        call: GoExpression,
        PartialParts { payload, error }: PartialParts<'_>,
        layout: PayloadLayout,
        changes: Option<&PayloadLayoutChanges>,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, WrapperOutcome) {
        let ok_ty = payload.logical_type();
        let ok_ty_str = payload.go_type(&self.queries());
        let err_ty_str = error.go_type(&self.queries());

        let returned = returned_payload(layout, changes);
        let mut statements = Vec::new();
        let (error_variable, payload_variable) =
            self.push_go_returns(&mut statements, call, payload, returned);
        let nil_check = self
            .queries()
            .partial_ok_nil_check(ok_ty, payload_variable.clone());

        let type_params = [ok_ty_str, err_ty_str];
        let result_ty_str = GoType::prelude("Partial", &type_params);
        let type_params = GoType::type_arguments(&type_params);
        let (sink, outcome) =
            self.push_wrapper_slot(&mut statements, target, &result_ty_str, "result");
        let pair = PairBranches {
            sink,
            type_params,
            error: GoExpression::identifier(error_variable),
            payload: payload_variable,
            changes,
        };
        statements.push(self.partial_pair_branch(pair, nil_check));
        (statements, outcome)
    }

    fn partial_pair_branch(
        &mut self,
        pair: PairBranches<'_>,
        nil_check: Option<GoExpression>,
    ) -> Statement {
        let payload_layout_change = pair.changes.and_then(PayloadLayoutChanges::packed);
        let error_layout_change = pair.changes.map(|changes| &changes.error);
        let both_body = self.changed_leaf_block(
            &pair.sink,
            partial_variant("Both").constructor,
            pair.type_params.clone(),
            vec![
                (pair.payload.clone(), payload_layout_change),
                (pair.error.clone(), error_layout_change),
            ],
        );

        let ok_body = self.changed_leaf_block(
            &pair.sink,
            partial_variant("Ok").constructor,
            pair.type_params.clone(),
            vec![(pair.payload, payload_layout_change)],
        );

        let then_body = if let Some(check) = nil_check {
            let error_body = self.changed_leaf_block(
                &pair.sink,
                partial_variant("Err").constructor,
                pair.type_params,
                vec![(pair.error.clone(), error_layout_change)],
            );

            let inner = IfPlan::plain(check, error_body, ElseArm::block(both_body));
            LoweredBlock {
                statements: vec![LoweredStatement::If(inner).into()],
            }
        } else {
            both_body
        };

        error_branch(pair.error, then_body, ElseArm::block(ok_body))
    }

    pub(in crate::lowering) fn lower_result_wrapping(
        &mut self,
        call: GoExpression,
        parts: ResultParts<'_>,
        GoResultAbi { encoding, producer }: GoResultAbi,
        changes: Option<&PayloadLayoutChanges>,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, WrapperOutcome) {
        let nil_guard = self
            .queries()
            .go_result_nil_guard(producer, parts.layout.logical_type());
        let call = match self
            .queries()
            .result_from_pair(call, &parts, encoding, changes, nil_guard)
        {
            Ok(value) => return self.simple_wrapper(target, "result", value),
            Err(call) => call,
        };
        let ResultParts {
            layout,
            fallible,
            payload,
            error,
        } = parts;

        let returned = returned_payload(encoding, changes);
        let mut statements = Vec::new();
        let (error_variable, ok_value) =
            self.push_go_returns(&mut statements, call, payload, returned);

        let result_ty_str = layout.underlying().go_type(&self.queries());
        let type_params = GoType::type_arguments(&[
            payload.go_type(&self.queries()),
            error.go_type(&self.queries()),
        ]);

        let (sink, outcome) =
            self.push_wrapper_slot(&mut statements, target, &result_ty_str, "result");
        let pair = PairBranches {
            sink,
            type_params,
            error: GoExpression::identifier(error_variable),
            payload: ok_value,
            changes,
        };
        statements.push(self.result_pair_branch(&fallible, pair, nil_guard));
        (statements, outcome)
    }

    fn result_pair_branch(
        &mut self,
        fallible: &Fallible,
        pair: PairBranches<'_>,
        nil_guard: Option<NilGuard>,
    ) -> Statement {
        let ok_body = self.changed_leaf_block(
            &pair.sink,
            fallible.ok_constructor(),
            pair.type_params.clone(),
            vec![(
                pair.payload.clone(),
                pair.changes.and_then(PayloadLayoutChanges::packed),
            )],
        );

        let then_body = self.changed_leaf_block(
            &pair.sink,
            fallible.err_constructor(),
            pair.type_params.clone(),
            vec![(
                pair.error.clone(),
                pair.changes.map(|changes| &changes.error),
            )],
        );

        let else_arm = match nil_guard {
            Some(nil_guard) => {
                let nil_condition = nil_guard.nil_condition(pair.payload);
                let nil_err = prelude_call(
                    fallible.err_constructor(),
                    pair.type_params,
                    vec![unexpected_nil_error()],
                );
                ElseArm::ElseIf(Box::new(IfPlan::plain(
                    nil_condition,
                    leaf_block(&pair.sink, nil_err),
                    ElseArm::block(ok_body),
                )))
            }
            None => ElseArm::block(ok_body),
        };

        error_branch(pair.error, then_body, else_arm)
    }

    fn simple_wrapper(
        &mut self,
        target: WrapperTarget<'_>,
        name_hint: &'static str,
        value: GoExpression,
    ) -> (Vec<Statement>, WrapperOutcome) {
        let mut statements = Vec::new();
        let outcome = self.push_simple_wrapper_value(&mut statements, target, name_hint, value);
        (statements, outcome)
    }

    fn plan_optional_payload_layout_change(
        &mut self,
        value: GoExpression,
        change: Option<&LayoutChange>,
    ) -> (Vec<Statement>, GoExpression) {
        let mut statements = Vec::new();
        let value = match change {
            Some(change) => self.plan_layout_change(&mut statements, value, change),
            None => value,
        };
        (statements, value)
    }

    fn changed_leaf_block(
        &mut self,
        sink: &ResolvedSink,
        constructor: &str,
        type_params: Option<GoType>,
        values: Vec<(GoExpression, Option<&LayoutChange>)>,
    ) -> LoweredBlock {
        let mut statements = Vec::new();
        let mut arguments = Vec::with_capacity(values.len());
        for (value, change) in values {
            let (setup, value) = self.plan_optional_payload_layout_change(value, change);
            statements.extend(setup);
            arguments.push(value);
        }
        statements.push(leaf_statement(
            sink,
            prelude_call(constructor, type_params, arguments),
        ));
        LoweredBlock { statements }
    }

    pub(in crate::lowering) fn lower_unit_result_wrapping(
        &mut self,
        call: GoExpression,
        ResultParts {
            layout,
            fallible,
            payload,
            error,
        }: ResultParts<'_>,
        error_layout_change: Option<&LayoutChange>,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, WrapperOutcome) {
        debug_assert!(fallible.ok_ty().is_unit());
        let mut statements = Vec::new();
        let error_variable = self.hoist_temp(&mut statements, "ret", call);
        let error_value = || GoExpression::identifier(error_variable.clone());

        let result_ty_str = layout.underlying().go_type(&self.queries());
        let type_params = GoType::type_arguments(&[
            payload.go_type(&self.queries()),
            error.go_type(&self.queries()),
        ]);

        let (sink, outcome) =
            self.push_wrapper_slot(&mut statements, target, &result_ty_str, "result");

        let then_body = self.changed_leaf_block(
            &sink,
            fallible.err_constructor(),
            type_params.clone(),
            vec![(error_value(), error_layout_change)],
        );

        let ok_wrapper = {
            prelude_call(
                fallible.ok_constructor(),
                type_params,
                vec![self.unit_value(None, None)],
            )
        };

        statements.push(error_branch(
            error_value(),
            then_body,
            ElseArm::block(leaf_block(&sink, ok_wrapper)),
        ));
        (statements, outcome)
    }

    pub(in crate::lowering) fn lower_sentinel_wrapping(
        &mut self,
        call: GoExpression,
        OptionParts { payload, .. }: OptionParts<'_>,
        sentinel: i64,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, WrapperOutcome) {
        let mut statements = Vec::new();
        let raw = self.hoist_temp(&mut statements, "ret", call);
        let raw = || GoExpression::identifier(raw.clone());
        let inner_ty_str = payload.go_type(&self.queries());
        let value = prelude_call(
            "OptionFromCommaOk",
            Some(GoType::type_argument(&inner_ty_str)),
            vec![
                raw(),
                GoExpression::binary(
                    raw(),
                    GoBinaryOperator::NotEqual,
                    GoExpression::integer(i128::from(sentinel)),
                ),
            ],
        );

        let outcome = self.push_simple_wrapper_value(&mut statements, target, "option", value);
        (statements, outcome)
    }

    pub(in crate::lowering) fn lower_comma_ok_wrapping(
        &mut self,
        call: GoExpression,
        parts: OptionParts<'_>,
        layout: PayloadLayout,
        payload_changes: Option<&PayloadLayoutChanges>,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, WrapperOutcome) {
        let call = match self
            .queries()
            .option_from_comma_ok(call, &parts, layout, payload_changes)
        {
            Ok(value) => return self.simple_wrapper(target, "option", value),
            Err(call) => call,
        };
        let OptionParts {
            layout: option_layout,
            fallible,
            payload,
        } = parts;

        let option_ty = option_layout.underlying().logical_type();
        let inner_ty_str = payload.go_type(&self.queries());

        let returned = returned_payload(layout, payload_changes);
        let mut statements = Vec::new();
        let returns =
            self.push_comma_ok_returns(&mut statements, call, option_ty, payload, returned);
        let (mut payload_setup, value_expression) = self.plan_optional_payload_layout_change(
            returns.value,
            payload_changes.and_then(PayloadLayoutChanges::packed),
        );

        let option_ty_str = option_layout.underlying().go_type(&self.queries());
        let (sink, outcome) =
            self.push_wrapper_slot(&mut statements, target, &option_ty_str, "option");

        let type_params = Some(GoType::type_argument(&inner_ty_str));
        let some_wrapper = prelude_call(
            fallible.ok_constructor(),
            type_params.clone(),
            vec![value_expression],
        );
        let none_wrapper = prelude_call(fallible.err_constructor(), type_params, Vec::new());

        payload_setup.push(leaf_statement(&sink, some_wrapper));
        let condition = returns.condition;
        statements.push(
            LoweredStatement::If(IfPlan::plain(
                condition,
                LoweredBlock {
                    statements: payload_setup,
                },
                ElseArm::block(leaf_block(&sink, none_wrapper)),
            ))
            .into(),
        );
        (statements, outcome)
    }

    fn push_comma_ok_returns(
        &mut self,
        statements: &mut Vec<Statement>,
        call: GoExpression,
        option_ty: &Type,
        payload: &ValueLayout,
        returned: ReturnedPayload<'_>,
    ) -> CommaOkReturns {
        let flattened_arity = payload
            .logical_type()
            .tuple_arity()
            .filter(|_| returned.layout.is_flattened());
        let value_vars = self.create_temp_vars("ret", flattened_arity.unwrap_or(1));
        let status = self.fresh_declared("ret");

        let mut all_vars = value_vars.clone();
        all_vars.push(status.clone());
        statements.push(define_many(all_vars, call));

        let first = GoExpression::identifier(value_vars[0].clone());
        let value = if flattened_arity.is_some() {
            self.tuple_from_returns(
                statements,
                value_vars,
                payload.logical_type(),
                returned.slot_changes,
            )
        } else {
            first.clone()
        };
        let ok = GoExpression::identifier(status);
        let condition = match comma_ok_nil_guard(&self.facts, option_ty) {
            Some(guard) => {
                GoExpression::binary(ok, GoBinaryOperator::And, guard.non_nil_condition(first))
            }
            None => ok,
        };
        CommaOkReturns { condition, value }
    }

    pub(in crate::lowering) fn lower_nullable_wrapping(
        &mut self,
        call: GoExpression,
        OptionParts {
            layout, payload, ..
        }: OptionParts<'_>,
        target: WrapperTarget<'_>,
    ) -> (Vec<Statement>, WrapperOutcome) {
        let mut statements = Vec::new();
        let raw_var = self.hoist_temp(&mut statements, "raw", call);
        let value = self.queries().option_from_nilable(
            GoExpression::identifier(raw_var),
            layout.logical_type(),
            payload,
        );
        let (wrap, outcome) = self.simple_wrapper(target, "option", value);
        statements.extend(wrap);
        (statements, outcome)
    }
}

pub(in crate::lowering) fn unexpected_nil_error() -> GoExpression {
    GoExpression::call(
        GoExpression::generated(GeneratedPackage::Errors, "New"),
        vec![GoExpression::token("\"unexpected nil\"".to_string())],
    )
}

pub(in crate::lowering) fn nil_guard(facts: &EmitFacts<'_>, ty: &Type) -> Option<NilGuard> {
    match facts.go_nil_form(ty) {
        GoNilForm::Never => None,
        GoNilForm::Pointer => Some(NilGuard::Pointer),
        GoNilForm::Interface => Some(NilGuard::Interface),
    }
}

pub(in crate::lowering) fn partial_ok_nil_guard(
    facts: &EmitFacts<'_>,
    ok_ty: &Type,
) -> Option<NilGuard> {
    nil_guard(facts, ok_ty).or_else(|| {
        facts
            .partial_ok_is_nilable(ok_ty)
            .then_some(NilGuard::Pointer)
    })
}

fn nullable_option_nil_guard(facts: &EmitFacts<'_>, option_ty: &Type) -> Option<NilGuard> {
    if !option_ty.is_option() {
        return None;
    }
    nil_guard(facts, &option_ty.ok_type())
}

fn comma_ok_nil_guard(facts: &EmitFacts<'_>, option_ty: &Type) -> Option<NilGuard> {
    if !facts.nil_can_mean_absent(&option_ty.ok_type()) {
        return None;
    }
    nullable_option_nil_guard(facts, option_ty)
}

pub(in crate::lowering) fn option_nil_guard(facts: &EmitFacts<'_>, option_ty: &Type) -> NilGuard {
    nullable_option_nil_guard(facts, option_ty).expect("a nullable Option has a nil guard")
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn partial_ok_nil_check(
        &self,
        ok_ty: &Type,
        value: GoExpression,
    ) -> Option<GoExpression> {
        let guard = partial_ok_nil_guard(self.facts, ok_ty)?;
        Some(guard.nil_condition(value))
    }

    pub(in crate::lowering) fn layout_nil_guard(&self, layout: &ValueLayout) -> Option<NilGuard> {
        match layout.underlying() {
            ValueLayout::Option {
                representation: GoOptionRepresentation::Pointer,
                ..
            } => Some(NilGuard::Pointer),
            ValueLayout::Option {
                representation: GoOptionRepresentation::Nullable,
                option_type,
                ..
            } => Some(option_nil_guard(self.facts, option_type)),
            ValueLayout::Plain(_)
            | ValueLayout::Fallible { .. }
            | ValueLayout::Option {
                representation: GoOptionRepresentation::Tagged,
                ..
            }
            | ValueLayout::Reference { .. }
            | ValueLayout::Slice { .. }
            | ValueLayout::Map { .. }
            | ValueLayout::Array { .. }
            | ValueLayout::Function { .. }
            | ValueLayout::Tuple { .. }
            | ValueLayout::Named { .. } => None,
        }
    }

    pub(in crate::lowering) fn lowered_payload_nil_guard(
        &self,
        shape: &LoweredReturnAbi,
        producer: ResultProducer,
        result_ty: &Type,
    ) -> Option<NilGuard> {
        match shape {
            LoweredReturnAbi::Result { .. } => self.go_result_nil_guard(producer, result_ty),
            LoweredReturnAbi::Option(OptionReturnAbi::Sentinel(value)) => {
                Some(NilGuard::Sentinel(*value))
            }
            LoweredReturnAbi::Option(OptionReturnAbi::CommaOk { .. }) => {
                comma_ok_nil_guard(self.facts, result_ty)
            }
            LoweredReturnAbi::Option(OptionReturnAbi::Nullable) => {
                nullable_option_nil_guard(self.facts, result_ty)
            }
            LoweredReturnAbi::BareError
            | LoweredReturnAbi::Partial { .. }
            | LoweredReturnAbi::Tuple { .. } => None,
        }
    }

    fn go_result_nil_guard(&self, producer: ResultProducer, result_ty: &Type) -> Option<NilGuard> {
        match producer {
            ResultProducer::Go => self.result_nil_guard(&result_ty.ok_type()),
            ResultProducer::Lisette => None,
        }
    }

    fn result_nil_guard(&self, ok_ty: &Type) -> Option<NilGuard> {
        match nil_guard(self.facts, ok_ty)? {
            NilGuard::Pointer => self
                .facts
                .is_reference_underneath(ok_ty)
                .then_some(NilGuard::Pointer),
            NilGuard::Interface => (!ok_ty.is_prelude_error()).then_some(NilGuard::Interface),
            NilGuard::Sentinel(_) => None,
        }
    }

    pub(in crate::lowering) fn result_from_pair(
        &self,
        call: GoExpression,
        ResultParts {
            fallible, payload, ..
        }: &ResultParts<'_>,
        layout: PayloadLayout,
        payload_changes: Option<&PayloadLayoutChanges>,
        nil_guard: Option<NilGuard>,
    ) -> Result<GoExpression, GoExpression> {
        let ok_ty = fallible.ok_ty();
        let err_is_error = fallible
            .err_ty()
            .is_some_and(|err_ty| err_ty.is_prelude_error());
        if !err_is_error
            || payload_changes.is_some()
            || (layout.is_flattened() && ok_ty.is_tuple())
            || nil_guard.is_some()
        {
            return Err(call);
        }
        Ok(prelude_call(
            "ResultFromPair",
            GoType::type_arguments(&[payload.go_type(self)]),
            vec![call],
        ))
    }

    pub(in crate::lowering) fn option_from_comma_ok(
        &self,
        call: GoExpression,
        OptionParts {
            layout: option_layout,
            payload,
            ..
        }: &OptionParts<'_>,
        layout: PayloadLayout,
        payload_changes: Option<&PayloadLayoutChanges>,
    ) -> Result<GoExpression, GoExpression> {
        let option_ty = option_layout.underlying().logical_type();
        if payload_changes.is_some()
            || matches!(
                self.facts.value_layout(option_ty, SlotOrigin::GoReturn),
                ValueLayout::Option {
                    representation: GoOptionRepresentation::Nullable,
                    ..
                }
            )
            || (layout.is_flattened() && payload.logical_type().tuple_arity().is_some())
        {
            return Err(call);
        }
        Ok(GoExpression::pure_call(
            GoExpression::instantiation(
                GoExpression::generated(GeneratedPackage::Prelude, "OptionFromCommaOk"),
                Some(GoType::type_argument(&payload.go_type(self))),
            ),
            vec![call],
        ))
    }

    pub(in crate::lowering) fn option_from_nilable(
        &self,
        value: GoExpression,
        option_ty: &Type,
        payload: &ValueLayout,
    ) -> GoExpression {
        let nil = option_nil_guard(self.facts, option_ty).nil_condition(value.clone());
        prelude_call(
            "OptionFromNilable",
            Some(GoType::type_argument(&payload.go_type(self))),
            vec![value, nil],
        )
    }
}
