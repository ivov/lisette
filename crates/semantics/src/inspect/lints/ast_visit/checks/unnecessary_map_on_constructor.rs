use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use diagnostics::{Edit, Fix};
use std::slice;
use syntax::ast::{Expression, Span};

use super::helpers::{
    as_tight_operand, cannot_panic_or_mutate, expression_text, is_identity_lambda, method_call,
    reads_as_method_call, wrapped_single_arg,
};

pub(crate) fn check_unnecessary_map_on_constructor(
    expression: &Expression,
    state: &FileVisitState,
) {
    if let Some((receiver, args, span)) = method_call(expression, "map") {
        let [mapper] = args else {
            return;
        };
        if is_identity_lambda(mapper) {
            return;
        }
        let receiver = receiver.unwrap_parens();
        let (variant, payload) = if let Some(payload) = wrapped_single_arg(receiver, "Some") {
            ("Some", payload)
        } else if let Some(payload) = wrapped_single_arg(receiver, "Ok") {
            ("Ok", payload)
        } else {
            return;
        };
        let receiver_ty = receiver.get_type();
        let wrapper_matches_type = match variant {
            "Some" => receiver_ty.is_option(),
            _ => receiver_ty.is_result(),
        };
        if wrapper_matches_type && is_reorder_safe(payload, mapper, state.store) {
            report_map_on_constructor(state, span, receiver, variant, payload, mapper);
        }
        return;
    }

    if let Some((receiver, args, span)) = method_call(expression, "map_err") {
        let [mapper] = args else {
            return;
        };
        let receiver = receiver.unwrap_parens();
        let Some(payload) = wrapped_single_arg(receiver, "Err") else {
            return;
        };
        if receiver.get_type().is_result() && is_reorder_safe(payload, mapper, state.store) {
            report_map_on_constructor(state, span, receiver, "Err", payload, mapper);
        }
    }
}

fn report_map_on_constructor(
    state: &FileVisitState,
    span: &Span,
    receiver: &Expression,
    variant: &str,
    payload: &Expression,
    mapper: &Expression,
) {
    let method = if variant == "Err" { "map_err" } else { "map" };
    let mut diagnostic = diagnostics::lint::unnecessary_map_on_constructor(span, variant, method);
    if !matches!(mapper.unwrap_parens(), Expression::Lambda { .. })
        && reads_as_method_call(receiver, slice::from_ref(mapper))
        && let (Some(mapper_text), Some(payload_text)) = (
            expression_text(state.source(), mapper),
            expression_text(state.source(), payload),
        )
    {
        let replacement = format!(
            "{variant}({}({payload_text}))",
            as_tight_operand(mapper_text, mapper)
        );
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}

fn is_reorder_safe(payload: &Expression, mapper: &Expression, store: &Store) -> bool {
    if matches!(mapper.unwrap_parens(), Expression::Lambda { .. }) {
        return true;
    }
    cannot_panic_or_mutate(payload, store) && cannot_panic_or_mutate(mapper, store)
}
