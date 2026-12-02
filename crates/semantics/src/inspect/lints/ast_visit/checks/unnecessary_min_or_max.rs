use crate::inspect::comparison::{MinMaxOp, prelude_min_max};
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;
use syntax::types::SimpleKind;

use super::helpers::{
    as_tight_operand, expression_text, expressions_equivalent, is_side_effect_free,
    signed_integer_literal,
};

pub(crate) fn check_unnecessary_min_or_max(expression: &Expression, state: &FileVisitState) {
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

    let survivor =
        if expressions_equivalent(call.left, call.right) && is_side_effect_free(call.left) {
            call.left
        } else if let Some((value_operand, literal)) = split_one_literal(call.left, call.right)
            && let Some(kind) = value_operand.get_type().as_simple()
            && (match call.op {
                MinMaxOp::Min => integer_max(kind),
                MinMaxOp::Max => integer_min(kind),
            }) == Some(literal)
        {
            value_operand
        } else {
            return;
        };

    let span = expression.get_span();
    let mut diagnostic = diagnostics::lint::unnecessary_min_or_max(&span, op);
    if let Some(text) = expression_text(state.source(), survivor) {
        let replacement = as_tight_operand(text, survivor);
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(span, replacement),
        ));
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

fn integer_min(kind: SimpleKind) -> Option<i128> {
    use SimpleKind::*;
    Some(match kind {
        Int8 => i8::MIN as i128,
        Int16 => i16::MIN as i128,
        Int32 | Rune => i32::MIN as i128,
        Int64 => i64::MIN as i128,
        Uint8 | Byte | Uint16 | Uint32 | Uint64 | Uint | Uintptr => 0,
        _ => return None,
    })
}

fn integer_max(kind: SimpleKind) -> Option<i128> {
    use SimpleKind::*;
    Some(match kind {
        Int8 => i8::MAX as i128,
        Int16 => i16::MAX as i128,
        Int32 | Rune => i32::MAX as i128,
        Int64 => i64::MAX as i128,
        Uint8 | Byte => u8::MAX as i128,
        Uint16 => u16::MAX as i128,
        Uint32 => u32::MAX as i128,
        Uint64 => u64::MAX as i128,
        _ => return None,
    })
}
