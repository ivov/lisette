use syntax::ast::Expression;

use crate::inspect::walk::FileVisitState;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::Assignment { target, span, .. } = expression
        && has_map_field_in_chain(target)
    {
        state
            .sink
            .push(diagnostics::infer::map_field_chain_assignment(*span));
    }
}

fn has_map_field_in_chain(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::DotAccess { expression, .. } => {
            is_map_indexed_access(expression) || has_map_field_in_chain(expression)
        }
        _ => false,
    }
}

fn is_map_indexed_access(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::IndexedAccess { expression, .. } => expression.get_type().is_map(),
        _ => false,
    }
}
