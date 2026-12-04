use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use diagnostics::Fix;
use syntax::ast::{BinaryOperator, Expression};
use syntax::types::{CompoundKind, Type};

use super::helpers::{is_zero_literal, method_call, swap_comparison_sides};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary {
        operator,
        left,
        right,
        span,
        ..
    } = expression
    else {
        return;
    };

    use BinaryOperator::*;
    if !operator.is_comparison() {
        return;
    }

    let (receiver, operator) = match (
        length_call_receiver(left.unwrap_parens()),
        length_call_receiver(right.unwrap_parens()),
    ) {
        (Some(receiver), None) if is_zero_literal(right.unwrap_parens()) => (receiver, *operator),
        (None, Some(receiver)) if is_zero_literal(left.unwrap_parens()) => {
            (receiver, swap_comparison_sides(*operator))
        }
        _ => return,
    };

    if !type_has_is_empty(state.store, &receiver.get_type()) {
        return;
    }

    if !matches!(operator, Equal | LessThanOrEqual) {
        return;
    }

    let Some(receiver_text) = receiver.as_dotted_path() else {
        return;
    };

    let replacement = format!("{receiver_text}.is_empty()");

    state.sink.push(
        diagnostics::lint::manual_is_empty(span, &replacement)
            .with_fix(Fix::replace_with(*span, replacement)),
    );
}

fn length_call_receiver(expression: &Expression) -> Option<&Expression> {
    let (receiver, args, _) = method_call(expression, "length")?;
    args.is_empty().then_some(receiver)
}

fn type_has_is_empty(store: &Store, ty: &Type) -> bool {
    let ty = store.unaliased(ty);
    ty.is_string()
        || ty.is_slice()
        || ty.is_map()
        || ty.is_channel()
        || ty.is_native(CompoundKind::Sender)
        || ty.ty().is_receiver()
}
