use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression, Literal, UnaryOperator};
use syntax::program::resolved_definition_name;

use super::helpers::{expressions_equivalent, is_float_operand, is_side_effect_free};

pub(crate) fn check_float_cmp(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary {
        operator,
        left,
        right,
        span,
        ..
    } = expression
    else {
        return;
    };

    use BinaryOperator::*;
    let is_equal = match operator {
        Equal => true,
        NotEqual => false,
        _ => return,
    };

    if state.facts.rejected_binary_spans().contains(span) {
        return;
    }

    let left = left.unwrap_parens();
    let right = right.unwrap_parens();
    if !is_float_operand(state.store, left) || !is_float_operand(state.store, right) {
        return;
    }

    if expressions_equivalent(left, right) && is_side_effect_free(left) {
        return;
    }

    if is_exact_operand(left) || is_exact_operand(right) {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::float_cmp(span, is_equal));
}

fn is_exact_operand(expression: &Expression) -> bool {
    if is_float_zero(expression) {
        return true;
    }
    let Expression::Call {
        expression: callee, ..
    } = expression
    else {
        return false;
    };
    matches!(
        resolved_definition_name(callee),
        Some("go:math.NaN" | "go:math.Inf")
    )
}

fn is_float_zero(expression: &Expression) -> bool {
    let inner = match expression {
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => expression.unwrap_parens(),
        other => other,
    };
    match inner {
        Expression::Literal {
            literal: Literal::Integer { value: 0, .. },
            ..
        } => true,
        Expression::Literal {
            literal: Literal::Float { value, .. },
            ..
        } => *value == 0.0,
        _ => false,
    }
}
