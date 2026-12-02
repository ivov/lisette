use super::helpers::{LoopJumps, reaches_loop_jump};
use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Literal};

pub(crate) fn check_single_element_loop(expression: &Expression, state: &FileVisitState) {
    let Expression::For { iterable, body, .. } = expression else {
        return;
    };

    let Expression::Literal {
        literal: Literal::Slice(elements),
        span: iterable_span,
        ..
    } = iterable.unwrap_parens()
    else {
        return;
    };
    if elements.len() != 1 {
        return;
    }

    if reaches_loop_jump(body, LoopJumps::ContinueOrBreak) {
        return;
    }

    if body.diverges().is_some() {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::single_element_loop(iterable_span));
}
