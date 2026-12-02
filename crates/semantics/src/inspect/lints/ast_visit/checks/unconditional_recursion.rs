use crate::inspect::walk::{FileVisitState, FunctionRole};
use std::iter;
use syntax::ast::{BinaryOperator, Expression, LetMode, MatchArm, Span};
use syntax::program::resolved_callee;
use syntax::types::{Symbol, Type};

pub(super) fn check_unconditional_recursion(
    expression: &Expression,
    state: &FileVisitState,
    role: FunctionRole,
) {
    let Expression::Function { name, body, .. } = expression else {
        return;
    };
    let Some(body) = body.definition() else {
        return;
    };
    let own_name = match role {
        FunctionRole::Free => Symbol::from_parts(state.package_id(), name),
        FunctionRole::ImplMethod { type_name } => {
            Symbol::from_parts(state.package_id(), type_name).with_segment(name)
        }
        FunctionRole::InterfaceMethod { .. } => return,
    };

    if let Flow::SelfCall(span) = scan(body, own_name.as_str()) {
        state
            .sink
            .push(diagnostics::lint::unconditional_recursion(&span, name));
    }
}

#[derive(Clone, Copy)]
enum Flow {
    SelfCall(Span),
    Blocked,
    Continues,
}

fn scan(expression: &Expression, own_name: &str) -> Flow {
    match expression {
        Expression::Block { items, .. } => scan_sequence(items.iter(), own_name),
        Expression::Identifier { .. } | Expression::Unit { .. } | Expression::Lambda { .. } => {
            Flow::Continues
        }
        Expression::Literal { .. } | Expression::Tuple { .. } => {
            scan_sequence(expression.children().into_iter(), own_name)
        }
        Expression::Let { value, mode, .. } => sequence(scan(value, own_name), || {
            if matches!(mode, LetMode::Plain) {
                Flow::Continues
            } else {
                Flow::Blocked
            }
        }),
        Expression::Call {
            expression: callee,
            args,
            spread,
            ty,
            span,
            ..
        } => {
            let operands = iter::once(callee.as_ref())
                .chain(args)
                .chain(spread.as_deref());
            sequence(scan_sequence(operands, own_name), || {
                if resolved_callee(callee)
                    .is_some_and(|callee| callee.qualified_name() == *own_name)
                {
                    Flow::SelfCall(*span)
                } else if returns_to_caller(ty) {
                    Flow::Continues
                } else {
                    Flow::Blocked
                }
            })
        }
        Expression::Binary {
            operator: BinaryOperator::And | BinaryOperator::Or,
            left,
            right,
            ..
        } => sequence(scan(left, own_name), || skippable(scan(right, own_name))),
        Expression::Binary { .. }
        | Expression::Unary { .. }
        | Expression::Paren { .. }
        | Expression::Cast { .. }
        | Expression::Reference { .. }
        | Expression::DotAccess { .. }
        | Expression::IndexedAccess { .. }
        | Expression::Range { .. } => scan_sequence(expression.children().into_iter(), own_name),
        Expression::StructCall { .. } | Expression::Assignment { .. } => {
            scan_unordered(expression.children().into_iter(), own_name)
        }
        Expression::Return { expression, .. }
        | Expression::Propagate { expression, .. }
        | Expression::Assert { expression, .. } => {
            sequence(scan(expression, own_name), || Flow::Blocked)
        }
        Expression::If {
            condition,
            consequence,
            alternative,
            ..
        } => sequence(scan(condition, own_name), || match alternative {
            Some(alternative) => join(scan(consequence, own_name), scan(alternative, own_name)),
            None => skippable(scan(consequence, own_name)),
        }),
        Expression::IfLet {
            scrutinee,
            consequence,
            alternative,
            ..
        } => sequence(scan(scrutinee, own_name), || {
            match alternative.expression() {
                Some(alternative) => join(scan(consequence, own_name), scan(alternative, own_name)),
                None => skippable(scan(consequence, own_name)),
            }
        }),
        Expression::Match { subject, arms, .. } => {
            sequence(scan(subject, own_name), || scan_arms(arms, own_name))
        }
        Expression::While { condition, .. } => {
            sequence(scan(condition, own_name), || Flow::Blocked)
        }
        Expression::WhileLet { scrutinee, .. } => {
            sequence(scan(scrutinee, own_name), || Flow::Blocked)
        }
        Expression::For { iterable, .. } => sequence(scan(iterable, own_name), || Flow::Blocked),
        Expression::Defer { expression, .. } | Expression::Task { expression, .. } => {
            scan_defer_or_task_operands(expression, own_name)
        }
        _ => Flow::Blocked,
    }
}

fn scan_defer_or_task_operands(expression: &Expression, own_name: &str) -> Flow {
    match expression.unwrap_parens() {
        Expression::Call {
            expression: callee,
            args,
            spread,
            ..
        } => {
            let operands = iter::once(callee.as_ref())
                .chain(args)
                .chain(spread.as_deref());
            scan_sequence(operands, own_name)
        }
        Expression::Block { .. } => Flow::Continues,
        _ => Flow::Blocked,
    }
}

fn scan_arms(arms: &[MatchArm], own_name: &str) -> Flow {
    let mut joined: Option<Flow> = None;
    for arm in arms {
        if let Some(guard) = &arm.guard
            && !matches!(scan(guard, own_name), Flow::Continues)
        {
            return Flow::Blocked;
        }
        let flow = scan(&arm.expression, own_name);
        joined = Some(match joined {
            Some(accumulated) => join(accumulated, flow),
            None => flow,
        });
    }
    joined.unwrap_or(Flow::Blocked)
}

fn scan_sequence<'a>(items: impl Iterator<Item = &'a Expression>, own_name: &str) -> Flow {
    let mut flow = Flow::Continues;
    for item in items {
        flow = sequence(flow, || scan(item, own_name));
        if !matches!(flow, Flow::Continues) {
            break;
        }
    }
    flow
}

fn scan_unordered<'a>(items: impl Iterator<Item = &'a Expression>, own_name: &str) -> Flow {
    let mut self_call = None;
    for item in items {
        match scan(item, own_name) {
            Flow::Continues => continue,
            Flow::Blocked => return Flow::Blocked,
            Flow::SelfCall(span) => {
                self_call.get_or_insert(span);
            }
        }
    }
    match self_call {
        Some(span) => Flow::SelfCall(span),
        None => Flow::Continues,
    }
}

fn sequence(first: Flow, rest: impl FnOnce() -> Flow) -> Flow {
    match first {
        Flow::Continues => rest(),
        flow => flow,
    }
}

fn join(left: Flow, right: Flow) -> Flow {
    match (left, right) {
        (Flow::Blocked, _) | (_, Flow::Blocked) => Flow::Blocked,
        (Flow::SelfCall(span), Flow::SelfCall(_)) => Flow::SelfCall(span),
        _ => Flow::Continues,
    }
}

fn skippable(flow: Flow) -> Flow {
    join(flow, Flow::Continues)
}

fn returns_to_caller(ty: &Type) -> bool {
    !ty.is_never() && !ty.contains_error()
}
