use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Literal, Span};

const MATCH_FUNCTIONS: &[&str] = &["Match", "MatchString", "MatchReader"];

pub(crate) fn check_regexp_in_loop(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Loop { body, .. } | Expression::For { body, .. } => {
            check_per_iteration_code(body, state)
        }
        Expression::While {
            condition, body, ..
        } => {
            check_per_iteration_code(condition, state);
            check_per_iteration_code(body, state);
        }
        Expression::WhileLet {
            scrutinee, body, ..
        } => {
            check_per_iteration_code(scrutinee, state);
            check_per_iteration_code(body, state);
        }
        _ => {}
    }
}

fn check_per_iteration_code(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Function { .. }
        | Expression::Lambda { .. }
        | Expression::Loop { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. } => {}
        Expression::For { iterable, .. } => check_per_iteration_code(iterable, state),
        _ => {
            if let Some(span) = recompiled_pattern_span(expression) {
                state.sink.push(diagnostics::lint::regexp_in_loop(span));
            }
            expression.for_each_child(|child| {
                check_per_iteration_code(child, state);
            });
        }
    }
}

fn recompiled_pattern_span(call: &Expression) -> Option<&Span> {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = call
    else {
        return None;
    };
    let Expression::DotAccess {
        expression: namespace,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return None;
    };
    if !MATCH_FUNCTIONS.contains(&member.as_str()) {
        return None;
    }
    if namespace.get_type().as_import_namespace() != Some("go:regexp") {
        return None;
    }
    match args.first().map(Expression::unwrap_parens) {
        Some(Expression::Literal {
            literal: Literal::String { .. },
            span,
            ..
        }) => Some(span),
        _ => None,
    }
}
