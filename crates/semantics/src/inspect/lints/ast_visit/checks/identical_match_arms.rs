use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Span};

use syntax::ast::collect_pattern_bindings;

use super::helpers::{cannot_panic_or_mutate, expressions_equivalent, is_empty_block};

pub(crate) fn check_identical_match_arms(expression: &Expression, state: &FileVisitState) {
    let Expression::Match {
        subject,
        arms,
        span,
        ..
    } = expression
    else {
        return;
    };

    if arms.len() < 2 {
        return;
    }

    if !cannot_panic_or_mutate(subject, state.store) {
        return;
    }

    if arms
        .iter()
        .any(|arm| arm.has_guard() || !collect_pattern_bindings(&arm.pattern).is_empty())
    {
        return;
    }

    let first = &arms[0].expression;

    if is_empty_block(first) {
        return;
    }

    if !arms[1..]
        .iter()
        .all(|arm| expressions_equivalent(first, &arm.expression))
    {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state
        .sink
        .push(diagnostics::lint::identical_match_arms(&match_keyword_span));
}
