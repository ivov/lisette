use crate::inspect::comparison::operands_fit_one_type;
use crate::inspect::equivalence::is_side_effect_free;
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{expression_text, expressions_equivalent};

pub(crate) fn check_double_comparison(expression: &Expression, state: &FileVisitState) {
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
    if !matches!(operator, And | Or) {
        return;
    }

    let Some((left_op, left_lhs, left_rhs)) = as_comparison(left) else {
        return;
    };
    let Some((right_op, right_lhs, right_rhs)) = as_comparison(right) else {
        return;
    };

    if !(expressions_equivalent(left_lhs, right_lhs) && expressions_equivalent(left_rhs, right_rhs))
    {
        return;
    }
    if !(is_side_effect_free(left_lhs) && is_side_effect_free(left_rhs)) {
        return;
    }

    let both_non_float = is_known_non_float(left_lhs, state) && is_known_non_float(left_rhs, state);
    let Some(combined) = combined_operator(*operator, left_op, right_op, both_non_float) else {
        return;
    };

    let mut diagnostic = diagnostics::lint::double_comparison(span, combined);
    if let (Some(lhs), Some(rhs)) = (
        expression_text(state.source(), left_lhs),
        expression_text(state.source(), left_rhs),
    ) {
        let replacement = format!("{lhs} {combined} {rhs}");
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}

fn is_known_non_float(expression: &Expression, state: &FileVisitState<'_>) -> bool {
    state
        .store
        .underlying_simple_kind(&expression.get_type())
        .is_some_and(|kind| !kind.is_float())
}

fn as_comparison(expression: &Expression) -> Option<(BinaryOperator, &Expression, &Expression)> {
    use BinaryOperator::*;
    let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    if !matches!(
        operator,
        LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual | Equal | NotEqual
    ) {
        return None;
    }
    let left = left.unwrap_parens();
    let right = right.unwrap_parens();
    if !operands_fit_one_type(left, right) {
        return None;
    }
    Some((*operator, left, right))
}

fn combined_operator(
    outer: BinaryOperator,
    left_op: BinaryOperator,
    right_op: BinaryOperator,
    both_non_float: bool,
) -> Option<&'static str> {
    use BinaryOperator::*;
    let pair = |x, y| (left_op == x && right_op == y) || (left_op == y && right_op == x);
    match outer {
        Or if pair(LessThan, Equal) => Some("<="),
        Or if pair(GreaterThan, Equal) => Some(">="),
        Or if pair(LessThan, GreaterThan) && both_non_float => Some("!="),
        And if pair(LessThanOrEqual, GreaterThanOrEqual) => Some("=="),
        _ => None,
    }
}
