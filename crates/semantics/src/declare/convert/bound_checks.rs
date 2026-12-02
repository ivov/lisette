use crate::declare::Declarer;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::task::scopes::MapKeyObligation;
use crate::types::comparability::{
    BuiltinBound, never_comparable_reason, never_comparable_reason_with_bounds,
    not_comparable_reason_with_bounds,
};
use crate::types::zero::{self, MapZero, NoZeroReason};
use syntax::EcoString;
use syntax::ast::{Annotation, Span, StructFields};
use syntax::program::DefinitionBody;
use syntax::types::Type;

impl Declarer<'_> {
    pub(crate) fn recover_undeclared_impl_type_parameters(&mut self, annotation: &Annotation) {
        let Annotation::Constructor {
            name: receiver_name,
            params,
            ..
        } = annotation
        else {
            return;
        };

        let undeclared: Vec<_> = params
            .iter()
            .filter_map(|param| {
                let Annotation::Constructor {
                    name,
                    params: sub_params,
                    span: param_span,
                    ..
                } = param
                else {
                    return None;
                };

                if sub_params.is_empty()
                    && name.len() == 1
                    && name.chars().next().is_some_and(|c| c.is_uppercase())
                    && !self.scopes.has_type_param(name)
                {
                    Some((name.to_string(), *param_span))
                } else {
                    None
                }
            })
            .collect();

        for (name, param_span) in &undeclared {
            self.scopes.insert_type_param(name, *param_span);
            self.sink
                .push(diagnostics::infer::undeclared_impl_type_param(
                    name,
                    *param_span,
                    receiver_name,
                ));
        }
    }

    pub(crate) fn check_map_key_comparable(
        &mut self,
        store: &Store,
        key_ty: &Type,
        span: Span,
        in_typedef_file: bool,
    ) {
        let resolved = key_ty.resolve_in(&self.env);

        if !in_typedef_file && store.resolves_to_unknown(&resolved) {
            self.sink.push(diagnostics::infer::unknown_as_map_key(span));
            return;
        }

        if let Some(reason) = never_comparable_reason(&self.env, store, &resolved) {
            self.sink.push(diagnostics::infer::non_comparable_map_key(
                &resolved, reason, span,
            ));
            return;
        }
        if in_typedef_file {
            return;
        }

        self.check_missing_map_key_bounds(store, &resolved, span);
    }

    fn check_missing_map_key_bounds(&mut self, store: &Store, key_ty: &Type, span: Span) {
        let mut missing = Vec::new();
        let resolved = key_ty.resolve_in(&self.env);
        let _ =
            never_comparable_reason_with_bounds(&self.env, store, &resolved, &mut |parameter| {
                if !self.type_param_satisfies_bound(parameter, BuiltinBound::Comparable) {
                    missing.push(parameter.to_string());
                }
                true
            });
        missing.sort_unstable();
        missing.dedup();
        for parameter in missing {
            self.sink
                .push(diagnostics::infer::missing_map_key_bound(&parameter, span));
        }
    }

    pub(crate) fn check_map_key_obligations(&mut self, store: &Store) {
        for obligation in self.scopes.take_map_key_obligations() {
            match obligation {
                MapKeyObligation::Comparable { key, span } => {
                    let resolved = key.resolve_in(&self.env);
                    if !store.resolves_to_unknown(&resolved) {
                        let in_typedef_file = self.in_typedef_file(store);
                        self.check_map_key_comparable(store, &resolved, span, in_typedef_file);
                    }
                }
                MapKeyObligation::Bounds { key, span } => {
                    self.check_missing_map_key_bounds(store, &key, span);
                }
            }
        }
    }

    pub(crate) fn check_builtin_bound_argument(
        &mut self,
        store: &Store,
        argument: &Type,
        required: BuiltinBound,
        span: Span,
        equals_hint: Option<diagnostics::infer::EquatableFieldHint<'_>>,
    ) {
        let resolved = store.unaliased(&argument.resolve_in(&self.env)).into_type();
        if resolved.is_variable() || resolved.contains_error() {
            return;
        }
        if let Type::Parameter(parameter) = &resolved {
            if !self.type_param_satisfies_bound(parameter, required) {
                self.sink.push(diagnostics::infer::missing_bound_on_param(
                    parameter,
                    required.label(),
                    span,
                ));
            }
            return;
        }

        match required {
            BuiltinBound::Comparable => {
                let mut missing_parameter = None;
                let reason = not_comparable_reason_with_bounds(
                    &self.env,
                    store,
                    &resolved,
                    &mut |parameter| {
                        let satisfied =
                            self.type_param_satisfies_bound(parameter, BuiltinBound::Comparable);
                        if !satisfied && missing_parameter.is_none() {
                            missing_parameter = Some(parameter.to_string());
                        }
                        satisfied
                    },
                );
                if let Some(parameter) = missing_parameter {
                    self.sink.push(diagnostics::infer::missing_bound_on_param(
                        &parameter,
                        required.label(),
                        span,
                    ));
                } else if let Some(reason) = reason {
                    self.sink.push(diagnostics::infer::not_comparable_bound(
                        reason,
                        equals_hint,
                        span,
                    ));
                }
            }
            BuiltinBound::Ordered if !store.satisfies_ordered_constraint(&resolved) => {
                self.sink
                    .push(diagnostics::infer::not_orderable_bound(span));
            }
            BuiltinBound::Ordered => {}
            BuiltinBound::Zeroable => {
                let param_bounds = self.visible_parameter_bounds();
                let from_package = self.cursor.package_id().to_string();
                self.check_zeroable_argument(store, &resolved, span, &param_bounds, &from_package);
            }
        }
    }

    pub(crate) fn check_zeroable_argument(
        &mut self,
        store: &Store,
        resolved: &Type,
        span: Span,
        param_bounds: &[(EcoString, Vec<Type>)],
        from_package: &str,
    ) {
        if let Err(no_zero) =
            zero::has_zero_in_scope(store, resolved, from_package, MapZero::Nil, param_bounds)
        {
            let chain: Vec<&str> = no_zero.chain.iter().map(EcoString::as_str).collect();
            let struct_name = match resolved {
                Type::Nominal { id, .. }
                    if !chain.is_empty()
                        && matches!(
                            store.get_definition(id.as_str()).map(|d| &d.body),
                            Some(DefinitionBody::Struct {
                                fields: StructFields::Record(_),
                                ..
                            })
                        ) =>
                {
                    Some(id.last_segment().to_string())
                }
                _ => None,
            };
            let cause = match (&no_zero.reason, &struct_name) {
                (NoZeroReason::NilMap, Some(struct_name)) => {
                    diagnostics::infer::NotZeroableCause::NilMapField { struct_name }
                }
                _ => no_zero.cause(),
            };
            self.sink.push(diagnostics::infer::not_zeroable_bound(
                &no_zero.leaf_ty.stringify(),
                &chain,
                cause,
                span,
            ));
        }
    }
}
