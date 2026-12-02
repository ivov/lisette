use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{
    as_tight_operand, cannot_panic_or_mutate, expression_text, is_bare_identifier,
    lambda_is_annotated, mentions_identifier, method_call, reads_as_method_call, unary_lambda,
};

pub(crate) fn check_manual_contains(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, args, span)) = method_call(expression, "any") else {
        return;
    };
    let [closure] = args else {
        return;
    };
    let Some((param, body)) = unary_lambda(closure) else {
        return;
    };
    let Expression::Binary {
        operator: BinaryOperator::Equal,
        left,
        right,
        span: comparison_span,
        ..
    } = body
    else {
        return;
    };

    let left = left.unwrap_parens();
    let right = right.unwrap_parens();
    let (element, value) = if is_bare_identifier(left, param) {
        (left, right)
    } else if is_bare_identifier(right, param) {
        (right, left)
    } else {
        return;
    };

    if mentions_identifier(value, param) || !cannot_panic_or_mutate(value, state.store) {
        return;
    }

    if !receiver.get_type().is_slice() {
        return;
    }

    if state
        .facts
        .rejected_binary_spans()
        .contains(comparison_span)
    {
        return;
    }

    if element.get_type() != value.get_type() {
        return;
    }

    let mut diagnostic = diagnostics::lint::manual_contains(span);
    if !lambda_is_annotated(closure)
        && reads_as_method_call(receiver, args)
        && let (Some(receiver_text), Some(value_text)) = (
            expression_text(state.source(), receiver),
            expression_text(state.source(), value),
        )
    {
        let replacement = format!(
            "{}.contains({value_text})",
            as_tight_operand(receiver_text, receiver)
        );
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}
