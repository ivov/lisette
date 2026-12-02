use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Pattern};

use super::helpers::expression_text;

pub(crate) fn check_let_and_return(expression: &Expression, state: &FileVisitState) {
    let Expression::Block { items, .. } = expression else {
        return;
    };

    let [.., binding_statement, tail] = items.as_slice() else {
        return;
    };

    let Expression::Let {
        binding,
        value: bound_value,
        mode,
        span,
        ..
    } = binding_statement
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

    let Pattern::Identifier { identifier, .. } = &binding.pattern else {
        return;
    };

    let Expression::Identifier { value, .. } = tail else {
        return;
    };

    if value != identifier {
        return;
    }

    let mut diagnostic = diagnostics::lint::let_and_return(span);
    if let Some(value_text) = expression_text(state.source(), bound_value) {
        let edit_span = span.merge(tail.get_span());
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Replace with `{value_text}`"),
            Edit::replacement(edit_span, value_text.to_string()),
        ));
    }
    state.sink.push(diagnostic);
}
