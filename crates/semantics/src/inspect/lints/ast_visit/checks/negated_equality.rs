use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use diagnostics::lint;
use syntax::ast::{BinaryOperator, Expression, UnaryOperator};

use super::helpers::expression_text;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Unary {
        operator: UnaryOperator::Not,
        expression: operand,
        span,
        ..
    } = expression
    else {
        return;
    };

    let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = operand.as_ref()
    else {
        return;
    };

    let (is_equal, flipped) = match operator {
        BinaryOperator::Equal => (true, "!="),
        BinaryOperator::NotEqual => (false, "=="),
        _ => return,
    };

    let mut diagnostic = lint::negated_equality(span, is_equal);

    if let (Some(lhs), Some(rhs)) = (
        expression_text(state.source(), left),
        expression_text(state.source(), right),
    ) {
        let replacement = format!("{lhs} {flipped} {rhs}");
        diagnostic = diagnostic.fix(Fix::replace_with(*span, replacement));
    }

    state.sink.push(diagnostic);
}
