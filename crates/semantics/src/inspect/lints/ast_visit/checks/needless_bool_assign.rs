use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

use super::helpers::{bool_literal, expression_text, expressions_equivalent};

pub(crate) fn check_needless_bool_assign(expression: &Expression, state: &FileVisitState) {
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

    let (Some((then_target, then_value)), Some((else_target, else_value))) = (
        single_bool_assignment(consequence),
        single_bool_assignment(alternative),
    ) else {
        return;
    };

    if then_value == else_value {
        return;
    }

    if !matches!(then_target, Expression::Identifier { .. })
        || !expressions_equivalent(then_target, else_target)
    {
        return;
    }

    let condition = condition.unwrap_parens();
    let (Some(target_text), Some(condition_text)) = (
        expression_text(state.source(), then_target),
        expression_text(state.source(), condition),
    ) else {
        return;
    };

    let needs_negation = !then_value;
    let replacement = if needs_negation {
        format!("{target_text} = !({condition_text})")
    } else {
        format!("{target_text} = {condition_text}")
    };

    state.sink.push(
        diagnostics::lint::needless_bool_assign(span, target_text, condition_text, needs_negation)
            .with_fix(Fix::new(
                format!("Replace with `{replacement}`"),
                Edit::replacement(*span, replacement.clone()),
            )),
    );
}

fn single_bool_assignment(block: &Expression) -> Option<(&Expression, bool)> {
    let Expression::Block { items, .. } = block else {
        return None;
    };
    let [
        Expression::Assignment {
            target,
            value,
            compound_operator: None,
            ..
        },
    ] = items.as_slice()
    else {
        return None;
    };
    Some((target.unwrap_parens(), bool_literal(value.unwrap_parens())?))
}
