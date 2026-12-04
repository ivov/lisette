use crate::inspect::walk::FileVisitState;
use crate::types::relate::identical;
use diagnostics::Fix;
use syntax::ast::Expression;

use super::helpers::{expression_text, wrapped_single_arg};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Function { body, .. } => {
            if let Some(body) = body.definition() {
                check_tail_values(body, state);
            }
        }
        Expression::Return {
            expression: value, ..
        } => check_rewrapped_propagation(value, state),
        _ => {}
    }
}

fn check_tail_values(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Block { items, .. } => {
            if let Some(last) = items.last() {
                check_tail_values(last, state);
            }
        }
        Expression::If {
            consequence,
            alternative,
            ..
        } => {
            check_tail_values(consequence, state);
            if let Some(alternative) = alternative {
                check_tail_values(alternative, state);
            }
        }
        Expression::IfLet {
            consequence,
            alternative,
            ..
        } => {
            check_tail_values(consequence, state);
            if let Some(alternative) = alternative.expression() {
                check_tail_values(alternative, state);
            }
        }
        Expression::Match { arms, .. } => {
            for arm in arms {
                check_tail_values(&arm.expression, state);
            }
        }
        other => check_rewrapped_propagation(other, state),
    }
}

fn check_rewrapped_propagation(value: &Expression, state: &FileVisitState) {
    let value = value.unwrap_parens();
    let (wrapper, arg) = if let Some(arg) = wrapped_single_arg(value, "Some") {
        ("Some", arg)
    } else if let Some(arg) = wrapped_single_arg(value, "Ok") {
        ("Ok", arg)
    } else {
        return;
    };

    let Expression::Propagate {
        expression: inner, ..
    } = arg.unwrap_parens()
    else {
        return;
    };

    let wrapped_ty = value.get_type();
    let wrapped_shape = state.store.unaliased(&wrapped_ty);
    let wrapper_matches_type = match wrapper {
        "Some" => wrapped_shape.is_option(),
        _ => wrapped_shape.is_result(),
    };
    if !wrapper_matches_type {
        return;
    }

    if !identical(state.store, &wrapped_ty, &inner.get_type()) {
        return;
    }

    let span = value.get_span();
    let mut diagnostic = diagnostics::lint::unnecessary_question_mark(&span, wrapper);
    if let Some(inner_text) = expression_text(state.source(), inner) {
        diagnostic = diagnostic.with_fix(Fix::replace_with(span, inner_text));
    }
    state.sink.push(diagnostic);
}
