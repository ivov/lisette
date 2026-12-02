use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::Expression;

use super::helpers::{expression_text, expressions_equivalent, is_side_effect_free};

pub(crate) fn check_manual_compound_assignment(expression: &Expression, state: &FileVisitState) {
    let Expression::Assignment {
        target,
        value,
        compound_operator: None,
        span,
        ..
    } = expression
    else {
        return;
    };

    let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = value.unwrap_parens()
    else {
        return;
    };

    let Some(compound_operator_text) = operator.compound_assignment_symbol() else {
        return;
    };

    if !is_side_effect_free(target) || !expressions_equivalent(target, left) {
        return;
    }

    let mut diagnostic =
        diagnostics::lint::manual_compound_assignment(span, compound_operator_text);

    if let (Some(target_text), Some(rhs_text)) = (
        expression_text(state.source(), target),
        expression_text(state.source(), right),
    ) {
        let replacement = format!("{target_text} {compound_operator_text} {rhs_text}");
        diagnostic = diagnostic.with_fix(Fix::new(
            format!("Use `{compound_operator_text}`"),
            Edit::replacement(*span, replacement),
        ));
    }

    state.sink.push(diagnostic);
}
