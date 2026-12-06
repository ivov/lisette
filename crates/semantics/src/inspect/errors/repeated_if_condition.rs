use crate::inspect::equivalence::{expressions_equivalent, is_repeatable};
use crate::inspect::walk::FileVisitState;
use diagnostics::infer;
use syntax::ast::Expression;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::If {
        condition,
        alternative,
        ..
    } = expression
        && let Some(alternative) = alternative.as_deref()
        && let Expression::If {
            condition: next_condition,
            ..
        } = alternative
        && is_repeatable(condition)
        && is_repeatable(next_condition)
        && expressions_equivalent(condition, next_condition)
    {
        state
            .sink
            .push(infer::repeated_if_condition(&next_condition.get_span()));
    }
}
