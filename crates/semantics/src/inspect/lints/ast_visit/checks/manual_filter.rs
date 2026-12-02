use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Span};

use super::helpers::{
    contains_jump_or_defer, enum_variant_binding, is_bare_identifier, is_catch_all, wraps_binding,
};

pub(crate) fn check_manual_filter(expression: &Expression, state: &FileVisitState) {
    let Expression::Match {
        subject,
        arms,
        span,
        ..
    } = expression
    else {
        return;
    };

    if arms.len() != 2 {
        return;
    }

    let (keep, dismiss) = (&arms[0], &arms[1]);

    let Some(guard) = keep.guard.as_deref() else {
        return;
    };
    if dismiss.has_guard() {
        return;
    }

    let Some(binding) = enum_variant_binding(&keep.pattern, "Some") else {
        return;
    };
    if !wraps_binding(&keep.expression, "Some", binding) {
        return;
    }

    if !is_catch_all(&dismiss.pattern) || !is_bare_identifier(&dismiss.expression, "None") {
        return;
    }

    if !subject.get_type().is_option() || !expression.get_type().is_option() {
        return;
    }

    if contains_jump_or_defer(guard) {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state
        .sink
        .push(diagnostics::lint::manual_filter(&match_keyword_span));
}
