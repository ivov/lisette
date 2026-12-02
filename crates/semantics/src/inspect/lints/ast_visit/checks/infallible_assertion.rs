use crate::inspect::walk::FileVisitState;
use syntax::ast::{Binding, Expression, Pattern};

use super::helpers::bool_literal;

pub(crate) fn check_infallible_assertion(expression: &Expression, state: &FileVisitState) {
    if !state.is_test() || !establishes_test_context(expression) {
        return;
    }
    expression.for_each_child(|child| {
        check_assertions_in(child, state);
    });
}

fn check_assertions_in(expression: &Expression, state: &FileVisitState) {
    if let Expression::Assert {
        expression: operand,
        span,
        ..
    } = expression
        && bool_literal(operand.unwrap_parens()) == Some(true)
    {
        state
            .sink
            .push(diagnostics::lint::infallible_assertion(span));
    }
    if matches!(
        expression,
        Expression::Function { .. } | Expression::Lambda { .. }
    ) && establishes_test_context(expression)
    {
        return;
    }
    expression.for_each_child(|child| {
        check_assertions_in(child, state);
    });
}

fn establishes_test_context(expression: &Expression) -> bool {
    match expression {
        Expression::Function {
            attributes, params, ..
        } => {
            attributes.iter().any(|attribute| attribute.name == "test")
                || params.iter().any(is_test_context_param)
        }
        Expression::Lambda { params, .. } => params.iter().any(is_test_context_param),
        _ => false,
    }
}

fn is_test_context_param(param: &Binding) -> bool {
    matches!(&param.pattern, Pattern::Identifier { identifier, .. } if identifier != "_")
        && param.ty.is_test_context()
}
