use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use crate::types::relate::identical;
use diagnostics::Fix;
use syntax::ast::Expression;
use syntax::types::Type;

use super::helpers::{
    as_tight_operand, cannot_panic_or_mutate, expression_text, is_bare_identifier, is_repeatable,
    lambda_is_annotated, mentions_identifier, method_call, reads_as_method_call, unary_lambda,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((outer_receiver, outer_args, span)) = method_call(expression, "and_then") else {
        return;
    };
    let [outer_closure] = outer_args else {
        return;
    };
    if !state
        .store
        .unaliased(&outer_receiver.get_type())
        .is_option()
    {
        return;
    }
    let Some((outer_param, outer_body)) = unary_lambda(outer_closure) else {
        return;
    };

    let Some((inner_receiver, inner_args, _)) = method_call(outer_body.unwrap_parens(), "map")
    else {
        return;
    };
    let [inner_closure] = inner_args else {
        return;
    };
    if !state
        .store
        .unaliased(&inner_receiver.get_type())
        .is_option()
    {
        return;
    }
    let Some((inner_param, inner_body)) = unary_lambda(inner_closure) else {
        return;
    };

    if outer_param == inner_param {
        return;
    }
    let Expression::Tuple { elements, .. } = inner_body.unwrap_parens() else {
        return;
    };
    let [first, second] = elements.as_slice() else {
        return;
    };
    if !is_bare_identifier(first, outer_param) || !is_bare_identifier(second, inner_param) {
        return;
    }

    if !is_repeatable(inner_receiver)
        || mentions_identifier(inner_receiver, outer_param)
        || !cannot_panic_or_mutate(inner_receiver, state.store)
    {
        return;
    }

    let outer_ty = outer_receiver.get_type();
    let inner_ty = inner_receiver.get_type();
    let result_ty = expression.get_type();
    let (Some(first_ty), Some(second_ty), Some(result_inner_ty)) = (
        option_inner(state.store, &outer_ty),
        option_inner(state.store, &inner_ty),
        option_inner(state.store, &result_ty),
    ) else {
        return;
    };

    if !identical(
        state.store,
        &result_inner_ty,
        &Type::Tuple(vec![first_ty, second_ty]),
    ) {
        return;
    }

    let mut diagnostic = diagnostics::lint::manual_option_zip(span);
    if !lambda_is_annotated(outer_closure)
        && !lambda_is_annotated(inner_closure)
        && reads_as_method_call(outer_receiver, outer_args)
        && let (Some(receiver_text), Some(other_text)) = (
            expression_text(state.source(), outer_receiver),
            expression_text(state.source(), inner_receiver),
        )
    {
        let replacement = format!(
            "{}.zip({other_text})",
            as_tight_operand(receiver_text, outer_receiver)
        );
        diagnostic = diagnostic.with_fix(Fix::replace_with(*span, replacement));
    }
    state.sink.push(diagnostic);
}

fn option_inner(store: &Store, ty: &Type) -> Option<Type> {
    let ty = store.unaliased(ty);
    if !ty.is_option() {
        return None;
    }
    match ty.into_type() {
        Type::Nominal { params, .. } => params.first().cloned(),
        _ => None,
    }
}
