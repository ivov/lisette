use crate::inspect::walk::FileVisitState;
use diagnostics::infer;
use syntax::ast::Expression;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::Loop { body, span, .. } = expression
        && let Expression::Block { items, .. } = body.as_ref()
        && items.is_empty()
    {
        state.sink.push(infer::empty_infinite_loop(span));
    }
}
