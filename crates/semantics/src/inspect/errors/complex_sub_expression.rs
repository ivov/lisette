use crate::inspect::walk::FileVisitState;
use diagnostics::LocalSink;
use syntax::ast::{Expression, FormatStringPart, Literal};
use syntax::program::ReceiverCoercion;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let sink = state.sink;
    match expression {
        Expression::Call { args, spread, .. } => {
            for arg in args {
                check_sub_expression(arg, sink);
            }
            if let Some(spread) = spread.as_ref() {
                check_sub_expression(spread, sink);
            }
        }
        Expression::StructCall {
            field_assignments, ..
        } => {
            for field_assignment in field_assignments {
                check_sub_expression(&field_assignment.value, sink);
            }
        }
        Expression::Binary { left, right, .. } => {
            check_sub_expression(left, sink);
            check_sub_expression(right, sink);
        }
        Expression::Unary { expression, .. } | Expression::Reference { expression, .. } => {
            check_sub_expression(expression, sink);
        }
        Expression::Cast { expression, .. } => {
            check_sub_expression(expression, sink);
        }
        Expression::If { condition, .. } | Expression::While { condition, .. } => {
            check_sub_expression(condition, sink);
        }
        Expression::IndexedAccess { index, .. } => {
            check_sub_expression(index, sink);
        }
        Expression::Range { start, end, .. } => {
            if let Some(start) = start {
                check_sub_expression(start, sink);
            }
            if let Some(end) = end {
                check_sub_expression(end, sink);
            }
        }
        Expression::Literal {
            literal: Literal::Slice(elements),
            ..
        } => {
            for element in elements {
                check_sub_expression(element, sink);
            }
        }
        Expression::Literal {
            literal: Literal::FormatString(parts),
            ..
        } => {
            for part in parts {
                if let FormatStringPart::Expression(interpolated) = part {
                    check_sub_expression(interpolated, sink);
                }
            }
        }
        _ => {}
    }
}

fn check_sub_expression(expression: &Expression, sink: &LocalSink) {
    if expression.is_temp_producing() || has_auto_address_on_call(expression) {
        sink.push(diagnostics::infer::complex_sub_expression(
            expression.get_span(),
        ));
    }
}

fn has_auto_address_on_call(expression: &Expression) -> bool {
    let expression = expression.unwrap_parens();
    if let Expression::Call { expression, .. } = expression
        && let Expression::DotAccess {
            expression: receiver,
            resolution,
            ..
        } = expression.unwrap_parens()
    {
        if matches!(receiver.unwrap_parens(), Expression::Call { .. })
            && resolution.receiver_coercion() == Some(ReceiverCoercion::AutoAddress)
        {
            return true;
        }
        return has_auto_address_on_call(receiver);
    }
    false
}
