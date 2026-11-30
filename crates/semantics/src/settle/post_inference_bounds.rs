use std::mem;

use syntax::types::Type;

use crate::declare::Declarer;
use crate::infer::core::context::InferCtx;
use crate::model::facts::GenericBoundOrigin;
use crate::model::store::Store;
use crate::task::TaskState;
use crate::types::bounds::{bound_display_name, bound_implied, nested_type_obligations};
use crate::types::comparability::BuiltinBound;

pub fn check_post_inference_bounds(state: &mut TaskState, store: &Store) {
    check_pending_interface_bounds(state, store);
    check_resolved_generic_obligations(state, store);
}

fn check_resolved_generic_obligations(state: &mut TaskState, store: &Store) {
    let obligations = mem::take(&mut state.facts.deferred.generic_bounds);
    let mut unresolved = Vec::new();
    let mut seen = rustc_hash::FxHashSet::default();

    for obligation in obligations {
        // Frozen facts may come from workers with different type-variable tables.
        let argument = store.peel_alias(&obligation.argument);
        let required = store.peel_alias(&obligation.required);
        let key = (obligation.span, argument.clone(), required.clone());
        let builtin = required
            .get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id);
        // An `Unknown` might satisfy other bounds, but its zero is always nil.
        let unknown_defeats_evidence =
            store.contains_unknown(&argument) && builtin != Some(BuiltinBound::Zeroable);
        if !seen.insert(key)
            || argument.contains_error()
            || unknown_defeats_evidence
            || required.contains_error()
        {
            continue;
        }
        if argument.has_unbound_variables() {
            unresolved.push(obligation);
            continue;
        }
        if let GenericBoundOrigin::Construction {
            enclosing_return_type: Some(return_type),
            ..
        } = &obligation.origin
            && return_type_declares_obligation(store, return_type, &argument, &required)
        {
            continue;
        }
        if let Type::Parameter(parameter) = &argument {
            let available = obligation
                .available_bounds
                .iter()
                .find(|(name, _)| name == parameter)
                .map_or(&[][..], |(_, bounds)| bounds.as_slice());
            if !bound_implied(store, available, &required) {
                let required_name = bound_display_name(store, &required);
                state.sink.push(diagnostics::infer::missing_bound_on_param(
                    parameter,
                    &required_name,
                    obligation.span,
                ));
            }
            continue;
        }

        if builtin == Some(BuiltinBound::Zeroable) {
            Declarer::new(state).check_zeroable_argument(
                store,
                &argument,
                obligation.span,
                &obligation.available_bounds,
                &obligation.package_id,
            );
            continue;
        }
        if let Some(builtin) = builtin {
            let equals_hint = match &obligation.origin {
                GenericBoundOrigin::Construction {
                    name,
                    has_equals_method: true,
                    ..
                } => Some(diagnostics::infer::EquatableFieldHint {
                    type_name: name.as_str(),
                    param_name: obligation.param_name.as_str(),
                }),
                _ => None,
            };
            Declarer::new(state).check_builtin_bound_argument(
                store,
                &argument,
                builtin,
                obligation.span,
                equals_hint,
            );
        } else {
            InferCtx::new(state, store).check_concrete_bound(
                &argument,
                &required,
                &obligation.span,
            );
        }
    }

    state.facts.deferred.generic_bounds = unresolved;
}

fn check_pending_interface_bounds(state: &mut TaskState, store: &Store) {
    let pending = mem::take(&mut state.pending.post_inference_bound_checks);
    let mut seen = rustc_hash::FxHashSet::default();
    let mut ctx = InferCtx::new(state, store);
    for (argument, required, span) in pending {
        if seen.insert((span, argument.clone(), required.clone())) {
            ctx.check_concrete_bound(&argument, &required, &span);
        }
    }
}

fn return_type_declares_obligation(
    store: &Store,
    return_type: &Type,
    argument: &Type,
    required: &Type,
) -> bool {
    nested_type_obligations(store, return_type)
        .into_iter()
        .any(|applied| {
            applied.argument == *argument && bound_implied(store, &[applied.required], required)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::facts::GenericBoundObligation;
    use crate::settle::freeze::FreezeFolder;
    use syntax::ast::Span;
    use syntax::types::Symbol;

    fn nominal(id: &str, params: Vec<Type>) -> Type {
        Type::Nominal {
            id: Symbol::from_raw(id),
            params,
            writable: false,
        }
    }

    #[test]
    fn frozen_worker_obligations_do_not_resolve_in_the_coordinators_environment() {
        let store = Store::new();
        let mut coordinator = TaskState::for_package("main");
        let mut worker = coordinator.worker_seed().spawn();
        let Type::Var { id, .. } = worker.new_type_var() else {
            unreachable!()
        };
        let argument = Type::Var {
            id,
            hint: Some("T".into()),
        };
        worker
            .facts
            .deferred
            .generic_bounds
            .push(GenericBoundObligation {
                argument: argument.clone(),
                required: nominal("prelude.Comparable", vec![]),
                span: Span::dummy(),
                package_id: "worker".into(),
                param_name: "T".into(),
                available_bounds: vec![],
                origin: GenericBoundOrigin::FunctionReference {
                    name: "identity".into(),
                    is_call: false,
                },
            });
        FreezeFolder::new(&worker.env, &store).freeze_facts(&mut worker.facts);

        let Type::Var { id, .. } = coordinator.new_type_var() else {
            unreachable!()
        };
        coordinator.env.bind(id, Type::int());
        coordinator.absorb_outputs(vec![worker.into_output()]);

        check_post_inference_bounds(&mut coordinator, &store);

        let obligations = &coordinator.facts.deferred.generic_bounds;
        assert_eq!(obligations.len(), 1);
        assert_eq!(obligations[0].argument, argument);
    }
}
