use crate::infer::core::context::InferCtx;
use crate::infer::core::unify::BoundSite;
use crate::infer::expressions::calls::single_argument_name;
use crate::infer::rules::callee;
use crate::task::EnvResolve;
use diagnostics::infer;
use ecow::EcoString;
use std::sync::Arc;
use syntax::ast::{Annotation, CallTypeArguments, Expression, Span};
use syntax::program::DefinitionBody;
use syntax::resolution::DotAccessResolution;
use syntax::types::{
    Bound, CompoundKind, FunctionParameter, SubstitutionMap, Symbol, Type, TypeKind, TypeScheme,
    substitute,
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
    let TypeKind::Function(f) = body.kind() else {
        return 0;
    };
    let Some(self_param) = f.params.first() else {
        return 0;
    };
    leading_vars_in(&self_param.ty.strip_refs(), vars)
}

fn leading_vars_in(ty: &Type, vars: &[EcoString]) -> usize {
    vars.iter()
        .take_while(|var| ty.contains_type(&Type::parameter((*var).clone())))
        .count()
}

impl InferCtx<'_> {
    pub(super) fn type_param_names_of(&self, expression: &Expression) -> Vec<String> {
        if let Expression::Identifier { value, .. } = expression.unwrap_parens()
            && let Some(scheme) = self.scopes.lookup_value(value)
        {
            return scheme.vars.iter().map(|s| s.to_string()).collect();
        }
        vec![]
    }

    pub(super) fn callee_type_for_instantiation(
        &self,
        expression: &Expression,
        type_args: &[Annotation],
    ) -> TypeScheme {
        if type_args.is_empty() {
            return TypeScheme::mono(expression.get_type());
        }
        self.declared_callee_type(expression)
    }

    pub(super) fn declared_callee_type(&self, expression: &Expression) -> TypeScheme {
        let store = self.store;
        let expression = expression.unwrap_parens();
        match expression {
            Expression::Identifier { value, .. } => self
                .lookup_type(store, value)
                .unwrap_or_else(|| TypeScheme::mono(expression.get_type())),
            Expression::DotAccess { resolution, .. }
                if let Some(definition) = resolution
                    .defined_name()
                    .and_then(|name| store.get_definition(name)) =>
            {
                definition.ty.clone()
            }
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
                if let TypeKind::Nominal { id, .. } = stripped.kind() {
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

                TypeScheme::mono(expression.get_type())
            }
            _ => TypeScheme::mono(expression.get_type()),
        }
    }

    pub(super) fn is_generic_callee(&self, expression: &Expression) -> bool {
        self.declared_callee_type(expression).is_generic()
    }

    pub(super) fn instantiate_callee_type(
        &mut self,
        scheme: &TypeScheme,
        type_args: &[Annotation],
        callee_expression: &Expression,
        span: &Span,
    ) -> (Type, CallTypeArguments) {
        let callee_expression = callee_expression.unwrap_parens();
        let store = self.store;
        if !scheme.is_generic() {
            if !type_args.is_empty() && !scheme.body.resolve_in(&self.env).is_error() {
                self.sink
                    .push(infer::type_arg_on_non_generic(type_args.len(), *span));
            }
            return (scheme.body.resolve_in(&self.env), CallTypeArguments::none());
        }
        let TypeScheme { vars, body } = scheme;

        if type_args.is_empty() {
            let (instantiated, _) = self.instantiate(scheme);
            return (
                instantiated.resolve_in(&self.env),
                CallTypeArguments::none(),
            );
        }

        let declared_param_count = match body.kind() {
            TypeKind::Function(f) => f.params.len(),
            _ => 0,
        };
        let is_receiver_method = matches!(callee_expression, Expression::DotAccess { .. })
            && declared_param_count > callee_expression.get_type().param_count();
        let owner_count = self.fixed_owner_prefix_count(callee_expression, vars);
        let receiver_generics_count = if is_receiver_method {
            receiver_inferred_prefix_count(body, vars)
        } else {
            owner_count
        };

        let method_only_count = vars.len().saturating_sub(receiver_generics_count);
        let is_full_arity = type_args.len() == vars.len() && owner_count == 0;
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
            let vars_as_str: Vec<String> =
                vars[owner_count..].iter().map(|s| s.to_string()).collect();
            let reported = self.sink.report(infer::type_arg_count_mismatch(
                &vars_as_str,
                type_args,
                &resolved_types,
                *span,
            ));
            let map: SubstitutionMap = vars
                .iter()
                .map(|var| (var.clone(), Type::error(reported)))
                .collect();
            instantiated = substitute(body, &map);
        }

        if let Expression::DotAccess { expression, .. } = callee_expression {
            self.unify_explicit_callee_receiver(
                expression,
                callee_expression,
                &mut instantiated,
                span,
            );
        }

        let callee_ty = callee_expression.get_type();
        for (inferred, explicit) in callee_ty.get_bounds().iter().zip(instantiated.get_bounds()) {
            let _ = self.try_unify(&inferred.generic, &explicit.generic, span);
        }
        self.unify(&instantiated, &callee_ty, span);

        (instantiated, CallTypeArguments::resolved(resolved_args))
    }

    fn fixed_owner_prefix_count(&self, callee: &Expression, vars: &[EcoString]) -> usize {
        let Expression::DotAccess {
            expression,
            resolution: DotAccessResolution::StaticMethod { definition, .. },
            ..
        } = callee
        else {
            return 0;
        };
        let owner = self.resolve_type_owner(self.store, expression);
        if !owner.is_some_and(|owner| owner.fixes_arguments) {
            return 0;
        }
        let Some(DefinitionBody::Value {
            impl_receiver: Some(impl_receiver),
            ..
        }) = self.store.get_definition(definition).map(|d| &d.body)
        else {
            return 0;
        };
        leading_vars_in(impl_receiver, vars)
    }

    fn unify_explicit_callee_receiver(
        &mut self,
        receiver: &Expression,
        callee_expression: &Expression,
        instantiated: &mut Type,
        span: &Span,
    ) {
        let receiver_ty = receiver.get_type().resolve_in(&self.env);

        let callee_params = callee_expression
            .get_type()
            .resolve_in(&self.env)
            .param_count();
        let instantiated_params = instantiated.param_count();
        let has_receiver = instantiated_params > callee_params;

        if has_receiver
            && let TypeKind::Function(f) = instantiated.kind_mut()
            && !f.params.is_empty()
        {
            let f = Arc::make_mut(f);
            let receiver_param = f.remove_receiver();
            let receiver_ty_stripped = receiver_ty.strip_refs();
            let receiver_target = if receiver_param.is_ref() && !receiver_ty.is_ref() {
                receiver_param.inner()
            } else {
                Some(receiver_param)
            };
            if let Some(receiver_target) = receiver_target {
                self.unify(&receiver_target, &receiver_ty_stripped, span);
            }
        }
    }

    pub(super) fn infer_call_signature(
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
            None if let TypeKind::Error(reported) = callee_ty.resolve_in(&self.env).into_kind() => {
                let parameters = (0..arg_count)
                    .map(|_| FunctionParameter::new(Type::error(reported)))
                    .collect();
                (parameters, None, Type::error(reported))
            }
            None => {
                let reported = self.sink.report(infer::not_callable(
                    &callee_ty,
                    callee::names_type(self.store, callee_expression),
                    single_argument_name(args),
                    self.store.newtype_underlying(&callee_ty).is_some(),
                    callee_expression.get_span(),
                ));

                let parameters = (0..arg_count)
                    .map(|_| FunctionParameter::new(Type::error(reported)))
                    .collect();
                (parameters, None, Type::error(reported))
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
            if let TypeKind::Function(f) = ty.kind() {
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

    pub(super) fn check_call_bounds(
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
        let signature = self.declared_callee_type(callee);
        for bound in bounds {
            let resolved_ty = bound.generic.resolve_in(&self.env);
            let span = args
                .iter()
                .find(|arg| arg.get_type().resolve_in(&self.env) == resolved_ty)
                .map(|arg| arg.get_span())
                .unwrap_or_else(|| *fallback_span);
            let parameter_hint = signature.body.as_function_type().and_then(|function| {
                function.params.iter().find_map(|parameter| {
                    let ty = &parameter.ty;
                    matches!(
                        ty.as_compound(),
                        Some((CompoundKind::Ref, [parameter]))
                            if matches!(parameter.kind(), TypeKind::Parameter(name) if *name == bound.param_name)
                    )
                    .then_some(infer::BoundParameterHint {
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
