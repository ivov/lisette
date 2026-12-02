use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

use super::helpers::{is_zero_literal, method_call};

pub(crate) fn check_unnecessary_first_then_check(expression: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        span,
        ..
    } = expression
    else {
        return;
    };
    if !args.is_empty() {
        return;
    }
    let Expression::DotAccess {
        expression: get_call,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return;
    };
    let needs_negation = match member.as_str() {
        "is_some" => true,
        "is_none" => false,
        _ => return,
    };

    let Some((slice, get_args, _)) = method_call(get_call.unwrap_parens(), "get") else {
        return;
    };
    let [index] = get_args else {
        return;
    };
    if !is_zero_literal(index.unwrap_parens()) {
        return;
    }
    if !slice.get_type().is_slice() {
        return;
    }

    let Some(slice_text) = slice.as_dotted_path() else {
        return;
    };
    let replacement = if needs_negation {
        format!("!{slice_text}.is_empty()")
    } else {
        format!("{slice_text}.is_empty()")
    };

    state.sink.push(
        diagnostics::lint::unnecessary_first_then_check(span, &replacement).with_fix(Fix::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(*span, replacement.clone()),
        )),
    );
}
