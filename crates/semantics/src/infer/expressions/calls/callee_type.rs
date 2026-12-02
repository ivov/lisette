use crate::infer::core::context::InferCtx;
use crate::infer::core::unify::BoundSite;
use crate::infer::expressions::calls::single_argument_name;
use crate::infer::rules::callee;
use crate::task::EnvResolve;
use ecow::EcoString;
use std::sync::Arc;
use syntax::ast::{Annotation, CallTypeArguments, Expression, Span};
use syntax::types::{
    Bound, CompoundKind, FunctionParameter, SubstitutionMap, Symbol, Type, substitute,
};

pub(super) struct CallSignature {
    pub(super) parameters: Vec<FunctionParameter>,
    pub(super) variadic: Option<VariadicParameter>,
    pub(super) return_type: Type,
    pub(super) bounds: Vec<Bound>,
}

pub(super) struct VariadicParameter {
    pub(super) parameter: FunctionParameter,
    pub(super) first_index: usize,
    pub(super) writable: bool,
}

fn receiver_inferred_prefix_count(body: &Type, vars: &[EcoString]) -> usize {
    let Type::Function(f) = body else {
        return 0;
    };
    let Some(self_param) = f.params.first() else {
        return 0;
    };
    let self_ty = self_param.ty.strip_refs();
    vars.iter()
        .take_while(|var| self_ty.contains_type(&Type::Parameter((*var).clone())))
        .count()
}

impl InferCtx<'_> {
    pub(super) fn get_generic_param_names(&self, expression: &Expression) -> Vec<String> {
        if let Expression::Identifier { value, .. } = expression
            && let Some(ty) = self.scopes.lookup_value(value)
        {
            return match ty {
                Type::Forall { vars, .. } => vars.iter().map(|s| s.to_string()).collect(),
                _ => vec![],
            };
        }
        vec![]
    }

    pub(super) fn resolve_callee_forall_type(
        &self,
        expression: &Expression,
        type_args: &[Annotation],
    ) -> Type {
        if type_args.is_empty() {
            return expression.get_type();
        }
        self.declared_callee_type(expression)
    }

    pub(super) fn declared_callee_type(&self, expression: &Expression) -> Type {
        let store = self.store;
        match expression {
            Expression::Identifier { value, .. } => self
                .lookup_type(store, value)
                .unwrap_or_else(|| expression.get_type()),
            Expression::DotAccess {
                expression: receiver,
                member,
                ..
            } => {
                let receiver_ty = receiver.get_type().resolve_in(&self.env);

                if let Some(method) = self.method_of_type(store, &receiver_ty.strip_refs(), member)
                {
                    return method.method.ty;
                }

                let stripped = receiver_ty.strip_refs();
                if let Type::Nominal { id, .. } = &stripped {
                    let qualified = id.with_segment(member);
                    if let Some(definition) = store.get_definition(&qualified) {
                        return definition.ty.clone();
                    }
                }

                if let Some(package_id) = stripped.as_import_namespace() {
                    let qualified = Symbol::from_parts(package_id, member);
                    if let Some(definition) = store.get_definition(&qualified) {
                        return definition.ty.clone();
                    }
                }

                expression.get_type()
            }
            _ => expression.get_type(),
        }
    }

    pub(super) fn is_generic_callee(&self, expression: &Expression) -> bool {
        matches!(self.declared_callee_type(expression), Type::Forall { .. })
    }

    pub(super) fn instantiate_callee_type(
        &mut self,
        forall_ty: &Type,
        type_args: &[Annotation],
        callee_expression: &Expression,
        span: &Span,
    ) -> (Type, CallTypeArguments) {
        let store = self.store;
        let Type::Forall { vars, body } = forall_ty else {
            if !type_args.is_empty() && !forall_ty.resolve_in(&self.env).is_error() {
                self.sink.push(diagnostics::infer::type_args_on_non_generic(
                    type_args.len(),
                    *span,
                ));
            }
            let (instantiated, _) = self.instantiate(forall_ty);
            return (
                instantiated.resolve_in(&self.env),
                CallTypeArguments::none(),
            );
        };

        if type_args.is_empty() {
            let (instantiated, _) = self.instantiate(forall_ty);
            return (
                instantiated.resolve_in(&self.env),
                CallTypeArguments::none(),
            );
        }

        let declared_param_count = match body.as_ref() {
            Type::Function(f) => f.params.len(),
            _ => 0,
        };
        let is_receiver_method = matches!(callee_expression, Expression::DotAccess { .. })
            && declared_param_count > callee_expression.get_type().param_count();
        let receiver_generics_count = if is_receiver_method {
            receiver_inferred_prefix_count(body, vars)
        } else {
            0
        };

        let method_only_count = vars.len().saturating_sub(receiver_generics_count);
        let is_full_arity = type_args.len() == vars.len();
        let is_method_only_arity =
            receiver_generics_count > 0 && type_args.len() == method_only_count;

        let mut resolved_args: Vec<(Annotation, Type)> = Vec::new();
        let mut instantiated = if is_method_only_arity {
            let mut map: SubstitutionMap = SubstitutionMap::default();
            for var in &vars[..receiver_generics_count] {
                map.insert(var.clone(), self.new_type_var());
            }
            for (var, ann) in vars[receiver_generics_count..].iter().zip(type_args.iter()) {
                let arg_ty = self.declarer().convert_to_type(store, ann, span);
                resolved_args.push((ann.clone(), arg_ty.clone()));
                map.insert(var.clone(), arg_ty);
            }
            substitute(body, &map)
        } else {
            let (instantiated, args) = self
                .declarer()
                .instantiate_from_annotations(store, vars, body, type_args, span);
            resolved_args = args;
            instantiated
        };

        let resolved_types = resolved_args
            .iter()
            .map(|(_, ty)| ty.clone())
            .collect::<Vec<_>>();
        if !is_full_arity && !is_method_only_arity {
            let vars_as_str: Vec<String> = vars.iter().map(|s| s.to_string()).collect();
            let reported = self
                .sink
                .report(diagnostics::infer::generics_arity_mismatch(
                    &vars_as_str,
                    type_args,
                    &resolved_types,
                    *span,
                ));
            // A wrong count gives no reliable mapping from arguments to parameters.
            let map: SubstitutionMap = vars
                .iter()
                .map(|var| (var.clone(), Type::Error(reported)))
                .collect();
            instantiated = substitute(body, &map);
        }

        if let Expression::DotAccess { expression, .. } = callee_expression {
            let receiver_ty = expression.get_type().resolve_in(&self.env);

            // Only strip the receiver param for instance methods (which have `self`).
            // Instance methods: `as_instance_method` already stripped `self` from
            // the callee type, so the Forall body has one more param than the callee.
            // Static methods and package free functions: no `self`, param counts match.
            let callee_params = callee_expression
                .get_type()
                .resolve_in(&self.env)
                .param_count();
            let instantiated_params = instantiated.param_count();
            let has_receiver = instantiated_params > callee_params;

            if has_receiver
                && let Type::Function(ref mut f) = instantiated
                && !f.params.is_empty()
            {
                let f = Arc::make_mut(f);
                let receiver_param = f.remove_receiver();
                let receiver_ty_stripped = receiver_ty.strip_refs();
                if receiver_param.is_ref() && !receiver_ty.is_ref() {
                    if let Some(inner) = receiver_param.inner() {
                        self.unify(&inner, &receiver_ty_stripped, span);
                    }
                } else {
                    self.unify(&receiver_param, &receiver_ty_stripped, span);
                }
            }
        }

        // Write the substituted type back onto the callee node so its type (and
        // hover) reflects explicit type arguments, as an inferred call already does.
        let callee_ty = callee_expression.get_type();
        for (inferred, explicit) in callee_ty.get_bounds().iter().zip(instantiated.get_bounds()) {
            let _ = self.try_unify(&inferred.generic, &explicit.generic, span);
        }
        self.unify(&instantiated, &callee_ty, span);

        (instantiated, CallTypeArguments::resolved(resolved_args))
    }

    pub(super) fn extract_call_signature(
        &mut self,
        callee_ty: Type,
        args: &[Expression],
        callee_expression: &Expression,
    ) -> CallSignature {
        let arg_count = args.len();
        let callee_ty = callee_ty.resolve_in(&self.env);
        let bounds = callee_ty.get_bounds().to_vec();
        let function_ty = self.store.resolve_to_function_type(&callee_ty);
        let is_variadic = function_ty.as_ref().and_then(Type::is_variadic);

        let (parameters, variadic, return_type) = match self.extract_function_type(&callee_ty) {
            Some((mut params, return_type)) => {
                let variadic = is_variadic.map(|variadic_ty| {
                    let parameter = params
                        .pop()
                        .expect("variadic function has a trailing parameter");
                    let writable = parameter.ty.resolve_in(&self.env).is_writable();
                    let first_index = params.len();
                    while params.len() < arg_count {
                        params.push(parameter.with_type(variadic_ty.clone()));
                    }
                    VariadicParameter {
                        parameter: parameter.with_type(variadic_ty),
                        first_index,
                        writable,
                    }
                });
                (params, variadic, return_type)
            }
            None if callee_ty.is_variable() => {
                let parameters: Vec<_> = (0..arg_count)
                    .map(|_| FunctionParameter::new(self.new_type_var()))
                    .collect();
                let return_type = self.new_type_var();
                let function_ty =
                    Type::function(parameters.clone(), vec![], Box::new(return_type.clone()));
                self.unify(&callee_ty, &function_ty, &callee_expression.get_span());
                (parameters, None, return_type)
            }
            None if let Type::Error(reported) = callee_ty.resolve_in(&self.env) => {
                let parameters = (0..arg_count)
                    .map(|_| FunctionParameter::new(Type::Error(reported)))
                    .collect();
                (parameters, None, Type::Error(reported))
            }
            None => {
                let reported = self.sink.report(diagnostics::infer::not_callable(
                    &callee_ty,
                    callee::names_type(self.store, callee_expression),
                    single_argument_name(args),
                    self.store.underlying_type(&callee_ty).is_some(),
                    callee_expression.get_span(),
                ));
                let parameters = (0..arg_count)
                    .map(|_| FunctionParameter::new(Type::Error(reported)))
                    .collect();
                (parameters, None, Type::Error(reported))
            }
        };

        CallSignature {
            parameters,
            variadic,
            return_type,
            bounds,
        }
    }

    fn extract_function_type(&self, ty: &Type) -> Option<(Vec<FunctionParameter>, Type)> {
        let fn_type = |ty: &Type| -> Option<(Vec<FunctionParameter>, Type)> {
            if let Type::Function(f) = ty {
                Some((f.params.clone(), (*f.return_type).clone()))
            } else {
                None
            }
        };

        fn_type(ty).or_else(|| {
            self.store
                .resolve_to_function_type(ty)
                .and_then(|resolved| fn_type(&resolved))
        })
    }

    pub(super) fn unify_trait_bounds(
        &mut self,
        bounds: &[Bound],
        callee: &Expression,
        callee_name: Option<&str>,
        args: &[Expression],
        fallback_span: &Span,
    ) {
        if bounds.is_empty() {
            return;
        }
        let signature = self.declared_callee_type(callee.unwrap_parens());
        for bound in bounds {
            let resolved_ty = bound.generic.resolve_in(&self.env);
            let span = args
                .iter()
                .find(|arg| arg.get_type().resolve_in(&self.env) == resolved_ty)
                .map(|arg| arg.get_span())
                .unwrap_or_else(|| *fallback_span);
            let parameter_hint = signature.as_function_type().and_then(|function| {
                function.params.iter().find_map(|parameter| {
                    let ty = self.store.unaliased(&parameter.ty).into_type();
                    matches!(
                        ty.as_compound(),
                        Some((CompoundKind::Ref, [Type::Parameter(name)]))
                            if *name == bound.param_name
                    )
                    .then_some(diagnostics::infer::BoundParameterHint {
                        generic: &bound.param_name,
                        parameter: Some(parameter),
                    })
                })
            });
            self.check_bound(
                bound,
                &span,
                BoundSite::Call { callee_name },
                parameter_hint,
            );
        }
    }
}
