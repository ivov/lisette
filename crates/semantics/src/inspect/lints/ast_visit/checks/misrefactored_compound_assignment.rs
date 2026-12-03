use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{expression_text, expressions_equivalent, is_repeatable};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Assignment {
        target,
        value,
        compound_operator: Some(compound),
        span,
        ..
    } = expression
    else {
        return;
    };

    let target = target.unwrap_parens();
    if !is_repeatable(target) {
        return;
    }

    let Expression::Binary {
        operator: rhs_operator,
        left: rhs_left,
        right: rhs_right,
        ..
    } = value.unwrap_parens()
    else {
        return;
    };
    if rhs_operator != compound {
        return;
    }

    if !is_idempotent(*compound) {
        return;
    }
    let other = if expressions_equivalent(target, rhs_left) {
        rhs_right
    } else if expressions_equivalent(target, rhs_right) {
        rhs_left
    } else {
        return;
    };

    let Some(compound_operator_text) = compound.compound_assignment_symbol() else {
        return;
    };
    let (Some(target_text), Some(other_text)) = (
        expression_text(state.source(), target),
        expression_text(state.source(), other),
    ) else {
        return;
    };

    state
        .sink
        .push(diagnostics::lint::misrefactored_compound_assignment(
            span,
            target_text,
            compound_operator_text,
            other_text,
        ));
}

fn is_idempotent(operator: BinaryOperator) -> bool {
    matches!(
        operator,
        BinaryOperator::BitwiseAnd | BinaryOperator::BitwiseOr
    )
}
