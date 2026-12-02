use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};
use syntax::program::resolved_definition_name;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::Binary {
        operator,
        left,
        right,
        span,
        ..
    } = expression
    {
        use BinaryOperator::*;
        if matches!(
            operator,
            Equal | NotEqual | LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual
        ) && (is_math_nan_call(left.unwrap_parens()) || is_math_nan_call(right.unwrap_parens()))
        {
            let always_true = matches!(operator, NotEqual);
            state
                .sink
                .push(diagnostics::infer::nan_comparison(span, always_true));
        }
    }
}

pub(super) fn is_math_nan_call(expression: &Expression) -> bool {
    let Expression::Call {
        expression: callee, ..
    } = expression
    else {
        return false;
    };
    resolved_definition_name(callee) == Some("go:math.NaN")
}
