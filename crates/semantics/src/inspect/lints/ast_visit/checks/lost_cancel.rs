use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use syntax::ast::{Expression, Pattern};
use syntax::types::Type;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Let { binding, value, .. } = expression else {
        return;
    };
    if !originates_from_call(value) {
        return;
    }
    check_slot(&binding.pattern, &binding.ty, state);
}

fn originates_from_call(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Call { .. } => true,
        Expression::DotAccess { expression, .. } => originates_from_call(expression),
        _ => false,
    }
}

fn check_slot(pattern: &Pattern, ty: &Type, state: &FileVisitState) {
    match pattern {
        Pattern::Tuple { elements, .. } => {
            if let Type::Tuple(types) = ty
                && elements.len() == types.len()
            {
                for (element, element_ty) in elements.iter().zip(types) {
                    check_slot(element, element_ty, state);
                }
            }
        }
        Pattern::WildCard { span } if contains_cancel_func(ty, state) => {
            state.sink.push(diagnostics::lint::lost_cancel(span));
        }
        Pattern::Identifier { span, .. }
            if contains_cancel_func(ty, state)
                && state
                    .facts
                    .bindings()
                    .values()
                    .any(|binding| binding.span == *span && !binding.used) =>
        {
            state.sink.push(diagnostics::lint::lost_cancel(span));
        }
        _ => {}
    }
}

fn contains_cancel_func(ty: &Type, state: &FileVisitState<'_>) -> bool {
    is_cancel_func(state.store, ty)
        || matches!(ty, Type::Tuple(elements) if elements.iter().any(|ty| contains_cancel_func(ty, state)))
        || state
            .store
            .underlying_type(ty)
            .is_some_and(|underlying| contains_cancel_func(&underlying, state))
}

fn is_cancel_func(store: &Store, ty: &Type) -> bool {
    fn is_cancel_id(id: Option<&str>) -> bool {
        matches!(
            id,
            Some("go:context.CancelFunc" | "go:context.CancelCauseFunc")
        )
    }
    if store.unaliased(ty).is_ref() {
        is_cancel_id(ty.strip_refs().get_qualified_id())
    } else {
        is_cancel_id(ty.get_qualified_id())
    }
}
