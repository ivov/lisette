use crate::inspect::walk::FileVisitState;
use crate::types::relate::identical;
use diagnostics::lint;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

use super::helpers::{expression_text, is_identity_lambda, method_call};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((receiver, args, span)) = method_call(expression, "map") else {
        return;
    };
    let [closure] = args else {
        return;
    };
    if !is_identity_lambda(closure) {
        return;
    }

    let receiver_ty = receiver.get_type();
    if !receiver_ty.is_option() && !receiver_ty.is_result() {
        return;
    }

    if !identical(state.store, &receiver_ty, &expression.get_type()) {
        return;
    }

    let mut diagnostic = lint::map_identity(span);
    if let Some(text) = expression_text(state.source(), receiver) {
        diagnostic = diagnostic.fix(Fix::new(
            "Remove identity map",
            Edit::replacement(*span, text),
        ));
    }
    state.sink.push(diagnostic);
}
