use super::helpers::{expression_text, is_repeatable, method_call, time_now_namespace};
use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use diagnostics::lint;
use syntax::ast::Expression;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, [arg], span)) = method_call(expression, "Sub") else {
        return;
    };

    let Some(namespace) = time_now_namespace(receiver) else {
        return;
    };

    if !is_repeatable(arg) {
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
        lint::manual_time_since(span, namespace_text, arg_text)
            .fix(Fix::replace_with(*span, replacement)),
    );
}
