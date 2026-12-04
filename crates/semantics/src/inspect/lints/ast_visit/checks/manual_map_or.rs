use crate::inspect::walk::{FileVisitState, walk_ast};
use crate::model::store::Store;
use syntax::ast::{Expression, MatchArm, Pattern, RestPattern, Span};

use super::helpers::{
    contains_jump_or_defer, enum_variant_binding, failure_default, is_eager_safe,
    success_and_failure_variants, unguarded_two_arm_match, unwrap_block,
};
use std::slice;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((subject, first, second, span)) = unguarded_two_arm_match(expression) else {
        return;
    };

    let result_ty = state.store.unaliased(&expression.get_type());
    if result_ty.is_unit() || result_ty.is_option() || result_ty.is_result() {
        return;
    }
    let Some((success_variant, failure_variant)) =
        success_and_failure_variants(state.store, &subject.get_type())
    else {
        return;
    };

    let (success_arm, default) = if is_mapped_success_arm(first, success_variant) {
        (first, failure_default(second, failure_variant))
    } else if is_mapped_success_arm(second, success_variant) {
        (second, failure_default(first, failure_variant))
    } else {
        return;
    };

    let Some(default) = default else {
        return;
    };

    if produces_no_value(state.store, &success_arm.expression)
        || produces_no_value(state.store, default)
    {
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

fn produces_no_value(store: &Store, expression: &Expression) -> bool {
    let ty = expression.get_type();
    store.unaliased(&ty).is_unit() || ty.is_ignored()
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
