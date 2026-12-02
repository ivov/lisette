use crate::inspect::walk::FileVisitState;
use crate::task::TypeEnv;
use crate::types::comparability::not_comparable_reason;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Pattern, Span};

use super::helpers::{enum_has_multiple_variants, expression_text, replacement_drops_comment};

pub(crate) fn check_equatable_if_let(expression: &Expression, state: &FileVisitState) {
    let Expression::IfLet {
        pattern,
        scrutinee,
        span,
        ..
    } = expression
    else {
        return;
    };

    if !is_qualified_unit_variant_pattern(pattern) {
        return;
    }

    if !matches!(
        scrutinee.unwrap_parens(),
        Expression::Identifier { .. } | Expression::DotAccess { .. }
    ) {
        return;
    }

    let subject_ty = state.store.unaliased(&scrutinee.get_type()).into_type();

    let pattern_ty = pattern
        .get_type()
        .map(|ty| state.store.unaliased(&ty).into_type());
    if pattern_ty.as_ref() != Some(&subject_ty) {
        return;
    }

    if !enum_has_multiple_variants(&subject_ty, state.store) {
        return;
    }

    if not_comparable_reason(&TypeEnv::default(), state.store, &subject_ty).is_some() {
        return;
    }

    let pattern_span = pattern.get_span();
    let (Some(pattern_text), Some(subject_text)) = (
        state
            .source()
            .get(pattern_span.byte_offset as usize..pattern_span.end() as usize),
        expression_text(state.source(), scrutinee),
    ) else {
        return;
    };

    let if_keyword_span = Span::new(span.file_id, span.byte_offset, 2);
    let condition_span = Span::new(
        span.file_id,
        span.byte_offset,
        scrutinee.get_span().end() - span.byte_offset,
    );
    let replacement = format!("if {subject_text} == {pattern_text}");
    let mut diagnostic =
        diagnostics::lint::equatable_if_let(&if_keyword_span, pattern_text, subject_text);
    if !replacement_drops_comment(state.source(), condition_span, &replacement) {
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(condition_span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}

fn is_qualified_unit_variant_pattern(pattern: &Pattern) -> bool {
    matches!(pattern, Pattern::EnumVariant { identifier, fields, rest, .. }
        if !*rest && fields.is_empty() && identifier.contains('.'))
}
