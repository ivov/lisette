use crate::inspect::walk::{FileVisitState, walk_ast};
use syntax::ast::{Expression, MatchArm, Pattern, RestPattern, Span};
use syntax::types::unqualified_name;

use super::helpers::{contains_jump_or_defer, enum_variant_binding, is_eager_safe, unwrap_block};
use std::slice;

pub(crate) fn check_manual_map_or(expression: &Expression, state: &FileVisitState) {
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
    if result_ty.is_unit() || result_ty.is_option() || result_ty.is_result() {
        return;
    }
    let (success_variant, failure_variant) = if subject_ty.is_option() {
        ("Some", "None")
    } else if subject_ty.is_result() {
        ("Ok", "Err")
    } else {
        return;
    };

    let (success_arm, default) = if is_mapped_success_arm(&arms[0], success_variant) {
        (&arms[0], failure_default(&arms[1], failure_variant))
    } else if is_mapped_success_arm(&arms[1], success_variant) {
        (&arms[1], failure_default(&arms[0], failure_variant))
    } else {
        return;
    };
    let Some(default) = default else {
        return;
    };

    if produces_no_value(&success_arm.expression) || produces_no_value(default) {
        return;
    }

    if default.diverges().is_some() {
        return;
    }
    let needs_lazy_default = !is_eager_safe(default);
    if needs_lazy_default && contains_jump_or_defer(default) {
        return;
    }

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state.sink.push(diagnostics::lint::manual_map_or(
        &match_keyword_span,
        needs_lazy_default,
    ));
}

fn produces_no_value(expression: &Expression) -> bool {
    let ty = expression.get_type();
    ty.is_unit() || ty.is_ignored()
}

fn is_mapped_success_arm(arm: &MatchArm, success_variant: &str) -> bool {
    let Some(binding) = enum_variant_binding(&arm.pattern, success_variant) else {
        return false;
    };
    let mapped = unwrap_block(&arm.expression);
    if matches!(mapped, Expression::Identifier { value, .. } if value.as_str() == binding) {
        return false;
    }
    maps_binding(mapped, binding) && !contains_jump_or_defer(mapped)
}

fn failure_default<'a>(arm: &'a MatchArm, failure_variant: &str) -> Option<&'a Expression> {
    let Pattern::EnumVariant {
        identifier, fields, ..
    } = &arm.pattern
    else {
        return None;
    };
    if unqualified_name(identifier) != failure_variant {
        return None;
    }
    if !fields
        .iter()
        .all(|field| matches!(field, Pattern::WildCard { .. }))
    {
        return None;
    }
    Some(arm.expression.unwrap_parens())
}

fn maps_binding(body: &Expression, binding: &str) -> bool {
    let mut referenced = false;
    let mut shadowed = false;
    walk_ast(
        slice::from_ref(body),
        &mut |node, _| {
            if matches!(node, Expression::Identifier { value, .. } if value.as_str() == binding) {
                referenced = true;
            }
        },
        &mut |pattern, _| {
            shadowed |= pattern_binds(pattern, binding);
        },
    );
    referenced && !shadowed
}

fn pattern_binds(pattern: &Pattern, name: &str) -> bool {
    match pattern {
        Pattern::Identifier { identifier, .. } => identifier.as_str() == name,
        Pattern::AsBinding { name: bound, .. } => bound.as_str() == name,
        Pattern::Slice {
            rest: RestPattern::Bind { name: bound, .. },
            ..
        } => bound.as_str() == name,
        _ => false,
    }
}
