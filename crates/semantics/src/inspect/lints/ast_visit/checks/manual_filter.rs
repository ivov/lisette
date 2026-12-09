use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::{Expression, Span};
use syntax::resolution::prelude_variant;

use super::helpers::{
    contains_jump_or_defer, enum_variant_binding, is_catch_all, two_arm_match, wraps_binding,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((subject, keep, dismiss, span)) = two_arm_match(expression) else {
        return;
    };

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

    if !is_catch_all(&dismiss.pattern) || prelude_variant(&dismiss.expression) != Some("None") {
        return;
    }

    if !subject.get_type().is_option() || !expression.get_type().is_option() {
        return;
    }

    if contains_jump_or_defer(guard) {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state.sink.push(lint::manual_filter(&match_keyword_span));
}
