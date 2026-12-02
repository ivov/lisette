use crate::inspect::walk::FileVisitState;
use rustc_hash::FxHashSet;
use std::slice;
use syntax::ast::{BindingId, Expression, IdentifierResolution, Literal, Span, UnaryOperator};
use syntax::types::Type;

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskPlacement {
    OutsideTask,
    InsideTask,
}

pub(super) fn check_waitgroup(expression: &Expression, state: &FileVisitState) {
    let body = match expression {
        Expression::Function { body, .. } => {
            let Some(body) = body.definition() else {
                return;
            };
            body
        }
        Expression::Lambda { body, .. } => body.as_ref(),
        _ => return,
    };

    let mut waited: FxHashSet<BindingId> = FxHashSet::default();
    let mut added_outside_task: FxHashSet<BindingId> = FxHashSet::default();
    let mut adds_in_task: Vec<(BindingId, Span)> = Vec::new();
    collect_waitgroup_calls(
        body,
        TaskPlacement::OutsideTask,
        &mut waited,
        &mut added_outside_task,
        &mut adds_in_task,
    );

    let mut add_in_task_spans: FxHashSet<Span> = FxHashSet::default();
    for (binding, span) in adds_in_task {
        if waited.contains(&binding) && !added_outside_task.contains(&binding) {
            state
                .sink
                .push(diagnostics::lint::waitgroup_add_in_task(&span));
            add_in_task_spans.insert(span);
        }
    }

    check_manual_waitgroup_go(body, &add_in_task_spans, state);
}

fn collect_waitgroup_calls(
    expression: &Expression,
    placement: TaskPlacement,
    waited: &mut FxHashSet<BindingId>,
    added_outside_task: &mut FxHashSet<BindingId>,
    adds_in_task: &mut Vec<(BindingId, Span)>,
) {
    match expression {
        Expression::Function { .. } | Expression::Lambda { .. } => return,
        Expression::Task { expression, .. } => {
            collect_waitgroup_calls(
                expression,
                TaskPlacement::InsideTask,
                waited,
                added_outside_task,
                adds_in_task,
            );
            return;
        }
        Expression::Call {
            expression: callee,
            args,
            span,
            ..
        } => match waitgroup_method(callee) {
            Some(("Wait", binding)) if placement == TaskPlacement::OutsideTask => {
                waited.insert(binding);
            }
            Some(("Add", binding))
                if args
                    .first()
                    .is_some_and(|delta| !is_nonpositive_literal(delta)) =>
            {
                if placement == TaskPlacement::InsideTask {
                    adds_in_task.push((binding, *span));
                } else {
                    added_outside_task.insert(binding);
                }
            }
            _ => {}
        },
        _ => {}
    }

    expression.for_each_child(|child| {
        collect_waitgroup_calls(child, placement, waited, added_outside_task, adds_in_task)
    });
}

fn check_manual_waitgroup_go(
    expression: &Expression,
    add_in_task_spans: &FxHashSet<Span>,
    state: &FileVisitState,
) {
    match expression {
        Expression::Function { .. } | Expression::Lambda { .. } => return,
        Expression::Block { items, .. }
        | Expression::TryBlock { items, .. }
        | Expression::RecoverBlock { items, .. } => {
            for pair in items.windows(2) {
                let Some((binding, span)) = add_one_call(&pair[0]) else {
                    continue;
                };
                let Expression::Task {
                    expression: task_body,
                    ..
                } = &pair[1]
                else {
                    continue;
                };
                if !add_in_task_spans.contains(&span) && task_only_signals_done(task_body, binding)
                {
                    state
                        .sink
                        .push(diagnostics::lint::manual_waitgroup_go(&span));
                }
            }
        }
        _ => {}
    }

    expression.for_each_child(|child| check_manual_waitgroup_go(child, add_in_task_spans, state));
}

fn add_one_call(expression: &Expression) -> Option<(BindingId, Span)> {
    let Expression::Call {
        expression: callee,
        args,
        spread: None,
        span,
        ..
    } = expression
    else {
        return None;
    };
    let ("Add", binding) = waitgroup_method(callee)? else {
        return None;
    };
    let [delta] = args.as_slice() else {
        return None;
    };
    matches!(
        delta.unwrap_parens(),
        Expression::Literal { literal: Literal::Integer { value, .. }, .. } if *value == 1
    )
    .then_some((binding, *span))
}

fn task_only_signals_done(task_body: &Expression, binding: BindingId) -> bool {
    let items: &[Expression] = match task_body {
        Expression::Block { items, .. } => items,
        other => slice::from_ref(other),
    };

    let mut done: Option<(usize, bool)> = None;
    for (index, item) in items.iter().enumerate() {
        let (call, deferred) = match item {
            Expression::Defer { expression, .. } => (expression.as_ref(), true),
            other => (other, false),
        };
        if !is_done_call(call, binding) {
            continue;
        }
        if done.is_some() {
            return false;
        }
        done = Some((index, deferred));
    }

    let Some((index, deferred)) = done else {
        return false;
    };
    if items[..index].iter().any(has_early_exit_or_defer) {
        return false;
    }
    if !deferred && index + 1 != items.len() {
        return false;
    }
    mention_count(task_body, binding) == 1
}

fn is_done_call(expression: &Expression, binding: BindingId) -> bool {
    let Expression::Call {
        expression: callee,
        args,
        spread: None,
        ..
    } = expression
    else {
        return false;
    };
    args.is_empty() && waitgroup_method(callee) == Some(("Done", binding))
}

fn has_early_exit_or_defer(expression: &Expression) -> bool {
    match expression {
        Expression::Function { .. } | Expression::Lambda { .. } | Expression::Task { .. } => {
            return false;
        }
        Expression::Return { .. }
        | Expression::Break { .. }
        | Expression::Continue { .. }
        | Expression::Propagate { .. }
        | Expression::Defer { .. } => return true,
        _ => {}
    }

    expression
        .children()
        .into_iter()
        .any(has_early_exit_or_defer)
}

fn mention_count(expression: &Expression, binding: BindingId) -> usize {
    let own = usize::from(matches!(
        expression,
        Expression::Identifier {
            resolution: IdentifierResolution::Binding(id),
            ..
        } if *id == binding
    ));

    let mut count = own;
    expression.for_each_child(|child| count += mention_count(child, binding));
    count
}

pub(super) fn waitgroup_method(callee: &Expression) -> Option<(&str, BindingId)> {
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return None;
    };
    let Expression::Identifier {
        resolution: IdentifierResolution::Binding(binding),
        ..
    } = receiver.unwrap_parens()
    else {
        return None;
    };
    if !is_waitgroup(&receiver.get_type()) {
        return None;
    }
    Some((member.as_str(), *binding))
}

fn is_waitgroup(ty: &Type) -> bool {
    ty.strip_refs().get_qualified_id() == Some("go:sync.WaitGroup")
}

fn is_nonpositive_literal(delta: &Expression) -> bool {
    match delta.unwrap_parens() {
        Expression::Literal {
            literal: Literal::Integer { value, .. },
            ..
        } => *value == 0,
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => matches!(
            expression.unwrap_parens(),
            Expression::Literal { literal: Literal::Integer { value, .. }, .. } if *value != 0
        ),
        _ => false,
    }
}
