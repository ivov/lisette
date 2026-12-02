use crate::model::facts::Selections;
use syntax::ast::{BinaryOperator, Expression};
use syntax::program::CallOperation;

use crate::inspect::walk::FileVisitState;

use super::helpers::{is_zero_literal, swap_comparison_sides};

pub(crate) fn check_non_negative_comparison(expression: &Expression, state: &FileVisitState) {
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
    if !matches!(
        operator,
        Equal | NotEqual | LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual
    ) {
        return;
    }

    let operator = match (
        is_native_length_call(left.unwrap_parens(), state.facts.selections()),
        is_native_length_call(right.unwrap_parens(), state.facts.selections()),
    ) {
        (true, false) if is_zero_literal(right.unwrap_parens()) => *operator,
        (false, true) if is_zero_literal(left.unwrap_parens()) => swap_comparison_sides(*operator),
        _ => return,
    };

    let always_true = match operator {
        LessThan => false,
        GreaterThanOrEqual => true,
        _ => return,
    };

    state.sink.push(diagnostics::lint::non_negative_comparison(
        span,
        always_true,
    ));
}

fn is_native_length_call(expression: &Expression, selections: &Selections) -> bool {
    let Expression::Call {
        expression: callee, ..
    } = expression
    else {
        return false;
    };

    if !matches!(
        selections.call_operation(expression),
        Some(CallOperation::Native { .. })
    ) {
        return false;
    }

    native_method_name(callee.unwrap_parens()) == Some("length")
}

fn native_method_name(callee: &Expression) -> Option<&str> {
    match callee {
        Expression::DotAccess { member, .. } => Some(member),
        Expression::Identifier { value, .. } => {
            Some(value.split_once('.').map_or(value, |(_, m)| m))
        }
        _ => None,
    }
}
