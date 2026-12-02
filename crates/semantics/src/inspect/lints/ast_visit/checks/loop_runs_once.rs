use super::helpers::{LoopJumps, reaches_loop_jump};
use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Span};

pub(crate) fn check_loop_runs_once(expression: &Expression, state: &FileVisitState) {
    let (body, span, keyword_len) = match expression {
        Expression::Loop { body, span, .. } => (body.as_ref(), span, 4),
        Expression::While { body, span, .. } | Expression::WhileLet { body, span, .. } => {
            (body.as_ref(), span, 5)
        }
        Expression::For { body, span, .. } => (body.as_ref(), span, 3),
        _ => return,
    };

    if always_exits(body) && !reaches_loop_jump(body, LoopJumps::Continue) {
        let keyword_span = Span::new(span.file_id, span.byte_offset, keyword_len);
        state
            .sink
            .push(diagnostics::lint::loop_runs_once(&keyword_span));
    }
}

fn always_exits(expression: &Expression) -> bool {
    match expression {
        Expression::Break { .. } | Expression::Return { .. } => true,
        Expression::Continue { .. } => false,
        Expression::Call { ty, .. } => ty.is_never(),
        Expression::Paren { expression, .. } | Expression::Cast { expression, .. } => {
            always_exits(expression)
        }
        Expression::If {
            consequence,
            alternative,
            ..
        } => alternative
            .as_deref()
            .is_some_and(|alternative| always_exits(consequence) && always_exits(alternative)),
        Expression::IfLet {
            consequence,
            alternative,
            ..
        } => alternative
            .expression()
            .is_some_and(|alternative| always_exits(consequence) && always_exits(alternative)),
        Expression::Match { arms, .. } => {
            !arms.is_empty() && arms.iter().all(|arm| always_exits(&arm.expression))
        }
        Expression::Block { items, .. }
        | Expression::TryBlock { items, .. }
        | Expression::RecoverBlock { items, .. } => block_exits(items),
        Expression::Loop { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. }
        | Expression::For { .. }
        | Expression::Function { .. }
        | Expression::Lambda { .. }
        | Expression::Task { .. } => false,
        _ => false,
    }
}

fn block_exits(items: &[Expression]) -> bool {
    for item in items {
        if item.diverges().is_some() {
            return always_exits(item);
        }
    }
    false
}
