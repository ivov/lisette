use super::helpers::{as_tight_operand, expression_text, method_call};
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Literal};

pub(crate) fn check_redundant_sprintf(expression: &Expression, state: &FileVisitState) {
    let Some((namespace, [format, value], span)) = method_call(expression, "Sprintf") else {
        return;
    };

    let Expression::Literal {
        literal: Literal::String {
            value: format_value,
            ..
        },
        ..
    } = format.unwrap_parens()
    else {
        return;
    };

    if format_value != "%s" {
        return;
    }

    if namespace.get_type().as_import_namespace() != Some("go:fmt") {
        return;
    }

    if !value.get_type().is_string() {
        return;
    }

    let (Some(namespace_text), Some(value_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), value),
    ) else {
        return;
    };

    let replacement = as_tight_operand(value_text, value);
    state.sink.push(
        diagnostics::lint::redundant_sprintf(span, namespace_text, value_text).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        )),
    );
}
