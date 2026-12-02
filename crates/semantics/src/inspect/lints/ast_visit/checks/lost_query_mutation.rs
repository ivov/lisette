use syntax::ast::Expression;

use crate::inspect::walk::FileVisitState;

const MUTATING_METHODS: &[&str] = &["Set", "Add", "Del"];

pub(crate) fn check_lost_query_mutation(expression: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        span,
        ..
    } = expression
    else {
        return;
    };

    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return;
    };

    if !MUTATING_METHODS.contains(&member.as_str()) {
        return;
    }

    let Expression::Call {
        expression: query_callee,
        ..
    } = receiver.unwrap_parens()
    else {
        return;
    };

    let Expression::DotAccess {
        expression: url,
        member: query_member,
        ..
    } = query_callee.unwrap_parens()
    else {
        return;
    };

    if query_member != "Query" {
        return;
    }

    let url_ty = state
        .store
        .unaliased(&url.get_type().strip_refs())
        .into_type();
    if url_ty.strip_refs().get_qualified_id() != Some("go:net/url.URL") {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::lost_query_mutation(span, member));
}
