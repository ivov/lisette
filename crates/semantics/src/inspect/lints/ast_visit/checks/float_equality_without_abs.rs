use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression, Literal};

use super::helpers::is_float_operand;

pub(crate) fn check_float_equality_without_abs(expression: &Expression, state: &FileVisitState) {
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
    let (difference, margin) = match operator {
        LessThan | LessThanOrEqual => (left.unwrap_parens(), right.unwrap_parens()),
        GreaterThan | GreaterThanOrEqual => (right.unwrap_parens(), left.unwrap_parens()),
        _ => return,
    };

    let Expression::Binary {
        operator: Subtraction,
        left: minuend,
        right: subtrahend,
        span: difference_span,
        ..
    } = difference
    else {
        return;
    };
    if state
        .facts
        .rejected_binary_spans()
        .contains(difference_span)
    {
        return;
    }
    if !is_float_operand(state.store, minuend) || !is_float_operand(state.store, subtrahend) {
        return;
    }

    if !is_positive_numeric_literal(margin) {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::float_equality_without_abs(span));
}

fn is_positive_numeric_literal(expression: &Expression) -> bool {
    match expression {
        Expression::Literal {
            literal: Literal::Float { value, .. },
            ..
        } => *value > 0.0,
        Expression::Literal {
            literal: Literal::Integer { value, .. },
            ..
        } => *value > 0,
        _ => false,
    }
}
