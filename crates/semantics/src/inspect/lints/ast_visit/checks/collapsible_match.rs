use crate::inspect::walk::{ClaimKind, FileVisitState};
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, MatchArm, Pattern, Span};

use super::helpers::{
    expression_text, expressions_equivalent, is_bare_identifier, is_catch_all, mentions_identifier,
    replacement_drops_comment, unwrap_block,
};

struct TwoArm<'a> {
    subject: &'a Expression,
    matched_pattern: &'a Pattern,
    matched_body: &'a Expression,
    fallback_is_wildcard: bool,
    fallback_body: Option<&'a Expression>,
    keyword_len: u32,
    span: Span,
}

fn as_two_arm(expression: &Expression) -> Option<TwoArm<'_>> {
    match expression {
        Expression::Match {
            subject,
            arms,
            span,
            ..
        } => {
            if arms.len() != 2 || arms.iter().any(MatchArm::has_guard) {
                return None;
            }
            Some(TwoArm {
                subject: subject.as_ref(),
                matched_pattern: &arms[0].pattern,
                matched_body: arms[0].expression.as_ref(),
                fallback_is_wildcard: matches!(arms[1].pattern, Pattern::WildCard { .. }),
                fallback_body: Some(arms[1].expression.as_ref()),
                keyword_len: 5,
                span: *span,
            })
        }
        Expression::IfLet {
            scrutinee,
            pattern,
            consequence,
            alternative,
            span,
            ..
        } => Some(TwoArm {
            subject: scrutinee.as_ref(),
            matched_pattern: pattern,
            matched_body: consequence.as_ref(),
            fallback_is_wildcard: true,
            fallback_body: alternative.expression(),
            keyword_len: 2,
            span: *span,
        }),
        _ => None,
    }
}

pub(crate) fn check_collapsible_match(expression: &Expression, state: &mut FileVisitState) {
    let Some(outer) = as_two_arm(expression) else {
        return;
    };

    if !outer.fallback_is_wildcard {
        return;
    }
    let Some(binding) = single_field_binding_name(outer.matched_pattern) else {
        return;
    };

    let Some(inner) = as_two_arm(unwrap_block(outer.matched_body)) else {
        return;
    };

    if !is_bare_identifier(inner.subject, binding) {
        return;
    }

    if !inner.fallback_is_wildcard || is_catch_all(inner.matched_pattern) {
        return;
    }

    if !fallbacks_equivalent(
        outer.fallback_body.map(unwrap_block),
        inner.fallback_body.map(unwrap_block),
    ) {
        return;
    }

    if mentions_identifier(inner.matched_body, binding)
        || inner
            .fallback_body
            .is_some_and(|expression| mentions_identifier(expression, binding))
    {
        return;
    }

    state.claim(
        ClaimKind::CollapsibleMatch,
        Span::new(
            outer.span.file_id,
            outer.span.byte_offset,
            outer.keyword_len,
        ),
    );
    state.claim(
        ClaimKind::CollapsibleMatch,
        Span::new(
            inner.span.file_id,
            inner.span.byte_offset,
            inner.keyword_len,
        ),
    );

    let inner_keyword_span = Span::new(
        inner.span.file_id,
        inner.span.byte_offset,
        inner.keyword_len,
    );
    let mut diagnostic = diagnostics::lint::collapsible_match(&inner_keyword_span);
    if matches!(expression, Expression::Match { .. })
        && let Some(fix) = merge_fix(state.source(), &outer, &inner)
    {
        diagnostic = diagnostic.with_fix(fix);
    }
    state.sink.push(diagnostic);
}

fn merge_fix(source: &str, outer: &TwoArm, inner: &TwoArm) -> Option<Fix> {
    let Pattern::EnumVariant { fields, .. } = outer.matched_pattern else {
        return None;
    };
    let [binding] = fields.as_slice() else {
        return None;
    };

    let outer_pattern_span = outer.matched_pattern.get_span();
    let binding_span = binding.get_span();
    let inner_pattern_span = inner.matched_pattern.get_span();
    let inner_pattern_text =
        source.get(inner_pattern_span.byte_offset as usize..inner_pattern_span.end() as usize)?;
    let before =
        source.get(outer_pattern_span.byte_offset as usize..binding_span.byte_offset as usize)?;
    let after = source.get(binding_span.end() as usize..outer_pattern_span.end() as usize)?;
    let merged_pattern = format!("{before}{inner_pattern_text}{after}");

    let inner_body = expression_text(source, inner.matched_body)?;
    let arm = format!("{merged_pattern} => {inner_body}");

    let arm_span = Span::new(
        outer_pattern_span.file_id,
        outer_pattern_span.byte_offset,
        outer.matched_body.get_span().end() - outer_pattern_span.byte_offset,
    );
    if replacement_drops_comment(source, arm_span, &arm) {
        return None;
    }
    Some(Fix::new(
        "Merge the inner pattern into the outer arm",
        Edit::replacement(arm_span, arm),
    ))
}

fn single_field_binding_name(pattern: &Pattern) -> Option<&str> {
    let Pattern::EnumVariant { fields, rest, .. } = pattern else {
        return None;
    };
    if *rest || fields.len() != 1 {
        return None;
    }
    let Pattern::Identifier { identifier, .. } = &fields[0] else {
        return None;
    };
    Some(identifier.as_str())
}

fn fallbacks_equivalent(outer: Option<&Expression>, inner: Option<&Expression>) -> bool {
    match (outer, inner) {
        (None, None) => true,
        (Some(Expression::Unit { .. }), Some(Expression::Unit { .. })) => true,
        (Some(outer), Some(inner)) => match (outer, inner) {
            (Expression::Continue { .. }, Expression::Continue { .. }) => true,
            (Expression::Break { value: outer, .. }, Expression::Break { value: inner, .. }) => {
                match (outer, inner) {
                    (None, None) => true,
                    (Some(outer), Some(inner)) => {
                        fallbacks_equivalent(Some(unwrap_block(outer)), Some(unwrap_block(inner)))
                    }
                    _ => false,
                }
            }
            (
                Expression::Return {
                    expression: outer, ..
                },
                Expression::Return {
                    expression: inner, ..
                },
            )
            | (
                Expression::Propagate {
                    expression: outer, ..
                },
                Expression::Propagate {
                    expression: inner, ..
                },
            ) => fallbacks_equivalent(Some(unwrap_block(outer)), Some(unwrap_block(inner))),
            _ => expressions_equivalent(outer, inner),
        },
        _ => false,
    }
}
