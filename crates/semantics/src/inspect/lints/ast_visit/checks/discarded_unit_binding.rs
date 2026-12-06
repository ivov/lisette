use crate::inspect::lints::span_edit::statement_deletion;
use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, LetMode, Pattern, Span};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Let {
        binding,
        value,
        mode: LetMode::Plain,
        span,
        ..
    } = expression
    else {
        return;
    };

    if binding.annotation.is_some() {
        return;
    }

    if !matches!(binding.pattern, Pattern::WildCard { .. }) {
        return;
    }

    if !value.get_type().is_unit() {
        return;
    }

    let (fix_message, edit) = match value.as_ref() {
        Expression::Unit { .. } => (
            "Remove the discard",
            Edit::deletion(statement_deletion(state.source(), *span)),
        ),
        _ => {
            let value_span = value.get_span();
            let prefix = Span::new(
                span.file_id,
                span.byte_offset,
                value_span.byte_offset - span.byte_offset,
            );
            (
                "Remove the discard and keep the expression as a statement",
                Edit::deletion(prefix),
            )
        }
    };

    state
        .sink
        .push(lint::discarded_unit_binding(span).fix(Fix::new(fix_message, edit)));
}
