use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Literal};

use super::helpers::expression_text;

pub(crate) fn check_redundant_trim_guard(expression: &Expression, state: &FileVisitState) {
    let (Expression::Block { items, .. }
    | Expression::TryBlock { items, .. }
    | Expression::RecoverBlock { items, .. }) = expression
    else {
        return;
    };

    let Some((_, statements)) = items.split_last() else {
        return;
    };

    for statement in statements {
        check_trim_guard(statement, state);
    }
}

fn check_trim_guard(statement: &Expression, state: &FileVisitState) {
    let Expression::If {
        condition,
        consequence,
        alternative: None,
        span,
        ..
    } = statement
    else {
        return;
    };

    let Some(guard) = two_argument_namespace_call(condition) else {
        return;
    };
    let (is_prefix, expected_trim) = match guard.member {
        "HasPrefix" => (true, "TrimPrefix"),
        "HasSuffix" => (false, "TrimSuffix"),
        _ => return,
    };

    let Expression::Block { items, .. } = consequence.as_ref() else {
        return;
    };
    let [
        assignment @ Expression::Assignment {
            target,
            value,
            compound_operator: None,
            ..
        },
    ] = items.as_slice()
    else {
        return;
    };

    let Some(target_id) = target.binding_id() else {
        return;
    };
    if guard.subject.binding_id() != Some(target_id) {
        return;
    }

    let Some(trim) = two_argument_namespace_call(value) else {
        return;
    };
    if trim.member != expected_trim || trim.subject.binding_id() != Some(target_id) {
        return;
    }
    if !same_affix(guard.affix, trim.affix) {
        return;
    }

    if !is_strings_namespace(guard.namespace) || !is_strings_namespace(trim.namespace) {
        return;
    }

    let (Some(namespace), Some(replacement), Some(if_statement_text)) = (
        expression_text(state.source(), trim.namespace),
        expression_text(state.source(), assignment),
        expression_text(state.source(), statement),
    ) else {
        return;
    };

    if if_statement_text.contains("//") {
        return;
    }

    state.sink.push(
        diagnostics::lint::redundant_trim_guard(span, namespace, is_prefix, replacement).with_fix(
            Fix::new(
                format!("Replace with `{replacement}`"),
                Edit::replacement(*span, replacement.to_string()),
            ),
        ),
    );
}

struct TwoArgumentNamespaceCall<'a> {
    namespace: &'a Expression,
    member: &'a str,
    subject: &'a Expression,
    affix: &'a Expression,
}

fn two_argument_namespace_call(expression: &Expression) -> Option<TwoArgumentNamespaceCall<'_>> {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    let [subject, affix] = args.as_slice() else {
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
    Some(TwoArgumentNamespaceCall {
        namespace,
        member: member.as_str(),
        subject,
        affix,
    })
}

fn is_strings_namespace(namespace: &Expression) -> bool {
    namespace.get_type().as_import_namespace() == Some("go:strings")
}

fn same_affix(first: &Expression, second: &Expression) -> bool {
    if let Some(id) = first.binding_id() {
        return second.binding_id() == Some(id);
    }
    matches!(
        (first.unwrap_parens(), second.unwrap_parens()),
        (
            Expression::Literal {
                literal: left @ Literal::String { .. },
                ..
            },
            Expression::Literal {
                literal: right @ Literal::String { .. },
                ..
            },
        ) if left == right
    )
}
