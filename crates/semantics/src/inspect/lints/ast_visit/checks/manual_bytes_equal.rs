use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{expression_text, is_zero_literal, method_call};

pub(crate) fn check_manual_bytes_equal(expression: &Expression, state: &FileVisitState) {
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

    let negated = match operator {
        BinaryOperator::Equal => false,
        BinaryOperator::NotEqual => true,
        _ => return,
    };

    let (namespace, left_arg, right_arg) = match (
        bytes_compare(left.unwrap_parens()),
        bytes_compare(right.unwrap_parens()),
    ) {
        (Some(call), None) if is_zero_literal(right.unwrap_parens()) => call,
        (None, Some(call)) if is_zero_literal(left.unwrap_parens()) => call,
        _ => return,
    };

    let (Some(namespace_text), Some(left_text), Some(right_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), left_arg),
        expression_text(state.source(), right_arg),
    ) else {
        return;
    };

    let prefix = if negated { "!" } else { "" };
    let replacement = format!("{prefix}{namespace_text}.Equal({left_text}, {right_text})");

    state.sink.push(
        diagnostics::lint::manual_bytes_equal(span, negated, namespace_text, left_text, right_text)
            .with_fix(Fix::new(
                format!("Replace with `{replacement}`"),
                Edit::replacement(*span, replacement.clone()),
            )),
    );
}

fn bytes_compare(expression: &Expression) -> Option<(&Expression, &Expression, &Expression)> {
    let (namespace, [left_arg, right_arg], _) = method_call(expression, "Compare")? else {
        return None;
    };

    if namespace.get_type().as_import_namespace() != Some("go:bytes") {
        return None;
    }

    Some((namespace, left_arg, right_arg))
}
