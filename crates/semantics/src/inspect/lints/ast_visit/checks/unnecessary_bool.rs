use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::{as_tight_operand, bool_literal, expression_text, negated_operator_text};

pub(crate) fn check_unnecessary_bool(expression: &Expression, state: &FileVisitState) {
    let Expression::If {
        condition,
        consequence,
        alternative,
        span,
        ..
    } = expression
    else {
        return;
    };
    let Some(alternative) = alternative.as_deref() else {
        return;
    };

    let (Some(then_value), Some(else_value)) = (
        block_single_bool(consequence),
        block_single_bool(alternative),
    ) else {
        return;
    };

    if then_value == else_value {
        return;
    }

    let condition = condition.unwrap_parens();
    if !expression.get_type().is_boolean() || !condition.get_type().is_boolean() {
        return;
    }

    let mut diagnostic = diagnostics::lint::unnecessary_bool(span, then_value);
    let replacement = if then_value {
        expression_text(state.source(), condition).map(|text| as_tight_operand(text, condition))
    } else {
        negated_condition(state.source(), condition, state)
    };
    if let Some(replacement) = replacement {
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement),
        ));
    }
    state.sink.push(diagnostic);
}

fn negated_condition(
    source: &str,
    condition: &Expression,
    state: &FileVisitState<'_>,
) -> Option<String> {
    if let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = condition
        && let Some(negated) = negated_operator_text(*operator)
        && flip_preserves_nan(*operator, left, right, state)
    {
        let lhs = expression_text(source, left)?;
        let rhs = expression_text(source, right)?;
        return Some(format!("({lhs} {negated} {rhs})"));
    }
    let text = expression_text(source, condition)?;
    Some(format!("(!{})", as_tight_operand(text, condition)))
}

fn flip_preserves_nan(
    operator: BinaryOperator,
    left: &Expression,
    right: &Expression,
    state: &FileVisitState<'_>,
) -> bool {
    matches!(operator, BinaryOperator::Equal | BinaryOperator::NotEqual)
        || (is_non_float(left, state) && is_non_float(right, state))
}

fn is_non_float(expression: &Expression, state: &FileVisitState<'_>) -> bool {
    state
        .store
        .underlying_simple_kind(&expression.get_type())
        .is_some_and(|kind| !kind.is_float())
}

fn block_single_bool(expression: &Expression) -> Option<bool> {
    let Expression::Block { items, .. } = expression else {
        return None;
    };
    let [only] = items.as_slice() else {
        return None;
    };
    bool_literal(only.unwrap_parens())
}
