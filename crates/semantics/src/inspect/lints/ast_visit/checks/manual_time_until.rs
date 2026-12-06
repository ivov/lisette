use super::helpers::{expression_text, is_repeatable, method_call, time_now_namespace};
use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use diagnostics::lint;
use syntax::ast::Expression;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, [arg], span)) = method_call(expression, "Sub") else {
        return;
    };

    let Some(namespace) = time_now_namespace(arg) else {
        return;
    };

    if receiver.get_type().get_qualified_id() != Some("go:time.Time") {
        return;
    }

    if !is_repeatable(receiver) {
        return;
    }

    let (Some(namespace_text), Some(receiver_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), receiver),
    ) else {
        return;
    };

    let replacement = format!("{namespace_text}.Until({receiver_text})");

    state.sink.push(
        lint::manual_time_until(span, namespace_text, receiver_text)
            .fix(Fix::replace_with(*span, replacement)),
    );
}
