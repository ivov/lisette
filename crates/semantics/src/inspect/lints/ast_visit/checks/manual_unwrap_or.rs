use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, MatchArm, Pattern, Span};
use syntax::types::unqualified_name;

use super::helpers::{
    contains_jump_or_defer, failure_default, is_eager_safe, success_and_failure_variants,
    two_arm_match,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((subject, first, second, span)) = two_arm_match(expression) else {
        return;
    };

    let Some((success_variant, failure_variant)) =
        success_and_failure_variants(state.store, &subject.get_type())
    else {
        return;
    };

    let default = if is_success_arm(first, success_variant) {
        failure_default(second, failure_variant)
    } else if is_success_arm(second, success_variant) {
        failure_default(first, failure_variant)
    } else {
        return;
    };

    let Some(default) = default else {
        return;
    };

    if default.diverges().is_some() {
        return;
    }

    let needs_lazy_default = !is_eager_safe(default);
    if needs_lazy_default && contains_jump_or_defer(default) {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state.sink.push(diagnostics::lint::manual_unwrap_or(
        &match_keyword_span,
        needs_lazy_default,
    ));
}

fn unguarded_variant_fields<'a>(arm: &'a MatchArm, variant: &str) -> Option<&'a [Pattern]> {
    if arm.has_guard() {
        return None;
    }
    let Pattern::EnumVariant {
        identifier, fields, ..
    } = &arm.pattern
    else {
        return None;
    };
    if unqualified_name(identifier) != variant {
        return None;
    }
    Some(fields)
}

fn is_success_arm(arm: &MatchArm, success_variant: &str) -> bool {
    let Some(fields) = unguarded_variant_fields(arm, success_variant) else {
        return false;
    };
    let [
        Pattern::Identifier {
            identifier: bound, ..
        },
    ] = fields
    else {
        return false;
    };
    let Expression::Identifier { value, .. } = arm.expression.unwrap_parens() else {
        return false;
    };
    value == bound
}
