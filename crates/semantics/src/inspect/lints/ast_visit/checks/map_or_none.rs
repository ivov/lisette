use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;
use syntax::types::Type;

use super::helpers::{is_bare_identifier, method_call, unary_lambda, wrapped_single_arg};

pub(crate) fn check_map_or_none(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, args, span)) = method_call(expression, "map_or") else {
        return;
    };
    let [default, mapper] = args else {
        return;
    };

    if !is_bare_identifier(default, "None") || !default.get_type().is_option() {
        return;
    }

    let receiver_ty = receiver.get_type();
    if receiver_ty.is_option() {
        if mapper
            .get_type()
            .get_function_ret()
            .is_some_and(Type::is_option)
        {
            state
                .sink
                .push(diagnostics::lint::map_or_none(span, "and_then"));
        }
    } else if receiver_ty.is_result() && returns_some(mapper) {
        let result_ty = expression.get_type();
        let ok_ty = receiver_ty
            .get_type_params()
            .and_then(|params| params.first());
        let result_inner_ty = result_ty
            .get_type_params()
            .and_then(|params| params.first());
        if ok_ty.is_some() && ok_ty == result_inner_ty {
            state.sink.push(diagnostics::lint::map_or_none(span, "ok"));
        }
    }
}

fn returns_some(mapper: &Expression) -> bool {
    if is_bare_identifier(mapper, "Some") {
        return true;
    }
    let Some((param, body)) = unary_lambda(mapper) else {
        return false;
    };
    wrapped_single_arg(body, "Some").is_some_and(|arg| is_bare_identifier(arg, param))
}
