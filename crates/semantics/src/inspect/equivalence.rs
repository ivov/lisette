use crate::model::store::Store;
use syntax::ast::{Expression, UnaryOperator};

pub(super) fn is_stable_boolean(store: &Store, expression: &Expression) -> bool {
    if !store.unaliased(&expression.get_type()).is_boolean() {
        return false;
    }
    match expression.unwrap_parens() {
        Expression::Identifier { .. }
        | Expression::DotAccess { .. }
        | Expression::Literal { .. } => true,
        Expression::Unary {
            operator: UnaryOperator::Not,
            expression: inner,
            ..
        } => is_stable_boolean(store, inner),
        _ => false,
    }
}

pub(super) fn is_repeatable(expression: &Expression) -> bool {
    let expression = expression.unwrap_parens();
    match expression {
        Expression::Identifier { .. } => true,
        Expression::Literal { .. } => expression.children().into_iter().all(is_repeatable),
        Expression::Unary {
            expression: inner, ..
        } => is_repeatable(inner),
        Expression::Binary { left, right, .. } => is_repeatable(left) && is_repeatable(right),
        Expression::DotAccess {
            expression: inner, ..
        } => is_repeatable(inner),
        _ => false,
    }
}

pub(super) fn expressions_equivalent(first: &Expression, second: &Expression) -> bool {
    match (first.unwrap_parens(), second.unwrap_parens()) {
        (
            Expression::Identifier {
                value: first_name, ..
            },
            Expression::Identifier {
                value: second_name, ..
            },
        ) => first_name == second_name,
        (
            Expression::Literal {
                literal: first_literal,
                ..
            },
            Expression::Literal {
                literal: second_literal,
                ..
            },
        ) => first_literal == second_literal,
        (
            Expression::Unary {
                operator: first_operator,
                expression: first_operand,
                ..
            },
            Expression::Unary {
                operator: second_operator,
                expression: second_operand,
                ..
            },
        ) => {
            first_operator == second_operator
                && expressions_equivalent(first_operand, second_operand)
        }
        (
            Expression::Binary {
                operator: first_operator,
                left: first_left,
                right: first_right,
                ..
            },
            Expression::Binary {
                operator: second_operator,
                left: second_left,
                right: second_right,
                ..
            },
        ) => {
            first_operator == second_operator
                && expressions_equivalent(first_left, second_left)
                && expressions_equivalent(first_right, second_right)
        }
        (
            Expression::DotAccess {
                expression: first_target,
                member: first_member,
                ..
            },
            Expression::DotAccess {
                expression: second_target,
                member: second_member,
                ..
            },
        ) => first_member == second_member && expressions_equivalent(first_target, second_target),
        (
            Expression::Block {
                items: first_items, ..
            },
            Expression::Block {
                items: second_items,
                ..
            },
        ) => all_equivalent(first_items, second_items),
        (
            Expression::Call {
                expression: first_callee,
                args: first_args,
                ..
            },
            Expression::Call {
                expression: second_callee,
                args: second_args,
                ..
            },
        ) => {
            expressions_equivalent(first_callee, second_callee)
                && all_equivalent(first_args, second_args)
        }
        _ => false,
    }
}

fn all_equivalent(first: &[Expression], second: &[Expression]) -> bool {
    first.len() == second.len()
        && first
            .iter()
            .zip(second)
            .all(|(left, right)| expressions_equivalent(left, right))
}
