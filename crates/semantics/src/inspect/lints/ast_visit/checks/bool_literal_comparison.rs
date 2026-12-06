use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use diagnostics::lint;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::bool_literal;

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
    let is_equal = match operator {
        Equal => true,
        NotEqual => false,
        _ => return,
    };

    let (other, bool_value) = match (bool_literal(left), bool_literal(right)) {
        (Some(value), None) => (right, value),
        (None, Some(value)) => (left, value),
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
        lint::bool_literal_comparison(span, &replacement)
            .fix(Fix::replace_with(*span, replacement)),
    );
}
