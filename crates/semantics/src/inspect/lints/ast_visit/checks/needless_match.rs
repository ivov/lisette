use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, MatchArm, Span};

use super::helpers::{
    as_tight_operand, enum_variant_binding, expression_text, is_bare_identifier, is_none_pattern,
    wraps_binding,
};

pub(crate) fn check_needless_match(expression: &Expression, state: &FileVisitState) {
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

    let subject_ty = subject.get_type();
    let result_ty = expression.get_type();
    let reconstructs = if subject_ty.is_option() && result_ty.is_option() {
        arms_rebuild_option(&arms[0], &arms[1])
    } else if subject_ty.is_result() && result_ty.is_result() {
        arms_rebuild_result(&arms[0], &arms[1])
    } else {
        return;
    };

    if !reconstructs {
        return;
    }

    if subject_ty != result_ty {
        return;
    }

    let Some(subject_text) = expression_text(state.source(), subject) else {
        return;
    };

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    let replacement = as_tight_operand(subject_text, subject);
    state.sink.push(
        diagnostics::lint::needless_match(&match_keyword_span, subject_text).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        )),
    );
}

fn arms_rebuild_option(first_arm: &MatchArm, second_arm: &MatchArm) -> bool {
    let pair = |some_arm: &MatchArm, none_arm: &MatchArm| {
        rewraps_own_binding(some_arm, "Some")
            && is_none_pattern(&none_arm.pattern)
            && is_bare_identifier(&none_arm.expression, "None")
    };
    pair(first_arm, second_arm) || pair(second_arm, first_arm)
}

fn arms_rebuild_result(first_arm: &MatchArm, second_arm: &MatchArm) -> bool {
    let pair = |ok_arm: &MatchArm, err_arm: &MatchArm| {
        rewraps_own_binding(ok_arm, "Ok") && rewraps_own_binding(err_arm, "Err")
    };
    pair(first_arm, second_arm) || pair(second_arm, first_arm)
}

fn rewraps_own_binding(arm: &MatchArm, variant: &str) -> bool {
    enum_variant_binding(&arm.pattern, variant)
        .is_some_and(|binding| wraps_binding(&arm.expression, variant, binding))
}
