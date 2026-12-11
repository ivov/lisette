use crate::finish::function_literals::immediate_call;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lowering::abi::ReturnSlot;
use crate::lowering::abi::return_abi;
use crate::lowering::calls::call_site::CallSite;
use crate::lowering::calls::split_native_receiver;
use crate::lowering::control_flow::branches::Branching;
use crate::lowering::expressions::access::dot_access_site::DotAccessSite;
use crate::lowering::expressions::tuple_literal::TupleLiteral;
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::statements::asserts::test_log_call;
use crate::target::ir::bodies::AsyncKind;
use crate::target::names::go_name;
use crate::target::types::enum_layout::EnumForm;
use crate::target::types::go_type::returns_go_void;
use syntax::program::NativeOperation;

use crate::Planner;
use crate::lookup::facts::value_layout::{FunctionLayout, ValueLayout};
use crate::lookup::state::bindings::BindingValue;
use crate::lookup::state::enclosing::ReturnContext;
use crate::lowering::abi::coercion_plan::CoercionPlan;
use crate::lowering::abi::layout_change::GoResultLayoutChange;
use crate::lowering::abi::slot_conversion::{SlotConversion, SlotTarget, UnresolvedConversion};
use crate::lowering::calls::call_plan::{CallPlan, CallableOrigin, FunctionLayoutChange};
use crate::lowering::planner::{Speculation, written_span};
use crate::lowering::statements::assignments::PlaceOrdering;
use crate::lowering::value_plans::context::{ExpressionContext, FunctionTarget};
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::{
    LoweredBlock, LoweredStatement, Statement, async_statement, discard, effect_statement,
};
use crate::target::ir::go_expression::{CompositeLayout, FunctionLiteralLayout};
use crate::target::ir::values::{CaptureBoundary, GoExpression, OperandForm};
use crate::target::names::go_name::GeneratedPackage;
use crate::target::types::return_abi::CallableReturnAbi;
use syntax::ast::{Expression, IdentifierResolution, Span, UnaryOperator};
use syntax::program::CallOperation;
use syntax::program::SlotOrigin;
use syntax::resolution::DotAccessResolution;
use syntax::types::{Type, TypeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::lowering) enum TuplePosition {
    Value,
    Tail,
}

impl Planner<'_> {
    pub(in crate::lowering) fn plan_value(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
    ) -> ValuePlan {
        let conversion = self.slot_conversion(expression, SlotTarget::Recorded);
        let plan = self.plan_unconverted_value(expression, context);
        conversion
            .resolve(self, expression, &plan)
            .apply_to(self, plan)
    }

    pub(in crate::lowering) fn plan_composite_value(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
    ) -> ValuePlan {
        match self.try_plan_unit_value(expression, context) {
            Some(unit) => unit,
            None => self.plan_value(expression, context),
        }
    }

    pub(in crate::lowering) fn plan_into_slot(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
        target: SlotTarget<'_>,
    ) -> ValuePlan {
        let conversion = self.slot_conversion(expression, target);
        self.plan_converted(expression, context, conversion)
    }

    pub(in crate::lowering) fn plan_into_slot_deferred(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
        target: SlotTarget<'_>,
    ) -> (ValuePlan, SlotConversion) {
        let conversion = self.slot_conversion(expression, target);
        let plan = self.plan_unconverted_composite_value(expression, context);
        let conversion = conversion.resolve(self, expression, &plan);
        (plan, conversion)
    }

    pub(in crate::lowering) fn plan_converted(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
        conversion: UnresolvedConversion,
    ) -> ValuePlan {
        let plan = self.plan_unconverted_composite_value(expression, context);
        conversion
            .resolve(self, expression, &plan)
            .apply_to(self, plan)
    }

    fn plan_unconverted_composite_value(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
    ) -> ValuePlan {
        match self.try_plan_unit_value(expression, context) {
            Some(unit) => unit,
            None => self.plan_unconverted_value(expression, context),
        }
    }

    fn try_plan_unit_value(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
    ) -> Option<ValuePlan> {
        if !self.queries().is_unit_call(expression)
            && !(expression.get_type().is_unit() && matches!(expression, Expression::Block { .. }))
        {
            return None;
        }
        let unit = self
            .plan_unconverted_value(expression, context)
            .settle_observable_value(|setup, call| {
                if let Some(call) = call {
                    setup.extend(effect_statement(call));
                }
                self.unit_value(Some(expression), context.expected_slot_type())
            });
        Some(unit)
    }

    fn plan_unconverted_value(
        &mut self,
        expression: &Expression,
        context: ExpressionContext<'_>,
    ) -> ValuePlan {
        let expression = self.queries().peel_go_slot_alias_cast(expression, context);
        match self
            .queries()
            .function_value_layout_change(expression, context)
        {
            Some(change) => self
                .plan_operand(expression, context)
                .map_expression(|statements, value| {
                    self.plan_function_layout_change(
                        statements,
                        value,
                        &change.source,
                        &change.target,
                    )
                })
                .with_layout(ValueLayout::Function {
                    function_type: expression.get_type(),
                    layout: change.target,
                }),
            None => self.plan_operand(expression, context),
        }
    }

    pub(in crate::lowering) fn plan_call_value(
        &mut self,
        site: CallSite<'_>,
        result_type: &Type,
        context: ExpressionContext<'_>,
    ) -> ValuePlan {
        let plan = self.queries().plan_call(site);
        if self.facts.resolve_to_function_type(result_type).is_some() {
            return self.plan_call_with_plan(plan, Some(result_type), context);
        }
        let layout_change = self.queries().call_result_layout_change(&plan, result_type);
        let wraps_result = plan.wraps_result();
        if layout_change.is_none() && !wraps_result {
            return self.plan_call_with_plan(plan, Some(result_type), context);
        }
        match layout_change {
            Some(change) => {
                let call_type = (!wraps_result).then_some(result_type);
                let call = self.plan_call_with_plan(plan, call_type, context);
                call.map_observable_expression(|setup, call| {
                    let (layout_change_setup, value) = change.lower(self, call);
                    setup.extend(layout_change_setup);
                    value
                })
            }
            None => self.plan_go_abi_wrapped_call(&plan, result_type),
        }
    }

    pub(in crate::lowering) fn plan_operand_leaf(
        &mut self,
        expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        match expression {
            Expression::Literal { literal, ty, .. } => self.plan_literal(literal, ty),
            Expression::Identifier {
                value,
                ty,
                resolution,
                ..
            } => self.plan_identifier_value(expression, value, resolution, ty, ctx),
            Expression::Call { ty, .. } => {
                let site =
                    CallSite::of(expression).expect("internal error: a call has a call site");
                self.plan_call_value(site, ty, ctx)
            }
            Expression::Unit { .. } => {
                ValuePlan::computed(Vec::new(), self.unit_value(Some(expression), None))
            }
            Expression::Lambda {
                params, body, ty, ..
            } => self.plan_lambda(params, body, ty, ctx),
            Expression::Function {
                params, body, ty, ..
            } => match body.definition() {
                Some(body) => self.plan_lambda(params, body, ty, ctx),
                None => ValuePlan::without_value(Vec::new()),
            },
            Expression::If { ty, .. }
            | Expression::IfLet { ty, .. }
            | Expression::Match { ty, .. }
            | Expression::Select { ty, .. }
            | Expression::Block { ty, .. } => self.plan_to_operand_temp(expression, ty, ctx),
            Expression::Assignment {
                target,
                value,
                compound_operator,
                ..
            } => {
                let setup = self.build_assignment_plan(target, value, compound_operator.as_ref());
                ValuePlan::computed(setup, self.unit_value(Some(expression), None))
            }
            Expression::Assert {
                expression: operand,
                ..
            } => ValuePlan::computed(
                vec![self.lower_assert_statement(expression, operand).into()],
                self.unit_value(Some(expression), None),
            ),
            Expression::Let { .. }
            | Expression::Tuple { .. }
            | Expression::StructCall { .. }
            | Expression::DotAccess { .. }
            | Expression::Return { .. }
            | Expression::Propagate { .. }
            | Expression::TryBlock { .. }
            | Expression::RecoverBlock { .. }
            | Expression::ImplBlock { .. }
            | Expression::Binary { .. }
            | Expression::Unary { .. }
            | Expression::Paren { .. }
            | Expression::Const { .. }
            | Expression::VariableDeclaration { .. }
            | Expression::Loop { .. }
            | Expression::While { .. }
            | Expression::WhileLet { .. }
            | Expression::For { .. }
            | Expression::Break { .. }
            | Expression::Continue { .. }
            | Expression::Enum { .. }
            | Expression::Struct { .. }
            | Expression::TypeAlias { .. }
            | Expression::PackageImport { .. }
            | Expression::Reference { .. }
            | Expression::Interface { .. }
            | Expression::IndexedAccess { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. }
            | Expression::Range { .. }
            | Expression::Cast { .. } => unreachable!(
                "unexpected leaf expression in plan_operand: {:?}",
                expression
            ),
        }
    }

    fn plan_identifier_value(
        &self,
        expression: &Expression,
        value: &str,
        resolution: &IdentifierResolution,
        ty: &Type,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        let go_expression = self
            .queries()
            .plan_identifier(expression, value, resolution, ty, ctx);
        let stability = self.queries().place_read_stability(expression);
        ValuePlan::from_identifier_expression(go_expression, stability)
    }

    pub(in crate::lowering) fn plan_tuple_value(
        &mut self,
        literal: TupleLiteral<'_>,
        position: TuplePosition,
    ) -> ValuePlan {
        let TupleLiteral {
            expression: tuple,
            elements,
            ty,
        } = literal;
        let TypeKind::Tuple(inferred_slot_types) = ty.kind() else {
            panic!("internal error: a tuple literal has the type {ty:?}");
        };
        let tail_slots = match position {
            TuplePosition::Tail => self.queries().tail_tuple_return_slots(tuple),
            TuplePosition::Value => None,
        };
        let slot_types = tail_slots.unwrap_or_else(|| inferred_slot_types.clone());

        let placement = self.tuple_element_placement(literal, &slot_types);
        let (operands, conversions): (Vec<ValuePlan>, Vec<SlotConversion>) = elements
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let slot = slot_types.get(i);
                let function_slot = slot.map(|ty| self.facts.function_slot(ty, None));
                let element_ctx = ExpressionContext::value().with_expected_slot_type(slot);
                let element_ctx = match &function_slot {
                    Some((target, origin)) => element_ctx.with_function_slot(target, *origin),
                    None => element_ctx,
                };
                self.plan_into_slot_deferred(e, element_ctx, placement.target(i, slot))
            })
            .unzip();

        let sequenced = self.sequence_values(operands, CaptureBoundary::SiblingSequence, "v");
        let mut setup = sequenced.setup;
        let element_expressions = self.apply_conversions(&mut setup, sequenced.values, conversions);

        let callee = self
            .queries()
            .make_tuple_callee(&slot_types, element_expressions.len());
        ValuePlan::computed(setup, GoExpression::pure_call(callee, element_expressions))
    }

    pub(in crate::lowering) fn plan_cast(
        &mut self,
        cast: &Expression,
        expression: &Expression,
        ty: &Type,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        let (function_target, slot_origin) = self.facts.function_slot(ty, None);
        let ctx = ctx.with_function_slot(&function_target, slot_origin);

        if let Some(coercion) = self.cast_operand_coercion(cast, &expression.get_type(), ty) {
            let inner = self.plan_value(expression, ctx);
            let mut converted = inner.map_expression(|setup, value| {
                let (coercion_setup, coerced) = coercion.lower(self, value);
                setup.extend(coercion_setup);
                coerced
            });
            if !converted.stability().is_stable_across_calls() {
                converted.make_observable();
            }
            return converted;
        }

        let inner = match self.facts.resolve_to_function_type(ty) {
            Some(_) => self.plan_into_slot(expression, ctx, SlotTarget::Unconverted),
            None => self.plan_value(expression, ctx),
        };
        let go_type = self.queries().go_type(ty);

        let function_layout_change = match (
            self.queries().function_slot_target(expression, ty),
            inner.layout(),
        ) {
            (Some(target), Some(source)) => CoercionPlan::change(&self.queries(), source, &target),
            _ => CoercionPlan::Identity,
        };
        if function_layout_change.changes_layout() {
            return inner
                .map_expression(|setup, value| {
                    let (layout_change_setup, changed) = function_layout_change.lower(self, value);
                    setup.extend(layout_change_setup);
                    changed
                })
                .conversion(go_type);
        }

        let source_ty = expression.get_type();
        let wraps = |newtype: &Type, field: &Type| {
            self.facts
                .newtype_field_type(newtype)
                .is_some_and(|wrapped| self.facts.same_type(&wrapped.demoted(), &field.demoted()))
        };
        if wraps(&source_ty, ty) || wraps(ty, &source_ty) {
            let target_layout = self.facts.value_layout(ty, SlotOrigin::Lisette);
            let source_layout = inner
                .layout()
                .cloned()
                .unwrap_or_else(|| self.facts.value_layout(&source_ty, SlotOrigin::Lisette));
            let layout_change =
                CoercionPlan::change(&self.queries(), &source_layout, &target_layout);
            if layout_change.changes_layout() {
                let changed = inner.map_expression(|setup, value| {
                    let (layout_change_setup, changed) = layout_change.lower(self, value);
                    setup.extend(layout_change_setup);
                    changed
                });
                return if matches!(target_layout, ValueLayout::Named { .. }) {
                    changed.conversion(go_type)
                } else {
                    changed
                };
            }
        }

        if self
            .queries()
            .is_identity_conversion(expression, &inner, ty)
        {
            return inner;
        }

        inner.conversion(go_type)
    }

    pub(in crate::lowering) fn plan_reference(&mut self, inner: &Expression) -> ValuePlan {
        if self.queries().is_unit_call(inner) {
            let operand = self.plan_operand(inner, ExpressionContext::value());
            return operand.settle_observable_value(|setup, value_operand| {
                if let Some(value_operand) = value_operand {
                    setup.extend(effect_statement(value_operand));
                }
                let unit = self.unit_value(Some(inner), None);
                let temp = self.hoist_temp(setup, "ref", unit);
                GoExpression::address_of(GoExpression::identifier(temp))
            });
        }

        let unaddressable = self.queries().is_go_unaddressable(inner);
        let reads_field =
            matches!(inner, Expression::DotAccess { resolution, .. } if resolution.is_field_read());
        let inner_plan = if self
            .facts
            .resolve_to_function_type(&inner.get_type())
            .is_some()
            && (!unaddressable || reads_field)
        {
            if matches!(inner, Expression::Identifier { .. }) {
                self.plan_operand(inner, ExpressionContext::value())
            } else {
                let mut setup = Vec::new();
                let place = self.plan_place(&mut setup, inner, PlaceOrdering::alone());
                ValuePlan::computed(setup, place)
            }
        } else {
            self.plan_value(inner, ExpressionContext::value())
        };

        let inner_ty = inner.get_type();
        inner_plan.map_observable_expression(|setup, emitted| {
            if unaddressable {
                let emitted = self.queries().typed_constant(emitted, &inner_ty);
                let temp = self.hoist_temp(setup, "ref", emitted);
                GoExpression::address_of(GoExpression::identifier(temp))
            } else {
                GoExpression::address_of(emitted)
            }
        })
    }

    pub(in crate::lowering) fn plan_range_value(
        &mut self,
        start: &Option<Box<Expression>>,
        end: &Option<Box<Expression>>,
        ty: &Type,
    ) -> ValuePlan {
        let type_string = self.queries().go_type(ty);

        let bounds: Vec<(&str, &Expression)> = start
            .iter()
            .map(|bound| (go_name::RANGE_START_FIELD, bound.as_ref()))
            .chain(
                end.iter()
                    .map(|bound| (go_name::RANGE_END_FIELD, bound.as_ref())),
            )
            .collect();
        if bounds.is_empty() {
            return ValuePlan::computed(Vec::new(), self.unit_value(None, None));
        }

        let operands: Vec<ValuePlan> = bounds
            .iter()
            .map(|(_, bound)| self.plan_operand(bound, ExpressionContext::value()))
            .collect();
        let sequenced = self.sequence_values(operands, CaptureBoundary::SiblingSequence, "range");
        let fields: Vec<(String, GoExpression)> = bounds
            .iter()
            .zip(sequenced.values)
            .map(|((field, _), value)| (field.to_string(), value))
            .collect();

        let value = GoExpression::struct_literal(type_string, fields, CompositeLayout::ByWidth)
            .position_elements(|index, _| {
                bounds
                    .get(index)
                    .and_then(|(_, bound)| self.facts.source_position(&bound.get_span()))
            });
        ValuePlan::computed(sequenced.setup, value)
    }

    pub(in crate::lowering) fn plan_async_wrapper(
        &mut self,
        kind: AsyncKind,
        expression: &Expression,
    ) -> ValuePlan {
        let immediate_call =
            |body: LoweredBlock| immediate_call(None, body, FunctionLiteralLayout::MultiLine);

        if let Expression::Block { .. } = expression {
            let body = self.with_isolated_function(ReturnContext::Void(Type::unit()), |planner| {
                planner.lower_block_as_body(expression)
            });
            return ValuePlan::without_value(vec![async_statement(kind, immediate_call(body))]);
        }

        let mut setup: Vec<Statement> = Vec::new();
        if let Some(call) = self.try_plan_go_call_discarded(&mut setup, expression) {
            setup.push(async_statement(kind, call));
            return ValuePlan::without_value(setup);
        }

        let direct = self.speculate(|this| {
            let plan = this.plan_value(
                expression,
                ExpressionContext::value()
                    .with_capture_boundary(CaptureBoundary::DirectDelayedCall),
            );
            let operation = this.facts.call_operation(expression);
            let runs_directly = plan.expression().is_some_and(|value| {
                value.stands_as_a_statement() && !needs_iife_for_async(expression, operation, value)
            });
            if !runs_directly {
                return direct_diverging_async(kind, expression, operation, plan);
            }
            let (mut setup, inner) = plan.into_parts();
            setup.push(async_statement(kind, inner));
            Some(setup)
        });
        if let Some(setup) = direct {
            return ValuePlan::without_value(setup);
        }
        let (mut setup, body) = self.plan_delayed_async_body(expression);
        setup.push(async_statement(kind, immediate_call(body)));
        ValuePlan::without_value(setup)
    }

    fn plan_delayed_async_body(
        &mut self,
        expression: &Expression,
    ) -> (Vec<Statement>, LoweredBlock) {
        let (setup, inner) = self
            .plan_value(
                expression,
                ExpressionContext::value().with_capture_boundary(CaptureBoundary::Delayed),
            )
            .into_setup_and_value();

        let mut statements = Vec::new();
        if let Some(inner) = inner {
            statements.extend(if expression.get_type().is_unit() {
                effect_statement(inner)
            } else {
                Some(discard(inner))
            });
        }
        (setup, LoweredBlock { statements })
    }

    pub(in crate::lowering) fn plan_operand(
        &mut self,
        expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        let plan = self.plan_unpositioned_operand(expression, ctx);
        let layout = plan
            .layout()
            .is_none()
            .then(|| self.queries().function_value_layout(expression))
            .flatten();
        let plan = match layout {
            Some(layout) => plan.with_layout(layout),
            None => plan,
        };
        with_source_positions(&self.facts, &written_span(expression), plan)
    }

    fn plan_unpositioned_operand(
        &mut self,
        expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        if let Some(call) = test_log_call(&self.facts, expression) {
            let (setup, call) = self.plan_test_log_call(call);
            return ValuePlan::plain_call(setup, call);
        }
        if expression.get_type().is_never() {
            return self.plan_never_value(expression);
        }
        self.plan_operand_shape(expression, ctx)
    }

    #[expect(clippy::wildcard_enum_match_arm)]
    pub(in crate::lowering) fn plan_operand_shape(
        &mut self,
        expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        match expression {
            Expression::Paren { .. } => {
                unreachable!("internal error: emit received a parenthesized expression")
            }
            Expression::Cast {
                expression: operand,
                ty,
                ..
            } => self.plan_cast(expression, operand, ty, ctx),
            Expression::IndexedAccess {
                expression, index, ..
            } => self.plan_index_access(expression, index),
            Expression::Binary {
                operator,
                left,
                right,
                ..
            } => self.plan_binary(operator, left, right, ctx),
            Expression::Unary {
                operator,
                expression,
                ..
            } => self.plan_unary(operator, expression, ctx),
            Expression::Tuple { elements, ty, .. } => {
                let literal = TupleLiteral {
                    expression,
                    elements,
                    ty,
                };
                self.plan_tuple_value(literal, TuplePosition::Value)
            }
            Expression::Range { start, end, ty, .. } => self.plan_range_value(start, end, ty),
            Expression::StructCall {
                field_assignments,
                spread,
                resolution,
                ty,
                ..
            } => self.plan_struct_call(expression, resolution, field_assignments, spread, ty),
            Expression::Reference {
                expression: inner, ..
            } => self.plan_reference(inner),
            Expression::DotAccess {
                expression: receiver,
                member,
                ty,
                resolution,
                ..
            } => {
                let site = DotAccessSite {
                    expression,
                    receiver,
                    member,
                    ty,
                    resolution,
                };
                self.plan_dot_access(site, ctx)
            }
            Expression::Task {
                expression: inner, ..
            } => self.plan_async_wrapper(AsyncKind::Task, inner),
            Expression::Defer {
                expression: inner, ..
            } => self.plan_async_wrapper(AsyncKind::Defer, inner),
            Expression::TryBlock { items, ty, .. } => {
                let ty = self.queries().fallible_block_type(expression, ty);
                self.plan_try_block(items, &ty)
            }
            Expression::RecoverBlock { items, ty, .. } => {
                let ty = self.queries().fallible_block_type(expression, ty);
                self.plan_recover_block(items, &ty)
            }
            Expression::Propagate { expression, .. } => {
                let (setup, value) = self.plan_propagate(expression);
                let stability = self.queries().path_read_stability(&value);
                ValuePlan::new(setup, value, stability)
            }
            Expression::Loop { body, ty, .. } => self.plan_loop_as_operand_temp(body, ty),
            Expression::If { .. }
            | Expression::IfLet { .. }
            | Expression::Match { .. }
            | Expression::Select { .. }
                if let Some(branching) = Branching::of(expression) =>
            {
                self.plan_branching_as_operand_temp(expression, branching, ctx)
            }
            _ => self.plan_operand_leaf(expression, ctx),
        }
    }
}

fn direct_diverging_async(
    async_kind: AsyncKind,
    expression: &Expression,
    operation: Option<&CallOperation>,
    plan: ValuePlan,
) -> Option<Vec<Statement>> {
    if !plan.diverges() {
        return None;
    }
    let (mut setup, _) = plan.into_setup_and_value();
    let Statement {
        line,
        kind:
            LoweredStatement::ExpressionStatement {
                expression: call,
                diverges: true,
            },
    } = setup.pop()?
    else {
        return None;
    };
    if needs_iife_for_async(expression, operation, &call) {
        return None;
    }
    let mut statement = async_statement(async_kind, call);
    statement.line = line;
    setup.push(statement);
    Some(setup)
}

fn needs_iife_for_async(
    expression: &Expression,
    operation: Option<&CallOperation>,
    value: &GoExpression,
) -> bool {
    let (
        Expression::Call {
            expression: callee,
            args,
            ..
        },
        Some(CallOperation::Native { kind, method }),
    ) = (expression, operation)
    else {
        return false;
    };

    let arity = split_native_receiver(callee, args).map_or(0, |(_, arguments)| arguments.len());
    !matches!(value.syntax_form(), OperandForm::Call)
        || !NativeOperation::new(*kind, method).lowers_to_plain_call(arity)
}

pub(in crate::lowering) fn with_source_positions(
    facts: &EmitFacts<'_>,
    span: &Span,
    plan: ValuePlan,
) -> ValuePlan {
    if !facts.sourcemap() {
        return plan;
    }
    let (Some(start), Some(end)) = (facts.source_position(span), facts.end_position(span)) else {
        return plan;
    };
    plan.map_same_value(|_, mut value| {
        value.node_mut().fill_positions(&start, &end);
        value.positioned(start.clone())
    })
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn function_value_layout(
        &self,
        expression: &Expression,
    ) -> Option<ValueLayout> {
        let ty = expression.get_type();
        self.facts.resolve_to_function_type(&ty)?;
        self.known_form(expression)
            .or_else(|| Some(self.facts.function_slot(&ty, None).0))
    }

    pub(in crate::lowering) fn known_function_layout(
        &self,
        expression: &Expression,
    ) -> Option<ValueLayout> {
        self.facts
            .resolve_to_function_type(&expression.get_type())?;
        self.known_form(expression)
    }

    #[expect(clippy::wildcard_enum_match_arm)]
    fn known_form(&self, expression: &Expression) -> Option<ValueLayout> {
        let expression = expression.unwrap_parens();
        match expression {
            Expression::Lambda { .. } | Expression::Function { .. } => None,
            Expression::Call { .. } => self.call_function_layout(CallSite::of(expression)?.callee),
            Expression::If { .. }
            | Expression::IfLet { .. }
            | Expression::Match { .. }
            | Expression::Block { .. } => self.join_layout(expression),
            _ => self
                .definition_layout(expression)
                .or_else(|| self.scope.binding_layout(expression).cloned()),
        }
    }

    fn definition_layout(&self, expression: &Expression) -> Option<ValueLayout> {
        self.resolve_callee_definition(expression).0?;
        let callee = self.resolve_callable_value(expression)?;
        Some(ValueLayout::Function {
            function_type: expression.get_type(),
            layout: callee.function_layout(self.facts),
        })
    }
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn function_value_layout_change(
        &self,
        expression: &Expression,
        context: ExpressionContext<'_>,
    ) -> Option<FunctionLayoutChange> {
        if context.is_callee() {
            return None;
        }
        let callee = self.resolve_callable_value(expression)?;
        self.resolve_callee_definition(expression).0.as_ref()?;
        let from_go = matches!(callee.origin, CallableOrigin::GoInterop);
        if from_go && !self.is_go_callable(expression)
            || !from_go && context.forces_tagged_go_function()
        {
            return None;
        }
        let FunctionTarget::Function(target) = context.function_target() else {
            return None;
        };
        let source = callee.function_layout(self.facts);
        (!source.same_representation(target)).then(|| FunctionLayoutChange {
            source,
            target: target.clone(),
        })
    }

    pub(in crate::lowering) fn never_result_layout_change(
        &self,
        function_ty: &Type,
        context: ExpressionContext<'_>,
    ) -> Option<(FunctionLayout, FunctionLayout)> {
        let slot = context.generic_result_slot()?;
        let TypeKind::Function(function) = function_ty.kind() else {
            return None;
        };
        if !function.return_type.is_never() {
            return None;
        }
        let return_type = slot
            .as_function_type()
            .map(|slot| slot.return_type.as_ref())
            .filter(|return_type| !returns_go_void(return_type));
        let (source_result, target_result, return_abi) = match return_type {
            Some(return_type) => (
                self.facts.value_layout(&Type::never(), SlotOrigin::Lisette),
                self.facts.value_layout(return_type, SlotOrigin::Lisette),
                return_abi(
                    self.facts,
                    return_type,
                    ReturnSlot::FunctionExpression(context),
                ),
            ),
            None => (
                self.facts.value_layout(&Type::unit(), SlotOrigin::Lisette),
                self.facts.value_layout(&Type::unit(), SlotOrigin::Lisette),
                CallableReturnAbi::Value,
            ),
        };

        let parameters = function
            .params
            .iter()
            .map(|parameter| self.facts.value_layout(&parameter.ty, SlotOrigin::Lisette))
            .collect::<Vec<_>>();

        let source = self.facts.function_layout(
            parameters.clone(),
            &source_result,
            CallableReturnAbi::Void,
            None,
        );

        let target = self
            .facts
            .function_layout(parameters, &target_result, return_abi, None);
        Some((source, target))
    }

    pub(in crate::lowering) fn call_result_layout_change(
        &self,
        plan: &CallPlan<'_, '_>,
        result_type: &Type,
    ) -> Option<CoercionPlan> {
        match self.go_result_layout_change(&plan.resolved.abi, result_type)? {
            GoResultLayoutChange::Whole(change) => Some(change),
            GoResultLayoutChange::Tuple(_) | GoResultLayoutChange::Payload(_) => None,
        }
    }

    pub(in crate::lowering) fn make_tuple_callee(
        &self,
        slot_types: &[Type],
        arity: usize,
    ) -> GoExpression {
        let callee = GoExpression::generated(
            GeneratedPackage::Prelude,
            go_name::make_tuple_constructor(arity),
        );
        if slot_types.len() != arity {
            return callee;
        }
        GoExpression::instantiation(callee, self.format_type_args(slot_types))
    }

    pub(in crate::lowering) fn tail_tuple_return_slots(
        &self,
        tuple: &Expression,
    ) -> Option<Vec<Type>> {
        let Expression::Tuple { ty, .. } = tuple else {
            return None;
        };
        let TypeKind::Tuple(inferred) = ty.kind() else {
            return None;
        };

        let return_ctx = self.scope.current_return_ctx();
        let slots = return_ctx.ty()?.tuple_elements()?;
        (slots.len() == inferred.len()).then(|| slots.to_vec())
    }

    fn is_identity_conversion(
        &self,
        expression: &Expression,
        inner: &ValuePlan,
        ty: &Type,
    ) -> bool {
        if inner
            .expression()
            .and_then(GoExpression::constant_kind)
            .is_some()
        {
            return false;
        }
        let source_ty = expression.get_type();
        if self.facts.resolve_to_function_type(&source_ty).is_some()
            || self.facts.resolve_to_function_type(ty).is_some()
        {
            return false;
        }
        self.facts.target_value_layout(&source_ty).go_type(self)
            == self.facts.target_value_layout(ty).go_type(self)
    }

    pub(in crate::lowering) fn is_go_unaddressable(&self, expression: &Expression) -> bool {
        if self
            .facts
            .resolve_to_function_type(&expression.get_type())
            .is_some()
        {
            return self.function_value_is_unaddressable(expression);
        }
        self.value_is_unaddressable(expression)
    }

    fn function_value_is_unaddressable(&self, expression: &Expression) -> bool {
        match expression {
            Expression::Identifier {
                resolution: IdentifierResolution::Definition { name, .. },
                ..
            } => !self.facts.definition(name).is_variable(),
            Expression::Identifier {
                value, resolution, ..
            } => !matches!(
                self.scope
                    .resolve_identifier_with_resolution(value, resolution),
                Some(BindingValue::GoName(_))
            ),
            Expression::DotAccess {
                resolution: DotAccessResolution::PackageMember { definition, .. },
                ..
            } => !definition
                .as_ref()
                .is_some_and(|name| self.facts.definition(name).is_variable()),
            Expression::DotAccess { resolution, .. } if resolution.is_field_read() => {
                !self.receiver_is_addressable(expression)
            }
            Expression::IndexedAccess { .. }
            | Expression::Unary {
                operator: UnaryOperator::Deref,
                ..
            } => !self.receiver_is_addressable(expression),
            Expression::Literal { .. }
            | Expression::Lambda { .. }
            | Expression::Block { .. }
            | Expression::Let { .. }
            | Expression::Call { .. }
            | Expression::If { .. }
            | Expression::IfLet { .. }
            | Expression::Match { .. }
            | Expression::Tuple { .. }
            | Expression::StructCall { .. }
            | Expression::DotAccess { .. }
            | Expression::Assignment { .. }
            | Expression::Return { .. }
            | Expression::Propagate { .. }
            | Expression::TryBlock { .. }
            | Expression::RecoverBlock { .. }
            | Expression::Binary { .. }
            | Expression::Unary { .. }
            | Expression::Paren { .. }
            | Expression::Loop { .. }
            | Expression::While { .. }
            | Expression::WhileLet { .. }
            | Expression::For { .. }
            | Expression::Break { .. }
            | Expression::Continue { .. }
            | Expression::Reference { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. }
            | Expression::Assert { .. }
            | Expression::Select { .. }
            | Expression::Unit { .. }
            | Expression::Range { .. }
            | Expression::Cast { .. }
            | declaration_expression!() => true,
        }
    }

    fn value_is_unaddressable(&self, expression: &Expression) -> bool {
        match expression {
            Expression::Call { .. } => true,
            Expression::Identifier {
                value,
                ty,
                resolution,
                ..
            } if !ty.is_function() => self.identifier_is_unaddressable(value, resolution, ty),
            Expression::DotAccess { ty, resolution, .. } if !ty.is_function() => {
                matches!(resolution, DotAccessResolution::EnumVariant { .. })
            }
            Expression::StructCall { ty, .. } => self
                .facts
                .as_enum(ty)
                .is_some_and(|enum_id| self.facts.enum_form(&enum_id) == EnumForm::Integer),
            Expression::Literal { .. }
            | Expression::Lambda { .. }
            | Expression::Block { .. }
            | Expression::Let { .. }
            | Expression::Identifier { .. }
            | Expression::If { .. }
            | Expression::IfLet { .. }
            | Expression::Match { .. }
            | Expression::Tuple { .. }
            | Expression::DotAccess { .. }
            | Expression::Assignment { .. }
            | Expression::Return { .. }
            | Expression::Propagate { .. }
            | Expression::TryBlock { .. }
            | Expression::RecoverBlock { .. }
            | Expression::Binary { .. }
            | Expression::Unary { .. }
            | Expression::Paren { .. }
            | Expression::Loop { .. }
            | Expression::While { .. }
            | Expression::WhileLet { .. }
            | Expression::For { .. }
            | Expression::Break { .. }
            | Expression::Continue { .. }
            | Expression::Reference { .. }
            | Expression::IndexedAccess { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. }
            | Expression::Assert { .. }
            | Expression::Select { .. }
            | Expression::Unit { .. }
            | Expression::Range { .. }
            | Expression::Cast { .. }
            | declaration_expression!() => false,
        }
    }

    fn identifier_is_unaddressable(
        &self,
        value: &str,
        resolution: &IdentifierResolution,
        ty: &Type,
    ) -> bool {
        match self
            .scope
            .resolve_identifier_with_resolution(value, resolution)
        {
            Some(binding) => binding.as_go_name().is_none(),
            None => self.facts.is_lisette_enum(ty),
        }
    }
}
