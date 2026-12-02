use crate::inspect::walk::{ClaimKind, FileVisitState};
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

use super::helpers::{contains_jump_or_defer, expression_text, is_postfix_tight};

pub(crate) fn check_redundant_closure_call(expression: &Expression, state: &mut FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        spread,
        type_arguments,
        span,
        ..
    } = expression
    else {
        return;
    };

    if !args.is_empty() || spread.is_some() || !type_arguments.is_empty() {
        return;
    }

    let Expression::Lambda {
        params,
        body,
        return_annotation,
        span: lambda_span,
        ..
    } = callee.unwrap_parens()
    else {
        return;
    };
    if !params.is_empty() {
        return;
    }

    if contains_jump_or_defer(body) {
        return;
    }

    state.claim(ClaimKind::RedundantClosure, *lambda_span);

    let mut diagnostic = diagnostics::lint::redundant_closure_call(span);
    if return_annotation.is_unknown()
        && let Some(inner) = inlinable_value(body)
        && let Some(text) = expression_text(state.source(), inner)
    {
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{text}`"),
            Edit::replacement(*span, text.to_string()),
        ));
    }
    state.sink.push(diagnostic);
}

fn inlinable_value(body: &Expression) -> Option<&Expression> {
    let inner = match body.unwrap_parens() {
        Expression::Block { items, .. } => {
            let [single] = items.as_slice() else {
                return None;
            };
            single.unwrap_parens()
        }
        other => other,
    };
    is_postfix_tight(inner).then_some(inner)
}
