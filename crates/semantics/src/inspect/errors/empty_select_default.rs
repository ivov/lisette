use diagnostics::LocalSink;
use diagnostics::infer;
use syntax::ast::{Expression, SelectArm};

pub(crate) fn run(items: &[Expression], sink: &LocalSink) {
    for item in items {
        check_selects_in_loops(item, LoopContext::OutsideLoop, sink);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoopContext {
    OutsideLoop,
    InsideLoop,
}

fn check_selects_in_loops(expression: &Expression, loop_context: LoopContext, sink: &LocalSink) {
    if loop_context == LoopContext::InsideLoop
        && let Expression::Select { arms, .. } = expression
    {
        for arm in arms {
            if let SelectArm::WildCard { body, .. } = arm
                && is_empty_body(body)
            {
                sink.push(infer::empty_select_default(&body.get_span()));
                break;
            }
        }
    }

    match expression {
        Expression::Function { body, .. } => {
            if let Some(body) = body.definition() {
                check_selects_in_loops(body, LoopContext::OutsideLoop, sink);
            }
        }
        Expression::Lambda { body, .. } => {
            check_selects_in_loops(body, LoopContext::OutsideLoop, sink);
        }
        Expression::Task {
            expression: inner, ..
        }
        | Expression::Defer {
            expression: inner, ..
        } => {
            check_selects_in_loops(inner, LoopContext::OutsideLoop, sink);
        }
        Expression::Loop { body, .. } => {
            check_selects_in_loops(body, LoopContext::InsideLoop, sink);
        }
        Expression::While {
            condition, body, ..
        } => {
            check_selects_in_loops(condition, LoopContext::InsideLoop, sink);
            check_selects_in_loops(body, LoopContext::InsideLoop, sink);
        }
        Expression::WhileLet {
            scrutinee, body, ..
        } => {
            check_selects_in_loops(scrutinee, LoopContext::InsideLoop, sink);
            check_selects_in_loops(body, LoopContext::InsideLoop, sink);
        }
        Expression::For { iterable, body, .. } => {
            check_selects_in_loops(iterable, loop_context, sink);
            check_selects_in_loops(body, LoopContext::InsideLoop, sink);
        }
        _ => {
            expression.for_each_child(|child| {
                check_selects_in_loops(child, loop_context, sink);
            });
        }
    }
}

fn is_empty_body(expression: &Expression) -> bool {
    matches!(expression, Expression::Block { items, .. } if items.is_empty())
        || matches!(expression, Expression::Unit { .. })
}
