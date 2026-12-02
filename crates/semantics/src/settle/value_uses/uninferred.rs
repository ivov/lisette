use crate::settle::value_uses::Finalizer;
use syntax::ast::Span;
use syntax::types::{Type, TypeVarId};

pub(super) struct Uninferred {
    pub(super) span: Span,
    pub(super) variables: Vec<TypeVarId>,
    pub(super) kind: UninferredKind,
}

#[derive(Clone, Copy)]
pub(super) enum UninferredKind {
    Closure,
    Value,
}

fn collect_variables(ty: &Type, variables: &mut Vec<TypeVarId>) {
    if let Type::Var { id, .. } = ty {
        variables.push(*id);
    }
    for child in ty.children() {
        collect_variables(child, variables);
    }
}

/// Whether `ty` holds an inference variable that inference left unsolved, or a type that never entered inference.
/// An instantiated type parameter that no use constrains is an unconstrained type argument instead.
pub(super) fn is_unresolved(ty: &Type) -> bool {
    matches!(ty, Type::Var { hint: None, .. } | Type::Uninferred)
        || ty.children().into_iter().any(is_unresolved)
}

impl Finalizer<'_> {
    pub(super) fn not_inferred(
        &mut self,
        span: Span,
        ty: &Type,
        kind: UninferredKind,
        reason: &'static str,
    ) {
        let mut variables = Vec::new();
        collect_variables(ty, &mut variables);
        if !variables.is_empty() {
            self.uninferred.push(Uninferred {
                span,
                variables,
                kind,
            });
        } else if is_unresolved(ty) {
            self.fail(span, reason);
        }
    }
}
