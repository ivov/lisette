use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;
use syntax::types::SimpleKind;

use super::nan_comparison::is_math_nan_call;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Cast {
        expression: operand,
        ty,
        span,
        ..
    } = expression
    else {
        return;
    };

    let Some(kind) = state.store.underlying_simple_kind(ty) else {
        return;
    };
    if !(kind.is_integer() || kind == SimpleKind::Uintptr) {
        return;
    }

    if !is_math_nan_call(operand.unwrap_parens()) {
        return;
    }

    state
        .sink
        .push(diagnostics::infer::cast_nan_to_int(span, &ty.to_string()));
}
