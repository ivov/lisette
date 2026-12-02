use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{is_zero_literal, swap_comparison_sides};

pub(crate) fn check_unsigned_comparison(expression: &Expression, state: &FileVisitState) {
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
    if !matches!(
        operator,
        Equal | NotEqual | LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual
    ) {
        return;
    }

    let operator = match (
        is_zero_literal(left.unwrap_parens()),
        is_zero_literal(right.unwrap_parens()),
    ) {
        (true, false)
            if state
                .store
                .underlying_simple_kind(&right.get_type())
                .is_some_and(|kind| kind.is_unsigned_int()) =>
        {
            swap_comparison_sides(*operator)
        }
        (false, true)
            if state
                .store
                .underlying_simple_kind(&left.get_type())
                .is_some_and(|kind| kind.is_unsigned_int()) =>
        {
            *operator
        }
        _ => return,
    };

    let always_true = match operator {
        LessThan => false,
        GreaterThanOrEqual => true,
        _ => return,
    };

    state
        .sink
        .push(diagnostics::lint::unsigned_comparison(span, always_true));
}
