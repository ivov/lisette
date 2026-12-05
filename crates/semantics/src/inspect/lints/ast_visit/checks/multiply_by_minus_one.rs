use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use syntax::ast::{BinaryOperator, Expression, UnaryOperator};

use super::helpers::{expression_text, signed_integer_literal};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary {
        operator: BinaryOperator::Multiplication,
        left,
        right,
        span,
        ..
    } = expression
    else {
        return;
    };

    let gap = (left.get_span().end() as usize)..(right.get_span().byte_offset as usize);
    let is_lowered_compound_assignment = state
        .source()
        .get(gap)
        .is_some_and(|text| text.contains('='));
    if is_lowered_compound_assignment {
        return;
    }

    let operand = if signed_integer_literal(right) == Some(-1) {
        left
    } else if signed_integer_literal(left) == Some(-1) {
        right
    } else {
        return;
    };

    if signed_integer_literal(operand) == Some(-1)
        || matches!(
            operand.as_ref(),
            Expression::Unary {
                operator: UnaryOperator::Negative,
                ..
            }
        )
    {
        return;
    }

    if !state
        .store
        .underlying_simple_kind(&operand.get_type())
        .is_some_and(|kind| kind.is_signed_int() || kind.is_float())
    {
        return;
    }

    let Some(text) = expression_text(state.source(), operand) else {
        return;
    };

    let replacement = format!("-{text}");
    state.sink.push(
        diagnostics::lint::multiply_by_minus_one(span, text)
            .with_fix(Fix::replace_with(*span, replacement)),
    );
}
