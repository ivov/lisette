use syntax::ast::{BindingId, Expression, IdentifierResolution, UnaryOperator};
use syntax::collections::DenseMap;

use crate::inspect::walk::FileVisitState;
use crate::model::facts::BindingFact;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::While {
        condition, body, ..
    } = expression
        && condition_is_unchanging(condition, state.facts.bindings())
        && !body_has_exit(body)
    {
        state
            .sink
            .push(diagnostics::infer::unchanging_loop_condition(
                &condition.get_span(),
            ));
    }
}

fn condition_is_unchanging(
    condition: &Expression,
    bindings: &DenseMap<BindingId, BindingFact>,
) -> bool {
    let mut references_binding = false;
    is_built_from_unmutated_bindings(condition, bindings, &mut references_binding)
        && references_binding
}

fn is_built_from_unmutated_bindings(
    expression: &Expression,
    bindings: &DenseMap<BindingId, BindingFact>,
    references_binding: &mut bool,
) -> bool {
    match expression {
        Expression::Identifier {
            resolution: IdentifierResolution::Binding(id),
            ..
        } => match bindings.get(id) {
            Some(fact) if fact.mutation.is_none() => {
                *references_binding = true;
                true
            }
            _ => false,
        },
        Expression::Identifier { .. } => false,
        Expression::Literal { .. } => expression
            .children()
            .into_iter()
            .all(|child| is_built_from_unmutated_bindings(child, bindings, references_binding)),
        Expression::Unary {
            operator: UnaryOperator::Deref,
            ..
        } => false,
        Expression::Paren { expression, .. } | Expression::Unary { expression, .. } => {
            is_built_from_unmutated_bindings(expression, bindings, references_binding)
        }
        Expression::Binary { left, right, .. } => {
            is_built_from_unmutated_bindings(left, bindings, references_binding)
                && is_built_from_unmutated_bindings(right, bindings, references_binding)
        }
        _ => false,
    }
}

fn body_has_exit(body: &Expression) -> bool {
    body.contains_break() || contains_function_exit(body, TryContext::Outside)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TryContext {
    Outside,
    InsideTry,
}

fn contains_function_exit(expression: &Expression, try_context: TryContext) -> bool {
    match expression {
        Expression::Return { .. } => true,
        Expression::Propagate {
            expression: inner, ..
        } => try_context == TryContext::Outside || contains_function_exit(inner, try_context),
        Expression::Call { ty, .. } if ty.is_never() => true,
        Expression::Function { .. } | Expression::Lambda { .. } | Expression::Task { .. } => false,
        Expression::TryBlock { items, .. } => items
            .iter()
            .any(|item| contains_function_exit(item, TryContext::InsideTry)),
        _ => expression
            .children()
            .into_iter()
            .any(|child| contains_function_exit(child, try_context)),
    }
}
