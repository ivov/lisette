use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression, Literal, Span};
use syntax::constant;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let (operator, left, right, span) = match expression {
        Expression::Binary {
            operator,
            left,
            right,
            span,
            ..
        } => (*operator, Some(left.as_ref()), right.as_ref(), *span),
        Expression::Assignment {
            compound_operator: Some(operator),
            value,
            ..
        } => (*operator, None, value.as_ref(), value.get_span()),
        _ => return,
    };

    if !matches!(
        operator,
        BinaryOperator::Division | BinaryOperator::Remainder
    ) {
        return;
    }
    check_zero_divisor(operator, left, right, span, state);
}

fn check_zero_divisor(
    operator: BinaryOperator,
    left: Option<&Expression>,
    right: &Expression,
    span: Span,
    state: &FileVisitState,
) {
    let is_zero =
        matches!(constant::evaluate(right, state), Ok(Some(constant)) if constant.value.is_zero());
    let divisor_ty = right.get_type();
    if !is_zero || divisor_ty.contains_error() {
        return;
    }
    let is_float_or_complex = state
        .store
        .underlying_simple_kind(&divisor_ty)
        .is_some_and(|kind| kind.integer_range().is_none());
    if is_float_or_complex {
        let constant_dividend =
            left.is_some_and(|left| matches!(constant::evaluate(left, state), Ok(Some(_))));
        if operator == BinaryOperator::Remainder
            || !(constant_dividend || is_numeric_literal(right))
        {
            return;
        }
    }
    state.sink.push(diagnostics::infer::division_by_zero(
        span,
        is_float_or_complex,
    ));
}

fn is_numeric_literal(expression: &Expression) -> bool {
    matches!(
        expression.unwrap_parens(),
        Expression::Literal {
            literal: Literal::Integer { .. } | Literal::Float { .. } | Literal::Imaginary(_),
            ..
        }
    )
}
