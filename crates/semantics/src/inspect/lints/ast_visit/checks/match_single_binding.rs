use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Pattern, Span};

pub(crate) fn check_match_single_binding(expression: &Expression, state: &FileVisitState) {
    let Expression::Match { arms, span, .. } = expression else {
        return;
    };

    let [arm] = arms.as_slice() else {
        return;
    };

    if arm.has_guard() {
        return;
    }

    let Pattern::Identifier { identifier, .. } = &arm.pattern else {
        return;
    };

    let match_keyword_span = Span::new(span.file_id, span.byte_offset, 5);
    state.sink.push(diagnostics::lint::match_single_binding(
        &match_keyword_span,
        identifier,
    ));
}
