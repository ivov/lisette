use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression, UnaryOperator};

use super::helpers::{cannot_panic_or_mutate, expressions_equivalent};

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

    let always_true = match operator {
        BinaryOperator::And => false,
        BinaryOperator::Or => true,
        _ => return,
    };

    let left_inner = left.unwrap_parens();
    let right_inner = right.unwrap_parens();

    if !cannot_panic_or_mutate(left_inner, state.store)
        || !cannot_panic_or_mutate(right_inner, state.store)
    {
        return;
    }

    let Some(operand) = complemented_operand(left_inner, right_inner) else {
        return;
    };

    if !state.store.unaliased(&operand.get_type()).is_boolean() {
        return;
    }

    state.sink.push(diagnostics::lint::negated_logical_operand(
        span,
        always_true,
    ));
}

fn complemented_operand<'a>(left: &'a Expression, right: &'a Expression) -> Option<&'a Expression> {
    if negation_inner(left).is_some_and(|inner| expressions_equivalent(inner, right)) {
        return Some(right);
    }
    if negation_inner(right).is_some_and(|inner| expressions_equivalent(inner, left)) {
        return Some(left);
    }
    None
}

fn negation_inner(expression: &Expression) -> Option<&Expression> {
    if let Expression::Unary {
        operator: UnaryOperator::Not,
        expression: inner,
        ..
    } = expression
    {
        Some(inner.unwrap_parens())
    } else {
        None
    }
}
