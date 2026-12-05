use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{expression_text, expressions_equivalent, is_repeatable};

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

    if !matches!(operator, BinaryOperator::And | BinaryOperator::Or) {
        return;
    }

    if !is_repeatable(left) || !is_repeatable(right) {
        return;
    }

    if !expressions_equivalent(left, right) {
        return;
    }

    let Some(operand_text) = expression_text(state.source(), left) else {
        return;
    };

    state
        .sink
        .push(diagnostics::lint::duplicate_logical_operand(
            span,
            operand_text,
        ));
}
