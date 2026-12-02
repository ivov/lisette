use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Literal, Pattern, Span};
use syntax::lex::interpolation_holes;

pub(crate) fn check_unnecessary_raw_string_expression(
    expression: &Expression,
    state: &FileVisitState,
) {
    let Expression::Literal {
        literal: Literal::String { value, raw: true },
        span,
        ..
    } = expression
    else {
        return;
    };
    if !value.contains('\\') && interpolation_holes(value).is_none() {
        state.sink.push(
            diagnostics::lint::unnecessary_raw_string(span).with_fix(Fix::new(
                "Remove the `r` prefix",
                Edit::deletion(Span::new(span.file_id, span.byte_offset, 1)),
            )),
        );
    }
}

pub(crate) fn check_unnecessary_raw_string_pattern(pattern: &Pattern, state: &FileVisitState) {
    let Pattern::Literal {
        literal: Literal::String { value, raw: true },
        span,
        ..
    } = pattern
    else {
        return;
    };
    if !value.contains('\\') {
        state.sink.push(
            diagnostics::lint::unnecessary_raw_string(span).with_fix(Fix::new(
                "Remove the `r` prefix",
                Edit::deletion(Span::new(span.file_id, span.byte_offset, 1)),
            )),
        );
    }
}
