use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{is_zero_literal, swap_comparison_sides};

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
    if !operator.is_comparison() {
        return;
    }

    let operator = match (is_zero_literal(left), is_zero_literal(right)) {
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
        .push(lint::unsigned_comparison(span, always_true));
}
