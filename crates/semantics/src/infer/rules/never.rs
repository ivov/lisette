use diagnostics::LisetteDiagnostic;
use syntax::ast::{Expression, Span};
use syntax::program::{CalleeName, CheckedCallee};
use syntax::types::Type;

use crate::infer::core::context::InferCtx;
use crate::infer::rules::callee::callee_label;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::types::inhabitance::{InhabitanceCache, is_inhabited};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nesting {
    Root,
    Operand,
    Value,
}

impl Nesting {
    pub(crate) fn is_subexpression(self) -> bool {
        self != Self::Root
    }
}

impl InferCtx<'_> {
    pub(crate) fn check_never_operand(&mut self, inferred: &Expression) {
        if let Expression::Call { span, .. } = inferred.unwrap_parens()
            && inferred.get_type().resolve_in(&self.env).is_never()
        {
            self.sink
                .push(diagnostics::infer::never_call_in_expression(*span));
        }
    }

    pub(crate) fn check_deferred_never(&mut self, deferred: &Expression) {
        if matches!(deferred.unwrap_parens(), Expression::Call { .. })
            && deferred.get_type().resolve_in(&self.env).is_never()
        {
            self.sink
                .push(diagnostics::infer::defer_never_returns(deferred.get_span()));
        }
    }

    pub(crate) fn check_assert_type_has_values(&mut self, return_ty: &Type, span: Span) {
        let resolved_return = return_ty.resolve_in(&self.env);
        let Some(asserted_ty) = resolved_return.inner() else {
            return;
        };
        let asserted_ty = asserted_ty.resolve_in(&self.env);
        if !has_values(self.store, &asserted_ty) {
            self.sink
                .push(diagnostics::infer::assert_type_without_values(
                    &asserted_ty,
                    span,
                ));
        }
    }
}

pub(crate) fn type_argument_without_values(
    store: &Store,
    callee: &Expression,
    checked: &CheckedCallee,
    declared: Option<&Type>,
) -> Option<LisetteDiagnostic> {
    let name = checked.name.as_ref()?;
    if name.is_go() {
        let argument = checked
            .type_arguments
            .types()
            .find(|argument| !has_values(store, argument))?;
        return Some(diagnostics::infer::go_type_argument_without_values(
            argument,
            &callee_label(callee),
            checked.span,
        ));
    }
    if !name.is_prelude() {
        return None;
    }
    let CalleeName::Method(method) = name else {
        return None;
    };
    let Some(Type::Forall { vars, body }) = declared else {
        return None;
    };
    let Type::Function(function) = body.as_ref() else {
        return None;
    };
    function
        .params
        .iter()
        .filter_map(|param| match &param.ty {
            Type::Function(callback) => match callback.return_type.as_ref() {
                Type::Parameter(result) if vars.contains(result) => {
                    checked.type_arguments.get(result)
                }
                _ => None,
            },
            _ => None,
        })
        .any(|argument| !has_values(store, argument))
        .then(|| {
            diagnostics::infer::never_callback_result(
                &format!("{}.{}", method.owner.last_segment(), method.name),
                checked.span,
            )
        })
}

fn has_values(store: &Store, ty: &Type) -> bool {
    is_inhabited(ty, store, &mut InhabitanceCache::new())
}
