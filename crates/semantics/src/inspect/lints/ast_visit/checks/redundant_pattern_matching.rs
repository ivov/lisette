use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use syntax::ast::{Expression, MatchArm, Pattern, Span};
use syntax::types::unqualified_name;

use super::helpers::{as_tight_operand, bool_literal, expression_text, two_arm_match};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((subject, first, second, span)) = two_arm_match(expression) else {
        return;
    };

    let subject_ty = state.store.unaliased(&subject.get_type());
    let is_option = subject_ty.is_option();
    let is_result = subject_ty.is_result();
    if !is_option && !is_result {
        return;
    }

    let (Some((first_variant, first_bool)), Some((second_variant, second_bool))) =
        (arm_variant_bool(first), arm_variant_bool(second))
    else {
        return;
    };

    if first_bool == second_bool {
        return;
    }

    let (true_variant, false_variant) = if first_bool {
        (first_variant, second_variant)
    } else {
        (second_variant, first_variant)
    };

    let predicate = match (is_option, true_variant, false_variant) {
        (true, "Some", "None") => "is_some",
        (true, "None", "Some") => "is_none",
        (false, "Ok", "Err") => "is_ok",
        (false, "Err", "Ok") => "is_err",
        _ => return,
    };

    if !state.store.unaliased(&expression.get_type()).is_boolean() {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    let mut diagnostic =
        diagnostics::lint::redundant_pattern_matching(&match_keyword_span, predicate);
    if let Some(subject_text) = expression_text(state.source(), subject) {
        let replacement = format!("{}.{predicate}()", as_tight_operand(subject_text, subject));
        diagnostic = diagnostic.with_fix(Fix::replace_with(*span, replacement));
    }
    state.sink.push(diagnostic);
}

fn arm_variant_bool(arm: &MatchArm) -> Option<(&str, bool)> {
    if arm.has_guard() {
        return None;
    }
    let Pattern::EnumVariant {
        identifier, fields, ..
    } = &arm.pattern
    else {
        return None;
    };
    if !fields
        .iter()
        .all(|field| matches!(field, Pattern::WildCard { .. }))
    {
        return None;
    }
    let value = bool_literal(arm.expression.unwrap_parens())?;
    Some((unqualified_name(identifier), value))
}
