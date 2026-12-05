use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression, Literal};

use super::helpers::is_float_operand;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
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
        LessThan | LessThanOrEqual => (left, right),
        GreaterThan | GreaterThanOrEqual => (right, left),
        _ => return,
    };

    let Expression::Binary {
        operator: Subtraction,
        left: minuend,
        right: subtrahend,
        id: difference_id,
        ..
    } = difference.as_ref()
    else {
        return;
    };
    if state.facts.rejected_binaries().contains(difference_id) {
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
