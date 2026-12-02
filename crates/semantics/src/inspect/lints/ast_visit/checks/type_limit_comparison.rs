use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};
use syntax::types::SimpleKind;

use super::helpers::{signed_integer_literal, swap_comparison_sides};

pub(crate) fn check_type_limit_comparison(expression: &Expression, state: &FileVisitState) {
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

    let Some((floor, ceil)) =
        fixed_width_limits(state.store.underlying_simple_kind(&operand.get_type()))
    else {
        return;
    };

    let always_true = match operator {
        GreaterThan if literal_value == ceil => false,
        LessThanOrEqual if literal_value == ceil => true,
        LessThan if Some(literal_value) == floor => false,
        GreaterThanOrEqual if Some(literal_value) == floor => true,
        _ => return,
    };

    state
        .sink
        .push(diagnostics::lint::type_limit_comparison(span, always_true));
}

fn fixed_width_limits(kind: Option<SimpleKind>) -> Option<(Option<i128>, i128)> {
    use SimpleKind::*;
    let (floor, ceil) = match kind? {
        Int8 => (Some(i8::MIN as i128), i8::MAX as i128),
        Int16 => (Some(i16::MIN as i128), i16::MAX as i128),
        Int32 => (Some(i32::MIN as i128), i32::MAX as i128),
        Int64 => (Some(i64::MIN as i128), i64::MAX as i128),
        Uint8 | Byte => (None, u8::MAX as i128),
        Uint16 => (None, u16::MAX as i128),
        Uint32 => (None, u32::MAX as i128),
        Uint64 => (None, u64::MAX as i128),
        _ => return None,
    };
    Some((floor, ceil))
}
