use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, MatchArm, Pattern, Span};
use syntax::types::unqualified_name;

use super::helpers::{enum_variant_binding, is_bare_identifier, wraps_binding};

pub(crate) fn check_manual_ok_err(expression: &Expression, state: &FileVisitState) {
    let Expression::Match {
        subject,
        arms,
        span,
        ..
    } = expression
    else {
        return;
    };

    if arms.len() != 2 || arms.iter().any(MatchArm::has_guard) {
        return;
    }

    if !subject.get_type().is_result() || !expression.get_type().is_option() {
        return;
    }

    let method = if arms_keep_and_discard(&arms[0], &arms[1], "Ok", "Err") {
        "ok"
    } else if arms_keep_and_discard(&arms[0], &arms[1], "Err", "Ok") {
        "err"
    } else {
        return;
    };

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state.sink.push(diagnostics::lint::manual_ok_err(
        &match_keyword_span,
        method,
    ));
}

fn arms_keep_and_discard(
    first: &MatchArm,
    second: &MatchArm,
    kept_variant: &str,
    discarded_variant: &str,
) -> bool {
    (keeps(first, kept_variant) && discards(second, discarded_variant))
        || (keeps(second, kept_variant) && discards(first, discarded_variant))
}

fn keeps(arm: &MatchArm, variant: &str) -> bool {
    enum_variant_binding(&arm.pattern, variant)
        .is_some_and(|binding| wraps_binding(&arm.expression, "Some", binding))
}

fn discards(arm: &MatchArm, variant: &str) -> bool {
    matches!(&arm.pattern, Pattern::EnumVariant { identifier, .. }
        if unqualified_name(identifier) == variant)
        && is_bare_identifier(&arm.expression, "None")
}
