use crate::inspect::lints::span_edit::statement_deletion;
use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, IdentifierResolution, Pattern};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Let {
        binding,
        value,
        mode,
        span,
        ..
    } = expression
    else {
        return;
    };

    if mode.else_block().is_some() {
        return;
    }

    if binding.is_mutable() {
        return;
    }

    if binding.annotation.is_some() {
        return;
    }

    let Pattern::Identifier {
        identifier,
        span: new_span,
        ..
    } = &binding.pattern
    else {
        return;
    };

    let Expression::Identifier {
        value: rhs_name,
        resolution: IdentifierResolution::Binding(outer_id),
        ..
    } = value.as_ref()
    else {
        return;
    };

    if rhs_name != identifier {
        return;
    }

    let outer_is_stable = state
        .facts
        .bindings()
        .get(outer_id)
        .is_some_and(|b| !b.kind.is_mutable() && b.mutation.is_none());
    if !outer_is_stable {
        return;
    }

    let new_is_plain_use = state
        .facts
        .bindings()
        .values()
        .any(|b| b.span == *new_span && b.used && b.mutation.is_none());
    if !new_is_plain_use {
        return;
    }

    let deletion = statement_deletion(state.source(), *span);
    state
        .sink
        .push(lint::redundant_rebinding(span, identifier).fix(Fix::new(
            "Remove the redundant rebinding",
            Edit::deletion(deletion),
        )));
}
