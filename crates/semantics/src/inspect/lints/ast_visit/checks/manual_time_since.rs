use super::helpers::{expression_text, is_side_effect_free, method_call, time_now_namespace};
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

pub(crate) fn check_manual_time_since(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, [arg], span)) = method_call(expression, "Sub") else {
        return;
    };

    let Some(namespace) = time_now_namespace(receiver) else {
        return;
    };

    if !is_side_effect_free(arg) {
        return;
    }

    let (Some(namespace_text), Some(arg_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), arg),
    ) else {
        return;
    };

    let replacement = format!("{namespace_text}.Since({arg_text})");

    state.sink.push(
        diagnostics::lint::manual_time_since(span, namespace_text, arg_text).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement.clone()),
        )),
    );
}
