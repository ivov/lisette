use std::mem;

use ecow::EcoString;
use syntax::ast::Span;
use syntax::types::{Type, unqualified_name};

use crate::declare::Declarer;
use crate::infer::core::context::InferCtx;
use crate::model::facts::obligations::{GenericBoundObligation, GenericBoundOrigin};
use crate::model::store::Store;
use crate::task::{TaskState, WrittenTypeArguments};
use crate::types::bounds::{
    apply_bounds, bound_display_name, bound_implied, bound_needs_obligation, nested_applied_bounds,
};
use crate::types::comparability::BuiltinBound;

pub fn check_post_inference_bounds(state: &mut TaskState, store: &Store) {
    let written = mem::take(&mut state.pending.written_type_arguments);
    let package_id = state.cursor.package_id().to_string();
    for obligation in written_type_argument_bounds(store, written, &package_id) {
        state.facts.add_generic_bound_obligation(obligation);
    }
    check_resolved_generic_obligations(state, store);
    for map_key in mem::take(&mut state.pending.bound_map_keys) {
        with_available_bounds(state, &map_key.available_bounds, map_key.span, |state| {
            Declarer::new(state).check_map_key_comparable(
                store,
                &map_key.key,
                map_key.span,
                map_key.in_typedef_file,
            );
        });
    }
}

fn with_available_bounds(
    state: &mut TaskState,
    available_bounds: &[(EcoString, Vec<Type>)],
    span: Span,
    f: impl FnOnce(&mut TaskState),
) {
    state.scopes.push();
    for (parameter, bounds) in available_bounds {
        state.scopes.insert_type_param(parameter, span);
        for bound in bounds {
            state.put_parameter_bound_in_scope(parameter, bound.clone());
        }
    }
    f(state);
    state.scopes.pop();
}

fn check_resolved_generic_obligations(state: &mut TaskState, store: &Store) {
    let obligations = state.facts.take_generic_bound_obligations();
    let mut unresolved = Vec::new();
    let mut seen = rustc_hash::FxHashSet::default();

    for obligation in obligations {
        let argument = store.unaliased(&obligation.argument).into_type();
        let required = store.unaliased(&obligation.required).into_type();
        let key = (obligation.span, argument.clone(), required.clone());
        let builtin = required
            .get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id);
        if !seen.insert(key) || argument.contains_error() || required.contains_error() {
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
            && return_type_implies_bound(store, return_type, &argument, &required)
        {
            continue;
        }
        if let Type::Parameter(parameter) = &argument {
            check_parameter_bound(state, store, &obligation, parameter, &required);
            continue;
        }

        with_available_bounds(
            state,
            &obligation.available_bounds,
            obligation.span,
            |state| {
                if builtin == Some(BuiltinBound::Zeroable) {
                    Declarer::new(state).check_zeroable_argument(
                        store,
                        &argument,
                        obligation.span,
                        &obligation.available_bounds,
                        &obligation.package_id,
                    );
                } else if let Some(builtin) = builtin {
                    let equals_hint = match &obligation.origin {
                        GenericBoundOrigin::Construction {
                            name,
                            has_equals_method: true,
                            ..
                        }
                        | GenericBoundOrigin::Written {
                            name,
                            has_equals_method: true,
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
            },
        );
    }

    for obligation in unresolved {
        state.facts.add_generic_bound_obligation(obligation);
    }
}

fn check_parameter_bound(
    state: &mut TaskState,
    store: &Store,
    obligation: &GenericBoundObligation,
    parameter: &str,
    required: &Type,
) {
    let available = obligation
        .available_bounds
        .iter()
        .find(|(name, _)| name == parameter)
        .map_or(&[][..], |(_, bounds)| bounds.as_slice());
    if !available.iter().any(Type::contains_error) && !bound_implied(store, available, required) {
        let required_name = bound_display_name(store, required);
        state.sink.push(match &obligation.origin {
            GenericBoundOrigin::Written { name, .. } => {
                diagnostics::infer::missing_transitive_bound(
                    parameter,
                    &required_name,
                    name,
                    obligation.span,
                )
            }
            _ => diagnostics::infer::missing_bound_on_param(
                parameter,
                &required_name,
                obligation.span,
            ),
        });
    }
}

fn return_type_implies_bound(
    store: &Store,
    return_type: &Type,
    argument: &Type,
    required: &Type,
) -> bool {
    nested_applied_bounds(store, return_type)
        .into_iter()
        .any(|applied| {
            applied.argument == *argument && bound_implied(store, &[applied.required], required)
        })
}

fn written_type_argument_bounds(
    store: &Store,
    written: Vec<WrittenTypeArguments>,
    package_id: &str,
) -> Vec<GenericBoundObligation> {
    let mut obligations = Vec::new();
    for position in written {
        let Some(definition) = store.get_definition(&position.definition) else {
            continue;
        };
        let generics = definition.body.generics().unwrap_or_default();
        let origin = GenericBoundOrigin::Written {
            name: unqualified_name(&position.definition).into(),
            has_equals_method: store.definition_has_equals_method(&position.definition),
        };
        for applied in apply_bounds(generics, &position.arguments) {
            if applied.required.get_qualified_id() == Some(position.definition.as_str())
                || applied.required.contains_error()
                || !bound_needs_obligation(store, &applied.required)
            {
                continue;
            }
            let argument = store.unaliased(&applied.argument).into_type();
            if argument.contains_error() || argument.has_unbound_variables() {
                continue;
            }
            let span = match &argument {
                Type::Parameter(name) => position
                    .parameter_spans
                    .iter()
                    .find(|(parameter, _)| parameter == name)
                    .map_or(position.span, |(_, span)| *span),
                _ => position.span,
            };
            obligations.push(GenericBoundObligation {
                argument: applied.argument,
                required: applied.required,
                span,
                package_id: package_id.to_string(),
                param_name: applied.parameter_name,
                available_bounds: position.available_bounds.clone(),
                origin: origin.clone(),
            });
        }
    }
    obligations
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::facts::obligations::GenericBoundObligation;
    use crate::settle::freeze::FreezeFolder;
    use syntax::ast::Span;
    use syntax::types::Symbol;

    fn nominal(id: &str, params: Vec<Type>) -> Type {
        Type::Nominal {
            id: Symbol::from_raw(id),
            params: params.into(),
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
            .add_generic_bound_obligation(GenericBoundObligation {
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

        let obligations = &coordinator.facts.package_obligations().generic_bounds;
        assert_eq!(obligations.len(), 1);
        assert_eq!(obligations[0].argument, argument);
    }
}
