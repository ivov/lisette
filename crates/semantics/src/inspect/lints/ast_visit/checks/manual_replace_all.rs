use super::helpers::{expression_text, is_one_literal, method_call};
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, UnaryOperator};

pub(crate) fn check_manual_replace_all(expression: &Expression, state: &FileVisitState) {
    let Some((namespace, [input, old, new, count], span)) = method_call(expression, "Replace")
    else {
        return;
    };

    if !is_negative_one(count.unwrap_parens()) {
        return;
    }

    if namespace.get_type().as_import_namespace() != Some("go:strings") {
        return;
    }

    let (Some(namespace_text), Some(input_text), Some(old_text), Some(new_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), input),
        expression_text(state.source(), old),
        expression_text(state.source(), new),
    ) else {
        return;
    };

    let replacement = format!("{namespace_text}.ReplaceAll({input_text}, {old_text}, {new_text})");

    state.sink.push(
        diagnostics::lint::manual_replace_all(span, namespace_text, input_text, old_text, new_text)
            .with_fix(Fix::new(
                format!("Replace with `{replacement}`"),
                Edit::replacement(*span, replacement.clone()),
            )),
    );
}

fn is_negative_one(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression: inner,
            ..
        } if is_one_literal(inner.unwrap_parens())
    )
}
