use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, MatchArm, Pattern, Span};

use super::helpers::{enum_has_multiple_variants, expression_text, unwrap_block};

pub(crate) fn check_while_let_loop(expression: &Expression, state: &FileVisitState) {
    let Expression::Loop { body, ty, span, .. } = expression else {
        return;
    };

    if !ty.is_unit() {
        return;
    }

    let Expression::Block { items, .. } = body.as_ref() else {
        return;
    };
    let [Expression::Match { subject, arms, .. }] = items.as_slice() else {
        return;
    };

    if arms.len() != 2 || arms.iter().any(MatchArm::has_guard) {
        return;
    }
    let (first, second) = (&arms[0], &arms[1]);

    if !matches!(second.pattern, Pattern::WildCard { .. })
        || !matches!(
            unwrap_block(&second.expression),
            Expression::Break { value: None, .. }
        )
    {
        return;
    }

    if !matches!(first.pattern, Pattern::EnumVariant { .. })
        || !enum_has_multiple_variants(&subject.get_type(), state.store)
    {
        return;
    }

    let pattern_span = first.pattern.get_span();
    let (Some(pattern_text), Some(subject_text)) = (
        state
            .source()
            .get(pattern_span.byte_offset as usize..pattern_span.end() as usize),
        expression_text(state.source(), subject),
    ) else {
        return;
    };

    let loop_keyword = Span::new(span.file_id, span.byte_offset, 4);
    state.sink.push(diagnostics::lint::while_let_loop(
        &loop_keyword,
        pattern_text,
        subject_text,
    ));
}
