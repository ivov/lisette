use super::helpers::{
    expression_text, expressions_equivalent, is_side_effect_free, is_zero_literal, method_call,
};
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

pub(crate) fn check_redundant_slice_bounds(expression: &Expression, state: &FileVisitState) {
    let Expression::IndexedAccess {
        expression: receiver,
        index,
        span,
        ..
    } = expression
    else {
        return;
    };

    let Expression::Range {
        start,
        end,
        inclusive,
        ..
    } = index.unwrap_parens()
    else {
        return;
    };

    if !receiver.get_type().is_slice() {
        return;
    }

    let start_is_zero = start
        .as_deref()
        .is_some_and(|start| is_zero_literal(start.unwrap_parens()));

    let can_drop_length_end = !inclusive
        && end
            .as_deref()
            .is_some_and(|end| is_length_call_on(end, receiver))
        && is_side_effect_free(receiver);

    let can_drop_start = start_is_zero && end.is_some() && !can_drop_length_end;

    let can_drop_end =
        can_drop_length_end && !start_is_zero && start.as_deref().is_some_and(is_side_effect_free);

    if !(can_drop_start || can_drop_end) {
        return;
    }

    let Some(receiver_text) = expression_text(state.source(), receiver) else {
        return;
    };

    let replacement = if can_drop_start {
        let Some(end_text) = end
            .as_deref()
            .and_then(|end| expression_text(state.source(), end))
        else {
            return;
        };
        let separator = if *inclusive { "..=" } else { ".." };
        format!("{receiver_text}[{separator}{end_text}]")
    } else {
        let Some(start_text) = start
            .as_deref()
            .and_then(|start| expression_text(state.source(), start))
        else {
            return;
        };
        format!("{receiver_text}[{start_text}..]")
    };

    let brackets = span.after(receiver.get_span());
    state.sink.push(
        diagnostics::lint::redundant_slice_bounds(&brackets, &replacement).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement.clone()),
        )),
    );
}

fn is_length_call_on(expression: &Expression, slice_receiver: &Expression) -> bool {
    let Some((length_receiver, [], _)) = method_call(expression.unwrap_parens(), "length") else {
        return false;
    };
    expressions_equivalent(length_receiver, slice_receiver)
}
