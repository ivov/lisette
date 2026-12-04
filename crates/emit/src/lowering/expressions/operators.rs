use crate::Planner;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lowering::calls::predicates::strip_negations;
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::{
    Definition, ElseArm, IfPlan, LoweredBlock, LoweredStatement, Statement, assign, define,
};
use crate::target::ir::go_expression::GoLiteral;
use crate::target::ir::go_expression::{GoBinaryOperator, GoExpressionNode, GoUnaryOperator};
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::values::{CaptureBoundary, ConstantKind, GoExpression};
use syntax::ast::{BinaryOperator, BindingId, Expression, Literal, UnaryOperator};
use syntax::constant::{self, Constant, ConstantSource};
use syntax::program;
use syntax::types::{self, ScaledImaginary, SimpleKind, Type};

fn imaginary_product(value: GoExpression, coefficient: f64) -> GoExpression {
    GoExpression::call(
        GoExpression::external_name("complex".to_string()),
        vec![
            GoExpression::integer(0),
            GoExpression::binary(
                value,
                GoBinaryOperator::Multiplication,
                GoExpression::token(coefficient.to_string()),
            ),
        ],
    )
}

impl Planner<'_> {
    pub(in crate::lowering) fn plan_binary(
        &mut self,
        operator: &BinaryOperator,
        left_expression: &Expression,
        right_expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        if matches!(operator, BinaryOperator::Pipeline) {
            unreachable!("pipeline expressions are lowered during inference")
        }

        let left_ty = &left_expression.get_type();
        let right_ty = &right_expression.get_type();
        let typed_left = (matches!(
            operator,
            BinaryOperator::ShiftLeft | BinaryOperator::ShiftRight
        ) && self.queries().is_go_constant_expression(left_expression)
            && !self.queries().is_go_constant_expression(right_expression))
        .then_some(left_ty);

        if matches!(operator, BinaryOperator::Multiplication)
            && let Some(scaled) = types::scaled_imaginary(
                left_expression.imaginary_coefficient(),
                self.facts
                    .simple_kind(left_ty)
                    .is_some_and(SimpleKind::is_float),
                right_expression.imaginary_coefficient(),
                self.facts
                    .simple_kind(right_ty)
                    .is_some_and(SimpleKind::is_float),
            )
        {
            let (operand, coefficient) = match scaled {
                ScaledImaginary::FloatLeft(coefficient) => (left_expression, coefficient),
                ScaledImaginary::FloatRight(coefficient) => (right_expression, coefficient),
            };
            let plan = self.plan_operand(operand, ctx);
            return plan.map_expression(|_, value| imaginary_product(value, coefficient));
        }

        if matches!(operator, BinaryOperator::And | BinaryOperator::Or) {
            return self.plan_short_circuit_binary(
                operator,
                left_expression,
                right_expression,
                ctx,
            );
        }

        let left_plan = self.plan_composite_value(left_expression, ctx);
        let right_plan = self.plan_composite_value(right_expression, ctx);
        self.combine_binary(operator, (typed_left, left_plan), right_plan)
    }

    pub(in crate::lowering) fn plan_lowered_binary(
        &mut self,
        operator: &BinaryOperator,
        left: ValuePlan,
        right: ValuePlan,
    ) -> ValuePlan {
        self.combine_binary(operator, (None, left), right)
    }

    fn combine_binary(
        &mut self,
        operator: &BinaryOperator,
        (typed_left, left): (Option<&Type>, ValuePlan),
        right: ValuePlan,
    ) -> ValuePlan {
        let sequenced =
            self.sequence_value_array([left, right], CaptureBoundary::SiblingSequence, "left");
        let stability = sequenced.stability;
        let setup = sequenced.setup;
        let [mut left, right] = sequenced.values;
        if let Some(left_ty) = typed_left {
            left = GoExpression::conversion(self.queries().go_type(left_ty), left);
        }
        ValuePlan::new(
            setup,
            GoExpression::binary(left, operator.into(), right),
            stability,
        )
    }

    fn plan_short_circuit_binary(
        &mut self,
        operator: &BinaryOperator,
        left_expression: &Expression,
        right_expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        let left_operand = self.plan_composite_value(left_expression, ctx);
        let right_operand = self.plan_composite_value(right_expression, ctx);
        let (mut setup, left_value) = left_operand.into_parts();
        let (mut statements, mut right_value) = right_operand.into_parts();
        if let Some(inlined) = inline_single_read(&statements, &right_value) {
            statements.clear();
            right_value = inlined;
        }
        if statements.is_empty() {
            return ValuePlan::computed(
                setup,
                GoExpression::binary(left_value, operator.into(), right_value),
            );
        }

        let result = self.fresh_declared("cond");
        let read = GoExpression::identifier(result.clone());
        let reaches_right = if *operator == BinaryOperator::And {
            read.clone()
        } else {
            GoExpression::unary(GoUnaryOperator::Not, read.clone())
        };
        statements.push(assign(read, right_value));
        setup.push(define(result.clone(), left_value));
        setup.push(
            LoweredStatement::If(IfPlan::plain(
                reaches_right,
                LoweredBlock { statements },
                ElseArm::None,
            ))
            .into(),
        );
        ValuePlan::captured(setup, result)
    }

    pub(in crate::lowering) fn plan_unary(
        &mut self,
        operator: &UnaryOperator,
        expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        if matches!(operator, UnaryOperator::Negative)
            && let Expression::Literal {
                literal:
                    Literal::Integer {
                        value: 9223372036854775808,
                        ..
                    },
                ..
            } = expression
        {
            return ValuePlan::constant(GoLiteral::Int(i128::from(i64::MIN)), ConstantKind::Int);
        }

        match operator {
            UnaryOperator::Not => self.plan_unary_not(expression, ctx),
            UnaryOperator::Negative => self
                .plan_operand(expression, ctx)
                .unary(GoUnaryOperator::Negate),
            UnaryOperator::BitwiseNot => self
                .plan_operand(expression, ctx)
                .unary(GoUnaryOperator::Complement),
            UnaryOperator::Deref => self.plan_operand(expression, ctx).dereference(),
        }
    }

    pub(in crate::lowering) fn plan_unary_not(
        &mut self,
        expression: &Expression,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        if let Expression::Binary {
            operator: cmp,
            left,
            right,
            ..
        } = expression
            && let Some(flipped) = flip_comparison(cmp)
            && flip_preserves_nan(&self.facts, cmp, left, right)
        {
            return self.plan_binary(&flipped, left, right, ctx);
        }
        let (innermost, inner_polarity) = strip_negations(expression);
        if let Some(predicate) =
            self.try_plan_fused_predicate_value(innermost, inner_polarity.flip())
        {
            return predicate;
        }
        if matches!(expression, Expression::Call { .. }) {
            let mut setup: Vec<Statement> = Vec::new();
            if let Some(negated) = self.try_plan_negated_call(&mut setup, expression) {
                return ValuePlan::computed(setup, negated);
            }
        }

        let operand = self.plan_operand(expression, ctx);
        operand.unary(GoUnaryOperator::Not)
    }
}

pub(in crate::lowering) fn flip_comparison(operator: &BinaryOperator) -> Option<BinaryOperator> {
    match operator {
        BinaryOperator::Equal => Some(BinaryOperator::NotEqual),
        BinaryOperator::NotEqual => Some(BinaryOperator::Equal),
        BinaryOperator::LessThan => Some(BinaryOperator::GreaterThanOrEqual),
        BinaryOperator::LessThanOrEqual => Some(BinaryOperator::GreaterThan),
        BinaryOperator::GreaterThan => Some(BinaryOperator::LessThanOrEqual),
        BinaryOperator::GreaterThanOrEqual => Some(BinaryOperator::LessThan),
        BinaryOperator::Addition
        | BinaryOperator::Subtraction
        | BinaryOperator::Multiplication
        | BinaryOperator::Division
        | BinaryOperator::BitwiseAnd
        | BinaryOperator::BitwiseOr
        | BinaryOperator::BitwiseXor
        | BinaryOperator::BitwiseAndNot
        | BinaryOperator::ShiftLeft
        | BinaryOperator::ShiftRight
        | BinaryOperator::Remainder
        | BinaryOperator::And
        | BinaryOperator::Or
        | BinaryOperator::Pipeline => None,
    }
}

fn inline_single_read(statements: &[Statement], read: &GoExpression) -> Option<GoExpression> {
    let [statement] = statements else {
        return None;
    };
    let LoweredStatement::Define(Definition { names, value }) = &statement.kind else {
        return None;
    };
    let [name] = names.as_slice() else {
        return None;
    };
    let mut inlined = read.node().clone();
    let mut reads = 0;
    (fold_read(&mut inlined, name, value.node(), &mut reads) && reads == 1)
        .then(|| read.with_node(inlined))
}

fn fold_read(
    node: &mut GoExpressionNode,
    name: &GoIdentifier,
    value: &GoExpressionNode,
    reads: &mut usize,
) -> bool {
    match node {
        GoExpressionNode::Identifier(read) if read.refers_to_same(name) => {
            *reads += 1;
            *node = value.clone();
            true
        }
        GoExpressionNode::Literal(_) => true,
        GoExpressionNode::Selector { base, .. } => fold_read(base, name, value, reads),
        GoExpressionNode::Unary { operand, .. } => fold_read(operand, name, value, reads),
        GoExpressionNode::Binary {
            operator,
            left,
            right,
        } => {
            !matches!(operator, GoBinaryOperator::And | GoBinaryOperator::Or)
                && fold_read(left, name, value, reads)
                && fold_read(right, name, value, reads)
        }
        GoExpressionNode::Identifier(_)
        | GoExpressionNode::Qualified { .. }
        | GoExpressionNode::Type(_)
        | GoExpressionNode::CompositeLiteral { .. }
        | GoExpressionNode::Call { .. }
        | GoExpressionNode::Instantiation { .. }
        | GoExpressionNode::Index { .. }
        | GoExpressionNode::Slice { .. }
        | GoExpressionNode::TypeAssertion { .. }
        | GoExpressionNode::AddressOf(_)
        | GoExpressionNode::Dereference(_)
        | GoExpressionNode::Conversion { .. }
        | GoExpressionNode::Spread(_)
        | GoExpressionNode::FunctionLiteral { .. }
        | GoExpressionNode::Unreachable => false,
    }
}

pub(in crate::lowering) fn flip_preserves_nan(
    facts: &EmitFacts<'_>,
    operator: &BinaryOperator,
    left: &Expression,
    right: &Expression,
) -> bool {
    matches!(operator, BinaryOperator::Equal | BinaryOperator::NotEqual)
        || (is_non_float(facts, left) && is_non_float(facts, right))
}

fn is_non_float(facts: &EmitFacts<'_>, expression: &Expression) -> bool {
    facts
        .underlying_simple_kind(&expression.get_type())
        .is_some_and(|kind| !kind.is_float())
}

impl ConstantSource for PlannerQueries<'_, '_> {
    fn definition(&self, qualified_name: &str) -> Option<&program::Definition> {
        self.facts.find_definition(qualified_name)
    }

    fn local_constant(&self, binding: BindingId) -> Option<Constant> {
        self.scope.local_constant(binding)
    }
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn is_go_constant_expression(&self, expression: &Expression) -> bool {
        !matches!(constant::evaluate(expression, self), Ok(None))
    }
}
