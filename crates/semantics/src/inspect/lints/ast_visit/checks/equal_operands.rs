use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};
use syntax::types::SimpleKind;

use super::helpers::{expressions_equivalent, is_side_effect_free, signed_integer_literal};

pub(crate) fn check_equal_operands(expression: &Expression, state: &FileVisitState) {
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
    let note = match operator {
        BitwiseAnd | BitwiseOr => "is that operand",
        BitwiseXor | BitwiseAndNot | Subtraction => "is always `0`",
        Division => "is always `1`, unless the operand is `0`, which panics",
        Remainder => "is always `0`, unless the operand is `0`, which panics",
        _ => return,
    };
    let left = left.unwrap_parens();
    let right = right.unwrap_parens();
    if !expressions_equivalent(left, right) {
        return;
    }
    if signed_integer_literal(left).is_some() || !is_side_effect_free(left) {
        return;
    }
    let is_integer = state
        .store
        .underlying_simple_kind(&left.get_type())
        .is_some_and(|kind| kind.is_integer() || kind == SimpleKind::Uintptr);
    if !is_integer {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::equal_operands(span, note));
}
