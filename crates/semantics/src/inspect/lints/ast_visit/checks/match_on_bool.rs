use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Literal, Pattern, Span};

use super::helpers::expressions_equivalent;

pub(crate) fn check_match_on_bool(expression: &Expression, state: &FileVisitState) {
    let Expression::Match { arms, span, .. } = expression else {
        return;
    };

    let [first, second] = arms.as_slice() else {
        return;
    };

    if first.has_guard() || second.has_guard() {
        return;
    }

    let (Some(first_bool), Some(second_bool)) =
        (bool_pattern(&first.pattern), bool_pattern(&second.pattern))
    else {
        return;
    };

    if first_bool == second_bool {
        return;
    }

    if expressions_equivalent(&first.expression, &second.expression) {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state
        .sink
        .push(diagnostics::lint::match_on_bool(&match_keyword_span));
}

fn bool_pattern(pattern: &Pattern) -> Option<bool> {
    match pattern {
        Pattern::Literal {
            literal: Literal::Boolean(value),
            ..
        } => Some(*value),
        _ => None,
    }
}
