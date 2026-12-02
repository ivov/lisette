use super::helpers::{
    as_tight_operand, cannot_panic_or_mutate, expression_text, is_zero_literal, method_call,
    reads_as_method_call,
};
use crate::inspect::walk::FileVisitState;
use crate::model::facts::Selections;
use crate::model::store::Store;
use diagnostics::{Edit, Fix};
use std::slice;
use syntax::ast::{Expression, Span};
use syntax::program::{CallOperation, NativeTypeKind};

pub(crate) fn check_manual_find(expression: &Expression, state: &FileVisitState) {
    let Some((span, filter_call, index)) =
        single_arg_native_slice_call(expression, "get", state.facts.selections())
    else {
        return;
    };

    if !is_zero_literal(index.unwrap_parens()) {
        return;
    }

    let Some((_, receiver, predicate)) = single_arg_native_slice_call(
        filter_call.unwrap_parens(),
        "filter",
        state.facts.selections(),
    ) else {
        return;
    };

    if !predicate_is_pure(predicate, state.store) {
        return;
    }

    let (Some(receiver_text), Some(predicate_text)) = (
        expression_text(state.source(), receiver),
        expression_text(state.source(), predicate),
    ) else {
        return;
    };

    let mut diagnostic = diagnostics::lint::manual_find(span, receiver_text, predicate_text);
    if reads_as_method_call(receiver, slice::from_ref(predicate)) {
        let replacement = format!(
            "{}.find({predicate_text})",
            as_tight_operand(receiver_text, receiver)
        );
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}

fn single_arg_native_slice_call<'a>(
    expression: &'a Expression,
    name: &str,
    selections: &Selections,
) -> Option<(&'a Span, &'a Expression, &'a Expression)> {
    let Expression::Call {
        expression: callee,
        span,
        ..
    } = expression
    else {
        return None;
    };

    if !matches!(callee.unwrap_parens(), Expression::DotAccess { .. })
        || !matches!(
            selections.call_operation(expression),
            Some(CallOperation::Native {
                kind: NativeTypeKind::Slice,
                ..
            })
        )
    {
        return None;
    }

    let Some((receiver, [arg], _)) = method_call(expression, name) else {
        return None;
    };
    Some((span, receiver, arg))
}

fn predicate_is_pure(predicate: &Expression, store: &Store) -> bool {
    let Expression::Lambda { body, .. } = predicate.unwrap_parens() else {
        return false;
    };
    cannot_panic_or_mutate(body, store)
}
