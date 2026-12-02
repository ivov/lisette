use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::bool_literal;

pub(crate) fn check_bool_literal_comparison(expression: &Expression, state: &FileVisitState) {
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
    let is_equal = match operator {
        Equal => true,
        NotEqual => false,
        _ => return,
    };

    let (other, bool_value) = match (
        bool_literal(left.unwrap_parens()),
        bool_literal(right.unwrap_parens()),
    ) {
        (Some(value), None) => (right.unwrap_parens(), value),
        (None, Some(value)) => (left.unwrap_parens(), value),
        _ => return,
    };

    let Some(other_text) = other.as_dotted_path() else {
        return;
    };

    let needs_negation = bool_value != is_equal;
    let replacement = if needs_negation {
        format!("!{other_text}")
    } else {
        other_text
    };

    state.sink.push(
        diagnostics::lint::bool_literal_comparison(span, &replacement).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement.clone()),
        )),
    );
}
