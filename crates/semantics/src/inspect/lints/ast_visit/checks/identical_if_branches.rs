use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

use super::helpers::{expressions_equivalent, is_empty_block, is_side_effect_free};

pub(crate) fn check_identical_if_branches(expression: &Expression, state: &FileVisitState) {
    let Expression::If {
        condition,
        consequence,
        alternative,
        span,
        ..
    } = expression
    else {
        return;
    };
    let Some(alternative) = alternative.as_deref() else {
        return;
    };

    if matches!(
        alternative,
        Expression::If { .. } | Expression::IfLet { .. }
    ) {
        return;
    }

    if is_empty_block(consequence) || is_empty_block(alternative) {
        return;
    }

    if !is_side_effect_free(condition) {
        return;
    }

    if !expressions_equivalent(consequence, alternative) {
        return;
    }

    state
        .sink
        .push(diagnostics::lint::identical_if_branches(span));
}
