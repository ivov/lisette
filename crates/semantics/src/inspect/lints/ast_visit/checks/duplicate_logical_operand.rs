use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{expression_text, expressions_equivalent, is_repeatable};

pub(crate) fn check_duplicate_logical_operand(expression: &Expression, state: &FileVisitState) {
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

    let left_inner = left.unwrap_parens();
    let right_inner = right.unwrap_parens();

    if !is_repeatable(left_inner) || !is_repeatable(right_inner) {
        return;
    }

    if !expressions_equivalent(left_inner, right_inner) {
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
