use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use diagnostics::lint;
use syntax::ast::Expression;

use super::helpers::{is_zero_literal, method_call};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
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
    } = callee.as_ref()
    else {
        return;
    };
    let needs_negation = match member.as_str() {
        "is_some" => true,
        "is_none" => false,
        _ => return,
    };

    let Some((slice, get_args, _)) = method_call(get_call, "get") else {
        return;
    };
    let [index] = get_args else {
        return;
    };
    if !is_zero_literal(index) {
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
        lint::unnecessary_first_then_check(span, &replacement)
            .fix(Fix::replace_with(*span, replacement)),
    );
}
