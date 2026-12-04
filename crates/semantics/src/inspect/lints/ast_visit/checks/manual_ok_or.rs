use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, MatchArm, Span};

use super::helpers::{
    contains_jump_or_defer, enum_variant_binding, is_eager_safe, is_none_pattern,
    unguarded_two_arm_match, wrapped_single_arg, wraps_binding,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((subject, first, second, span)) = unguarded_two_arm_match(expression) else {
        return;
    };

    if !state.store.unaliased(&subject.get_type()).is_option()
        || !state.store.unaliased(&expression.get_type()).is_result()
    {
        return;
    }

    let Some(err_value) = err_arg(first, second).or_else(|| err_arg(second, first)) else {
        return;
    };

    let needs_lazy = !is_eager_safe(err_value);
    if needs_lazy && contains_jump_or_defer(err_value) {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state.sink.push(diagnostics::lint::manual_ok_or(
        &match_keyword_span,
        needs_lazy,
    ));
}

fn err_arg<'a>(some_arm: &'a MatchArm, none_arm: &'a MatchArm) -> Option<&'a Expression> {
    let binding = enum_variant_binding(&some_arm.pattern, "Some")?;
    if !wraps_binding(&some_arm.expression, "Ok", binding) {
        return None;
    }
    if !is_none_pattern(&none_arm.pattern) {
        return None;
    }
    wrapped_single_arg(&none_arm.expression, "Err")
}
