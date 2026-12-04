use super::helpers::{expressions_equivalent, is_repeatable};
use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use syntax::ast::{BinaryOperator, Expression};
use syntax::types::SimpleKind;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary {
        operator: BinaryOperator::BitwiseOr,
        left,
        right,
        span,
        ..
    } = expression
    else {
        return;
    };

    let (Some(first), Some(second)) = (as_shift(left), as_shift(right)) else {
        return;
    };

    let (left_shift, right_shift) = match (first.is_left_shift, second.is_left_shift) {
        (true, false) => (first, second),
        (false, true) => (second, first),
        _ => return,
    };

    let Some(width) = unsigned_width(state.store, left_shift.value) else {
        return;
    };

    if left_shift.amount == 0
        || left_shift.amount >= width
        || left_shift.amount.checked_add(right_shift.amount) != Some(width)
    {
        return;
    }

    if !expressions_equivalent(left_shift.value, right_shift.value)
        || !is_repeatable(left_shift.value)
    {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::manual_rotate(span, width));
}

struct Shift<'a> {
    value: &'a Expression,
    amount: u64,
    is_left_shift: bool,
}

fn as_shift(expression: &Expression) -> Option<Shift<'_>> {
    let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };

    let is_left_shift = match operator {
        BinaryOperator::ShiftLeft => true,
        BinaryOperator::ShiftRight => false,
        _ => return None,
    };

    Some(Shift {
        value: left.unwrap_parens(),
        amount: right.as_integer()?,
        is_left_shift,
    })
}

fn unsigned_width(store: &Store, value: &Expression) -> Option<u64> {
    match store.unaliased(&value.get_type()).as_simple()? {
        SimpleKind::Uint8 | SimpleKind::Byte => Some(8),
        SimpleKind::Uint16 => Some(16),
        SimpleKind::Uint32 => Some(32),
        SimpleKind::Uint64 => Some(64),
        _ => None,
    }
}
