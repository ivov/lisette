use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};
use syntax::types::SimpleKind;

use super::helpers::{signed_integer_literal, swap_comparison_sides};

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
    if !matches!(
        operator,
        LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual
    ) {
        return;
    }

    let left = left.unwrap_parens();
    let right = right.unwrap_parens();

    let (operand, literal_value, operator) =
        match (signed_integer_literal(left), signed_integer_literal(right)) {
            (None, Some(literal_value)) => (left, literal_value, *operator),
            (Some(literal_value), None) => (right, literal_value, swap_comparison_sides(*operator)),
            _ => return,
        };

    let Some(kind) = state.store.underlying_simple_kind(&operand.get_type()) else {
        return;
    };
    if matches!(
        kind,
        SimpleKind::Int | SimpleKind::Uint | SimpleKind::Uintptr
    ) {
        return;
    }
    let Some((floor, ceil)) = kind.integer_range() else {
        return;
    };

    let always_true = match operator {
        GreaterThan if literal_value == ceil => false,
        LessThanOrEqual if literal_value == ceil => true,
        LessThan if literal_value == floor && kind.is_signed_int() => false,
        GreaterThanOrEqual if literal_value == floor && kind.is_signed_int() => true,
        _ => return,
    };

    state
        .sink
        .push(diagnostics::lint::type_limit_comparison(span, always_true));
}
