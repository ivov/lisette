use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

pub(super) fn check_exit_after_defer(expression: &Expression, state: &FileVisitState) {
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

    check_exit_calls(body, PrecedingDefer::Absent, state);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrecedingDefer {
    Absent,
    Present,
}

fn check_exit_calls(
    expression: &Expression,
    preceding_defer: PrecedingDefer,
    state: &FileVisitState,
) {
    match expression {
        Expression::Function { .. } | Expression::Lambda { .. } => {}
        Expression::Block { items, .. } => {
            let mut preceding_defer = preceding_defer;
            for item in items {
                check_exit_calls(item, preceding_defer, state);
                if matches!(item, Expression::Defer { .. }) {
                    preceding_defer = PrecedingDefer::Present;
                }
            }
        }
        Expression::Call {
            expression: callee,
            span,
            ..
        } => {
            if preceding_defer == PrecedingDefer::Present && is_os_exit(callee) {
                state.sink.push(diagnostics::lint::exit_after_defer(span));
            }
            for child in expression.children() {
                check_exit_calls(child, preceding_defer, state);
            }
        }
        _ => {
            for child in expression.children() {
                check_exit_calls(child, preceding_defer, state);
            }
        }
    }
}

pub(super) fn is_os_exit(callee: &Expression) -> bool {
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return false;
    };
    member.as_str() == "Exit" && receiver.get_type().as_import_namespace() == Some("go:os")
}
