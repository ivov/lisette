use crate::inspect::lints::span_edit::span_text;
use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Pattern, Span};

use super::helpers::{
    enum_has_multiple_variants, expression_text, unguarded_two_arm_match, unwrap_block,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Loop { body, ty, span, .. } = expression else {
        return;
    };

    if !state.store.unaliased(ty).is_unit() {
        return;
    }

    let Expression::Block { items, .. } = body.as_ref() else {
        return;
    };
    let [item] = items.as_slice() else {
        return;
    };
    let Some((subject, first, second, _)) = unguarded_two_arm_match(item) else {
        return;
    };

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
        span_text(state.source(), pattern_span),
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
