use super::helpers::{expression_text, is_zero_literal, method_call};
use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

pub(crate) fn check_replace_count_zero(expression: &Expression, state: &FileVisitState) {
    let Some((namespace, [subject, old, new, count], span)) = method_call(expression, "Replace")
    else {
        return;
    };

    if !is_zero_literal(count.unwrap_parens()) {
        return;
    }

    if namespace.get_type().as_import_namespace() != Some("go:strings") {
        return;
    }

    let (Some(namespace_text), Some(subject_text), Some(old_text), Some(new_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), subject),
        expression_text(state.source(), old),
        expression_text(state.source(), new),
    ) else {
        return;
    };

    state.sink.push(diagnostics::lint::replace_count_zero(
        span,
        namespace_text,
        subject_text,
        old_text,
        new_text,
    ));
}
