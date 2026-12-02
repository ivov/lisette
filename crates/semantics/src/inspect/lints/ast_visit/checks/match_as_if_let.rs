use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::{Expression, MatchArm, Pattern, Span};
use syntax::types::{Type, unqualified_name};

use crate::inspect::is_trivial_expression;
use crate::model::store::Store;

use super::helpers::is_catch_all;

pub(crate) fn check_match_as_if_let(expression: &Expression, state: &FileVisitState) {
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

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    if state.is_claimed(ClaimKind::CollapsibleMatch, &match_keyword_span) {
        return;
    }

    let (first, second) = (&arms[0], &arms[1]);

    if first.has_guard() || second.has_guard() {
        return;
    }

    let (matched_arm, fallback_arm) = if is_matched_arm(first) && is_trailing_fallback(second) {
        (first, second)
    } else if is_matched_arm(second) && is_leading_fallback(first, second) {
        (second, first)
    } else {
        return;
    };

    if !is_catch_all(&fallback_arm.pattern)
        && enum_has_more_than_two_variants(&subject.get_type(), state.store)
    {
        return;
    }

    let pattern_span = matched_arm.pattern.get_span();
    let Some(pattern_text) = state
        .source()
        .get(pattern_span.byte_offset as usize..pattern_span.end() as usize)
    else {
        return;
    };

    state.sink.push(diagnostics::lint::match_as_if_let(
        &match_keyword_span,
        pattern_text,
    ));
}

fn is_matched_arm(arm: &MatchArm) -> bool {
    matches!(&arm.pattern, Pattern::EnumVariant { .. }) && !is_trivial_expression(&arm.expression)
}

fn is_trailing_fallback(arm: &MatchArm) -> bool {
    let can_fall_back =
        is_catch_all(&arm.pattern) || matches!(&arm.pattern, Pattern::EnumVariant { .. });
    can_fall_back && is_trivial_expression(&arm.expression)
}

fn is_leading_fallback(fallback_arm: &MatchArm, matched_arm: &MatchArm) -> bool {
    if !is_trivial_expression(&fallback_arm.expression) {
        return false;
    }
    match (
        variant_name(&fallback_arm.pattern),
        variant_name(&matched_arm.pattern),
    ) {
        (Some(dismissed), Some(kept)) => dismissed != kept,
        _ => false,
    }
}

fn variant_name(pattern: &Pattern) -> Option<&str> {
    match pattern {
        Pattern::EnumVariant { identifier, .. } => Some(unqualified_name(identifier)),
        _ => None,
    }
}

fn enum_has_more_than_two_variants(subject_ty: &Type, store: &Store) -> bool {
    let Type::Nominal { id, .. } = subject_ty.strip_refs() else {
        return false;
    };
    store
        .variants_of(&id)
        .is_some_and(|variants| variants.len() > 2)
}
