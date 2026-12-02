use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression, UnaryOperator};

use super::helpers::{expression_text, signed_integer_literal};

pub(crate) fn check_neg_multiply(expression: &Expression, state: &FileVisitState) {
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

    let operand = if signed_integer_literal(right.unwrap_parens()) == Some(-1) {
        left
    } else if signed_integer_literal(left.unwrap_parens()) == Some(-1) {
        right
    } else {
        return;
    };

    let inner = operand.unwrap_parens();
    if signed_integer_literal(inner) == Some(-1)
        || matches!(
            inner,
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
        .underlying_simple_kind(&inner.get_type())
        .is_some_and(|kind| kind.is_signed_int() || kind.is_float())
    {
        return;
    }

    let Some(text) = expression_text(state.source(), operand) else {
        return;
    };

    let replacement = format!("-{text}");
    state.sink.push(
        diagnostics::lint::neg_multiply(span, text).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement.clone()),
        )),
    );
}
