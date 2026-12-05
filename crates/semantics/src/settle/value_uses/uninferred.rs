use crate::settle::value_uses::ValueUseChecker;
use syntax::ast::Span;
use syntax::types::{Type, TypeKind, TypeVarId};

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

pub(super) fn has_unhinted_variable_or_uninferred(ty: &Type) -> bool {
    matches!(
        ty.kind(),
        TypeKind::Var { hint: None, .. } | TypeKind::Uninferred
    ) || ty
        .children()
        .into_iter()
        .any(has_unhinted_variable_or_uninferred)
}

impl ValueUseChecker<'_> {
    pub(super) fn collect_uninferred(
        &mut self,
        span: Span,
        ty: &Type,
        kind: UninferredKind,
        reason: &'static str,
    ) {
        if self.error_depth > 0 {
            return;
        }
        let mut variables = Vec::new();
        ty.collect_variables(&mut variables);
        if !variables.is_empty() {
            self.uninferred.push(Uninferred {
                span,
                variables,
                kind,
            });
        } else if has_unhinted_variable_or_uninferred(ty) {
            self.fail(span, reason);
        }
    }
}
