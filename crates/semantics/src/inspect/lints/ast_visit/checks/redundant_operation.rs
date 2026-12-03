use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression};
use syntax::types::Type;

use super::helpers::{
    bool_literal, cannot_panic_or_mutate, expression_text, is_one_literal, is_zero_literal,
};

enum Outcome {
    Identity,
    Constant(&'static str),
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

pub(crate) fn check_redundant_operation(expression: &Expression, state: &FileVisitState) {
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

    let unwrapped_left = left.unwrap_parens();
    let unwrapped_right = right.unwrap_parens();

    let Some((non_literal_side, outcome)) =
        simplification_of(*operator, unwrapped_left, unwrapped_right)
    else {
        return;
    };

    let (other, other_with_parens) = match non_literal_side {
        Side::Left => (unwrapped_left, left.as_ref()),
        Side::Right => (unwrapped_right, right.as_ref()),
    };

    if let Outcome::Constant(value) = outcome {
        if !cannot_panic_or_mutate(other, state.store) {
            return;
        }
        state.sink.push(
            diagnostics::lint::redundant_operation(span, Some(value)).with_fix(Fix::new(
                format!("Replace with `{value}`"),
                Edit::replacement(*span, value),
            )),
        );
    } else {
        let mut diagnostic = diagnostics::lint::redundant_operation(span, None);
        if let Some(text) = expression_text(state.source(), other_with_parens) {
            diagnostic = diagnostic.with_fix(Fix::new(
                format!("Replace with `{text}`"),
                Edit::replacement(*span, text),
            ));
        }
        state.sink.push(diagnostic);
    }
}

fn simplification_of(
    operator: BinaryOperator,
    left: &Expression,
    right: &Expression,
) -> Option<(Side, Outcome)> {
    use BinaryOperator::*;

    if let And | Or = operator {
        return boolean_simplification_of(operator, left, right);
    }

    let (non_literal_side, outcome) = match operator {
        Addition => {
            if is_zero_literal(right) {
                (Side::Left, Outcome::Identity)
            } else if is_zero_literal(left) {
                (Side::Right, Outcome::Identity)
            } else {
                return None;
            }
        }
        Subtraction => {
            if is_zero_literal(right) {
                (Side::Left, Outcome::Identity)
            } else {
                return None;
            }
        }
        Multiplication => {
            if is_one_literal(right) {
                (Side::Left, Outcome::Identity)
            } else if is_one_literal(left) {
                (Side::Right, Outcome::Identity)
            } else if is_zero_literal(right) {
                (Side::Left, Outcome::Constant("0"))
            } else if is_zero_literal(left) {
                (Side::Right, Outcome::Constant("0"))
            } else {
                return None;
            }
        }
        Division => {
            if is_one_literal(right) {
                (Side::Left, Outcome::Identity)
            } else {
                return None;
            }
        }
        Remainder => {
            if is_one_literal(right) {
                (Side::Left, Outcome::Constant("0"))
            } else {
                return None;
            }
        }
        BitwiseOr | BitwiseXor => {
            if is_zero_literal(right) {
                (Side::Left, Outcome::Identity)
            } else if is_zero_literal(left) {
                (Side::Right, Outcome::Identity)
            } else {
                return None;
            }
        }
        BitwiseAnd => {
            if is_zero_literal(right) {
                (Side::Left, Outcome::Constant("0"))
            } else if is_zero_literal(left) {
                (Side::Right, Outcome::Constant("0"))
            } else {
                return None;
            }
        }
        BitwiseAndNot => {
            if is_zero_literal(right) {
                (Side::Left, Outcome::Identity)
            } else if is_zero_literal(left) {
                (Side::Right, Outcome::Constant("0"))
            } else {
                return None;
            }
        }
        ShiftLeft | ShiftRight if is_zero_literal(right) => (Side::Left, Outcome::Identity),
        _ => return None,
    };

    let other = match non_literal_side {
        Side::Left => left,
        Side::Right => right,
    };
    if !is_integer(&other.get_type()) {
        return None;
    }
    Some((non_literal_side, outcome))
}

fn boolean_simplification_of(
    operator: BinaryOperator,
    left: &Expression,
    right: &Expression,
) -> Option<(Side, Outcome)> {
    let is_and = matches!(operator, BinaryOperator::And);
    let (non_literal_side, outcome) = if let Some(value) = bool_literal(right) {
        (Side::Left, boolean_outcome(value, is_and))
    } else {
        let value = bool_literal(left)?;
        (Side::Right, boolean_outcome(value, is_and))
    };
    let other = match non_literal_side {
        Side::Left => left,
        Side::Right => right,
    };
    if !other.get_type().is_boolean() {
        return None;
    }
    Some((non_literal_side, outcome))
}

fn boolean_outcome(literal: bool, is_and: bool) -> Outcome {
    if is_and == literal {
        Outcome::Identity
    } else if is_and {
        Outcome::Constant("false")
    } else {
        Outcome::Constant("true")
    }
}

fn is_integer(ty: &Type) -> bool {
    ty.as_simple().is_some_and(|kind| kind.is_integer())
}
