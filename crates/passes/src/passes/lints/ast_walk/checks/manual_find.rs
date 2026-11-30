use super::helpers::{
    as_tight_operand, expression_is_pure, is_zero_literal, method_call, reads_as_method_call,
    span_text,
};
use crate::passes::walk::NodeCtx;
use diagnostics::{Edit, Fix};
use semantics::facts::Selections;
use semantics::store::Store;
use std::slice;
use syntax::ast::{Expression, Span};
use syntax::program::{CallOperation, NativeTypeKind};

pub fn check_manual_find(expression: &Expression, ctx: &NodeCtx) {
    let Some((span, filter_call, index)) =
        native_slice_method(expression, "get", ctx.facts.selections())
    else {
        return;
    };

    if !is_zero_literal(index.unwrap_parens()) {
        return;
    }

    let Some((_, receiver, predicate)) = native_slice_method(
        filter_call.unwrap_parens(),
        "filter",
        ctx.facts.selections(),
    ) else {
        return;
    };

    if !predicate_is_pure(predicate, ctx.store) {
        return;
    }

    let (Some(receiver_text), Some(predicate_text)) = (
        span_text(ctx.source(), receiver),
        span_text(ctx.source(), predicate),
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
    ctx.sink.push(diagnostic);
}

fn native_slice_method<'a>(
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

// `filter` evaluates the predicate on every element but `find` short-circuits, so
// the rewrite is sound only for a pure, non-panicking inline closure body.
fn predicate_is_pure(predicate: &Expression, store: &Store) -> bool {
    let Expression::Lambda { body, .. } = predicate.unwrap_parens() else {
        return false;
    };
    expression_is_pure(body, store)
}
