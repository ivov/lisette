use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

use super::helpers::{
    as_tight_operand, contains_jump_or_defer, expression_text, lambda_is_annotated, method_call,
    reads_as_method_call, unary_lambda, wrapped_single_arg,
};

pub(crate) fn check_bind_instead_of_map(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, args, span)) = method_call(expression, "and_then") else {
        return;
    };
    let [closure] = args else {
        return;
    };
    let Some((param, body)) = unary_lambda(closure) else {
        return;
    };

    let (wrapper, wrapped) = if let Some(arg) = wrapped_single_arg(body, "Some") {
        ("Some", arg)
    } else if let Some(arg) = wrapped_single_arg(body, "Ok") {
        ("Ok", arg)
    } else {
        return;
    };

    if contains_jump_or_defer(wrapped) {
        return;
    }

    let receiver_ty = receiver.get_type();
    let receiver_matches_wrapper = match wrapper {
        "Some" => receiver_ty.is_option(),
        _ => receiver_ty.is_result(),
    };
    if !receiver_matches_wrapper {
        return;
    }

    let mut diagnostic = diagnostics::lint::bind_instead_of_map(span, wrapper);
    if !lambda_is_annotated(closure)
        && reads_as_method_call(receiver, args)
        && let (Some(receiver_text), Some(wrapped_text)) = (
            expression_text(state.source(), receiver),
            expression_text(state.source(), wrapped),
        )
    {
        let replacement = format!(
            "{}.map(|{param}| {wrapped_text})",
            as_tight_operand(receiver_text, receiver)
        );
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}
