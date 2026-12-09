use crate::task::TypeEnv;
use crate::types::comparability::never_comparable_reason;
use diagnostics::infer;
use rustc_hash::FxHashSet;
use syntax::ast::{Expression, Span};
use syntax::program::{CallOperation, Definition};
use syntax::resolution::NativeTypeKind;
use syntax::types::{CompoundKind, Symbol, Type, TypeKind};

use crate::inspect::walk::{ClaimKind, FileVisitState};

pub(super) fn check(expression: &Expression, state: &mut FileVisitState) {
    let constructs_map = |expression: &Expression| {
        matches!(
            state.facts.selections().call_operation(expression),
            Some(CallOperation::NativeConstructor {
                kind: NativeTypeKind::Map,
                ..
            })
        )
    };

    match expression {
        Expression::Let { binding, value, .. } => {
            if binding.annotation.is_some()
                && let Expression::Call { span, .. } = value.as_ref()
                && constructs_map(value)
            {
                state.claim(ClaimKind::MapKey, *span);
            }
        }
        Expression::Call { ty, span, .. } if constructs_map(expression) => {
            if state.is_claimed(ClaimKind::MapKey, span) {
                return;
            }
            check_map_key_comparable(state, ty, *span, &mut FxHashSet::default());
        }
        Expression::TypeAlias { ty, annotation, .. } => {
            check_map_key_comparable(state, ty, annotation.get_span(), &mut FxHashSet::default());
        }
        _ => {}
    }
}

fn check_map_key_comparable(
    state: &mut FileVisitState,
    ty: &Type,
    span: Span,
    expanding: &mut FxHashSet<Symbol>,
) -> bool {
    let alias_head = match ty.kind() {
        TypeKind::Nominal { id, .. }
            if state
                .store
                .get_definition(id.as_str())
                .is_some_and(Definition::is_type_alias) =>
        {
            Some(id.clone())
        }
        _ => None,
    };

    if let Some(id) = &alias_head
        && !expanding.insert(id.clone())
    {
        return ty
            .get_type_params()
            .unwrap_or_default()
            .iter()
            .any(|child| check_map_key_comparable(state, child, span, expanding));
    }
    let reported = if let Some((CompoundKind::Map, args)) = ty.as_compound()
        && let Some(key_ty) = args.first()
        && let Some(reason) =
            never_comparable_reason(&TypeEnv::default(), state.store, key_ty, &mut |_| false)
    {
        state
            .sink
            .push(infer::non_comparable_map_key(key_ty, reason, span));
        true
    } else {
        ty.children()
            .any(|child| check_map_key_comparable(state, child, span, expanding))
    };
    if let Some(id) = alias_head {
        expanding.remove(&id);
    }
    reported
}
