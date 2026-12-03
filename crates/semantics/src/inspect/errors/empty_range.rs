use crate::inspect::comparison::signed_integer_literal;
use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::Range {
        start: Some(start),
        end: Some(end),
        span,
        ..
    } = expression
        && let Some(start_value) = signed_integer_literal(start.unwrap_parens())
        && let Some(end_value) = signed_integer_literal(end.unwrap_parens())
        && start_value > end_value
    {
        state.sink.push(diagnostics::infer::empty_range(span));
    }
}
