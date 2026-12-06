use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::{Expression, MatchArm, Pattern, Span};
use syntax::types::unqualified_name;

use super::helpers::{
    enum_variant_binding, is_bare_identifier, unguarded_two_arm_match, wraps_binding,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((subject, first, second, span)) = unguarded_two_arm_match(expression) else {
        return;
    };

    if !subject.get_type().is_result() || !expression.get_type().is_option() {
        return;
    }

    let method = if arms_keep_and_discard(first, second, "Ok", "Err") {
        "ok"
    } else if arms_keep_and_discard(first, second, "Err", "Ok") {
        "err"
    } else {
        return;
    };

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state
        .sink
        .push(lint::manual_ok_err(&match_keyword_span, method));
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
