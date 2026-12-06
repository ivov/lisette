use crate::inspect::lints::span_edit::span_text;
use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, FormatStringPart, Literal};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Literal {
        literal: Literal::FormatString(parts),
        span,
        ..
    } = expression
    else {
        return;
    };

    let has_interpolation = parts
        .iter()
        .any(|p| matches!(p, FormatStringPart::Expression(_)));

    if has_interpolation {
        return;
    }

    let mut diagnostic = lint::uninterpolated_fstring(span);

    if let Some(literal_text) = span_text(state.source(), *span)
        && let Some(without_prefix) = literal_text.strip_prefix('f')
    {
        let replacement = without_prefix.replace("{{", "{").replace("}}", "}");
        diagnostic = diagnostic.fix(Fix::new(
            "Convert to a regular string",
            Edit::replacement(*span, replacement),
        ));
    }

    state.sink.push(diagnostic);
}
