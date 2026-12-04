use crate::inspect::comparison::{MinMaxOp, prelude_min_max};
use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use syntax::ast::Expression;
use syntax::types::SimpleKind;

use super::helpers::{
    as_tight_operand, expression_text, expressions_equivalent, is_repeatable,
    signed_integer_literal,
};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some(call) = prelude_min_max(expression) else {
        return;
    };

    if expression.get_type().is_error() {
        return;
    }

    let op = match call.op {
        MinMaxOp::Min => "min",
        MinMaxOp::Max => "max",
    };

    let survivor = if expressions_equivalent(call.left, call.right) && is_repeatable(call.left) {
        call.left
    } else if let Some((value_operand, literal)) = split_one_literal(call.left, call.right)
        && let Some(kind) = state.store.unaliased(&value_operand.get_type()).as_simple()
        && let Some((min, max)) = kind.integer_range()
        && match call.op {
            MinMaxOp::Min => {
                literal == max
                    && !matches!(
                        kind,
                        SimpleKind::Int | SimpleKind::Uint | SimpleKind::Uintptr
                    )
            }
            MinMaxOp::Max => literal == min && kind != SimpleKind::Int,
        }
    {
        value_operand
    } else {
        return;
    };

    let span = expression.get_span();
    let mut diagnostic = diagnostics::lint::unnecessary_min_or_max(&span, op);
    if let Some(text) = expression_text(state.source(), survivor) {
        let replacement = as_tight_operand(text, survivor);
        diagnostic = diagnostic.with_fix(Fix::replace_with(span, replacement));
    }
    state.sink.push(diagnostic);
}

fn split_one_literal<'a>(
    left: &'a Expression,
    right: &'a Expression,
) -> Option<(&'a Expression, i128)> {
    match (
        signed_integer_literal(left.unwrap_parens()),
        signed_integer_literal(right.unwrap_parens()),
    ) {
        (None, Some(value)) => Some((left, value)),
        (Some(value), None) => Some((right, value)),
        _ => None,
    }
}
