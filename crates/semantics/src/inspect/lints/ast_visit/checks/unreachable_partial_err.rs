use crate::inspect::walk::FileVisitState;
use syntax::ast::{ConstructorPatternResolution, Expression, Pattern};
use syntax::program::{CallOperation, CalleeName, resolved_callee};
use syntax::types::unqualified_name;

pub(crate) fn check_unreachable_partial_err(expression: &Expression, state: &FileVisitState<'_>) {
    let Expression::IfLet {
        scrutinee,
        pattern:
            Pattern::EnumVariant {
                resolution:
                    ConstructorPatternResolution::EnumVariant {
                        enum_name,
                        variant_name,
                    },
                span,
                ..
            },
        ..
    } = expression
    else {
        return;
    };
    if enum_name != "prelude.Partial" || unqualified_name(variant_name) != "Err" {
        return;
    }
    let Expression::Call {
        expression: callee,
        ty,
        ..
    } = scrutinee.unwrap_parens()
    else {
        return;
    };
    if !matches!(
        state.facts.selections().call_operation(scrutinee),
        Some(CallOperation::Function | CallOperation::BoundMethod { .. })
    ) {
        return;
    }
    let Some(go_callee) = resolved_callee(callee).filter(CalleeName::is_go) else {
        return;
    };
    let unaliased = state.store.unaliased(ty).into_type();
    if !unaliased.is_partial() {
        return;
    }
    let ok_ty = unaliased.ok_type();
    let underlying = state.store.peel_underlying(&ok_ty);
    if underlying.contains_type_parameter()
        || underlying.is_variable()
        || underlying.is_placeholder()
        || state.store.contains_unknown(&ok_ty)
        || state.store.partial_ok_is_nilable(&ok_ty)
    {
        return;
    }
    state.sink.push(diagnostics::lint::unreachable_partial_err(
        span,
        go_callee.last_segment(),
    ));
}
