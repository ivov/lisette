use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;
use syntax::program::{ValueUseKey, resolved_callee};

pub(crate) fn check_unit_go_callback_result(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Lambda { .. } if slot_is_go_function_type(expression, state) => {
            check_unit_lambda_result(expression, state);
        }
        Expression::Call {
            expression: callee,
            args,
            ..
        } if resolved_callee(callee).is_some_and(|callee| callee.is_go()) => {
            for argument in args {
                let argument = argument.unwrap_parens();
                if !slot_is_go_function_type(argument, state) {
                    check_unit_lambda_result(argument, state);
                }
            }
        }
        _ => {}
    }
}

fn slot_is_go_function_type(expression: &Expression, state: &FileVisitState) -> bool {
    state
        .facts
        .lambdas_in_go_function_slots()
        .contains(&ValueUseKey::value(expression).expression())
}

fn check_unit_lambda_result(expression: &Expression, state: &FileVisitState) {
    let Expression::Lambda { body, ty, span, .. } = expression else {
        return;
    };
    if !state.store.resolves_to_unit(&body.get_type()) {
        return;
    }
    let Some(return_ty) = ty.get_function_ret() else {
        return;
    };
    let returns_interface_or_unknown = state.store.resolves_to_unknown(return_ty)
        || state
            .store
            .is_interface(&state.store.unaliased(return_ty).into_type());
    if !returns_interface_or_unknown {
        return;
    }
    state
        .sink
        .push(diagnostics::lint::unit_lambda_into_go_interface_result(
            span,
            &return_ty.to_string(),
        ));
}
