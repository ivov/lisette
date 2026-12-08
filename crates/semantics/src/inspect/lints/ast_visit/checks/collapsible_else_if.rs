use crate::inspect::lints::span_edit::span_text;
use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Span};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::If {
        consequence,
        alternative,
        ..
    } = expression
    else {
        return;
    };

    if consequence.diverges().is_some() {
        return;
    }

    let Some(alternative) = alternative.as_deref() else {
        return;
    };
    let Expression::Block { items, .. } = alternative else {
        return;
    };
    let [
        Expression::If {
            span: inner_span, ..
        },
    ] = items.as_slice()
    else {
        return;
    };

    let inner_if_keyword_span = Span::new(inner_span.file_id, inner_span.byte_offset, 2);
    let mut diagnostic = lint::collapsible_else_if(&inner_if_keyword_span);
    if let Some(inner_text) = span_text(state.source(), *inner_span) {
        diagnostic = diagnostic.fix(Fix::new(
            "Collapse into `else if`",
            Edit::replacement(alternative.get_span(), inner_text.to_string()),
        ));
    }
    state.sink.push(diagnostic);
}
