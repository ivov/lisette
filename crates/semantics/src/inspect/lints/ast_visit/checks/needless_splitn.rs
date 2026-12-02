use super::helpers::{expression_text, signed_integer_literal};
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

pub(crate) fn check_needless_splitn(expression: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        span,
        ..
    } = expression
    else {
        return;
    };

    let [subject, sep, count] = args.as_slice() else {
        return;
    };

    if signed_integer_literal(count.unwrap_parens()).is_none_or(|value| value >= 0) {
        return;
    }

    let Expression::DotAccess {
        expression: namespace,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return;
    };

    let replacement_method = match member.as_str() {
        "SplitN" => "Split",
        "SplitAfterN" => "SplitAfter",
        _ => return,
    };

    if namespace.get_type().as_import_namespace() != Some("go:strings") {
        return;
    }

    let (Some(namespace_text), Some(subject_text), Some(sep_text), Some(count_text)) = (
        expression_text(state.source(), namespace),
        expression_text(state.source(), subject),
        expression_text(state.source(), sep),
        expression_text(state.source(), count),
    ) else {
        return;
    };

    let original = format!("{namespace_text}.{member}({subject_text}, {sep_text}, {count_text})");
    let replacement = format!("{namespace_text}.{replacement_method}({subject_text}, {sep_text})");
    state.sink.push(
        diagnostics::lint::needless_splitn(span, member.as_str(), &original, &replacement)
            .with_fix(Fix::new(
                format!("Replace with `{replacement}`"),
                Edit::replacement(*span, replacement.clone()),
            )),
    );
}
