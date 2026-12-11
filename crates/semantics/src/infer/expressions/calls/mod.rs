use crate::infer::core::aliasing::PlaceKey;
use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::infer::core::obligations::callee_label;
use crate::infer::expressions::call_effects::CallKind;
use crate::infer::expressions::calls::arrays::ArrayFromCall;
use crate::infer::expressions::calls::callee_type::{CallSignature, VariadicParameter};
use crate::infer::expressions::calls::constructors::MissingConstructorCall;
use crate::infer::expressions::calls::conversions::InstantiatedCall;
use crate::infer::expressions::qualified_path::{Construction, ConstructorShape};
use crate::infer::rules::callee::{self, TypeConversion};
use crate::infer::rules::names::uninferable_type_params;
use crate::model::facts::obligations::{GenericCallObligation, SliceMakeObligation};
use crate::task::{EnvResolve, TaskState, TypeOwner};
use crate::types::relate;
use diagnostics::infer;
use diagnostics::resolve;
use syntax::ast::{Annotation, CallTypeArguments, Expression, Span, UnaryOperator};
use syntax::package_id::PRELUDE_PREFIX;
use syntax::program::DefinitionBody;
use syntax::resolution::{
    DotAccessResolution, MethodName, NativeTypeKind, ReceiverCoercion, resolved_instantiation,
};
use syntax::types::{
    CompoundKind, ErrorReported, FunctionParameter, SELF_TYPE_NAME, Type, TypeKind, TypeScheme,
    contains_unknown, unqualified_name,
};

use crate::infer::core::context::{InferCtx, UseContext};
use crate::task::scopes::MapKeyObligation;

mod arrays;
mod callee_type;
mod constructors;
mod conversions;

struct QualifiedCall<'a> {
    callee: &'a Expression,
    args: &'a [Expression],
    spread: Option<&'a Expression>,
    type_args: &'a [Annotation],
    span: Span,
}

struct CallSite {
    callee: Expression,
    callee_path: Option<String>,
    call_kind: CallKind,
    writable_receiver: Option<PlaceKey>,
    type_args: Vec<Annotation>,
    type_arguments: CallTypeArguments,
    span: Span,
}

enum CallObligationKind {
    GenericCall,
    SliceMake,
}

impl InferCtx<'_> {
    fn check_call_arity(
        &self,
        parameters: &[FunctionParameter],
        args: &[Expression],
        callee_expression: &Expression,
        span: &Span,
    ) {
        if parameters.len() == args.len() {
            return;
        }
        let expected: Vec<Type> = parameters
            .iter()
            .map(|param| param.ty.resolve_in(&self.env))
            .collect();
        let actual: Vec<Type> = args
            .iter()
            .map(|e| e.get_type().resolve_in(&self.env))
            .collect();
        let type_param_names = self.type_param_names_of(callee_expression);
        let names_a_method = matches!(
            callee_expression.unwrap_parens(),
            Expression::DotAccess {
                resolution: DotAccessResolution::InstanceMethod { .. }
                    | DotAccessResolution::InstanceMethodValue { .. }
                    | DotAccessResolution::StaticMethod { .. },
                ..
            }
        );

        let is_constructor = !names_a_method
            && callee_expression.get_var_name().is_some_and(|name| {
                name.rsplit('.')
                    .next()
                    .is_some_and(|last| last.starts_with(char::is_uppercase))
            });
        let variant_hint = callee_expression
            .get_var_name()
            .filter(|_| is_constructor)
            .and_then(|name| self.local_enum_variant_with_arity(&name, args.len()));
        self.sink.push(infer::arg_count_mismatch(
            &expected,
            &actual,
            &type_param_names,
            is_constructor,
            variant_hint.as_deref(),
            *span,
        ));
    }

    fn local_enum_variant_with_arity(&self, name: &str, arity: usize) -> Option<String> {
        let package = self.store.packages().get(self.cursor.package_id())?;
        package
            .definitions
            .iter()
            .find_map(|(qualified, definition)| {
                let DefinitionBody::Enum { variants, .. } = &definition.body else {
                    return None;
                };
                variants
                    .iter()
                    .any(|variant| {
                        variant.name == name
                            && variant.fields.len() == arity
                            && !variant.fields.is_struct()
                    })
                    .then(|| format!("{}.{name}", unqualified_name(qualified)))
            })
    }

    fn call_callee_path(&self, callee: &Expression) -> Option<String> {
        callee.unwrap_parens().as_dotted_path().filter(|path| {
            path.split_once('.').is_none_or(|(prefix, _)| {
                !self.imports.is_failed(prefix)
                    && (!matches!(prefix, "Array" | "Map" | "Channel")
                        || (self.scopes.lookup_binding_id(prefix).is_none()
                            && self.lookup_qualified_name(self.store, prefix).as_deref()
                                == Some(format!("{PRELUDE_PREFIX}{prefix}").as_str())))
            })
        })
    }

    fn infer_builtin_constructor_call(
        &mut self,
        path: &str,
        call: MissingConstructorCall,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let MissingConstructorCall {
            expression,
            args,
            spread,
            type_args,
        } = call;

        if let Some((owner, _)) = path.split_once('.')
            && let Expression::DotAccess {
                expression: owner_expression,
                ..
            } = expression.unwrap_parens()
        {
            let store = self.store;
            let qualified_owner = format!("{PRELUDE_PREFIX}{owner}");
            self.track_name_usage(store, &qualified_owner, owner, owner_expression.get_span());
        }

        let diagnostic = match path {
            "Array.new" => {
                return self.infer_array_new_call(&expression, args, type_args, span, expected_ty);
            }
            "Array.from" => {
                let call = ArrayFromCall {
                    callee: expression,
                    args,
                    spread,
                    type_args,
                    span,
                };

                return self.infer_array_from_call(call, expected_ty);
            }
            "Map.make" => infer::map_no_make_constructor(span),
            _ => infer::channel_no_make_constructor(span),
        };

        let call = MissingConstructorCall {
            expression,
            args,
            spread,
            type_args,
        };

        self.reject_missing_constructor(diagnostic, call, span)
    }

    fn hint_generic_call_return(
        &mut self,
        callee: &Expression,
        expected_ty: &Type,
        return_ty: &Type,
        span: Span,
    ) {
        if !self.is_generic_callee(callee) {
            return;
        }
        let store = self.store;
        let resolved_expected = expected_ty.resolve_in(&self.env);
        if !resolved_expected.is_variable()
            && (TaskState::is_enum_type(store, &return_ty.resolve_in(&self.env))
                || !contains_unknown(&resolved_expected))
        {
            let peeled = resolved_expected;
            let _ = self.unify_speculatively(|this| this.try_unify(&peeled, return_ty, &span));
        }
    }

    fn record_call_map_key_obligation(
        &mut self,
        call_kind: CallKind,
        resolved_return: &Type,
        expected_is_map: bool,
        span: Span,
    ) {
        let Some((CompoundKind::Map, arguments)) = resolved_return.as_compound() else {
            return;
        };
        let Some(key) = arguments.first() else {
            return;
        };
        let key = key.clone();
        let check = if matches!(
            call_kind,
            CallKind::NativeConstructor(NativeTypeKind::Map)
                | CallKind::NativeMethod(NativeTypeKind::Map)
                | CallKind::NativeMethodIdentifier(NativeTypeKind::Map)
        ) && !expected_is_map
        {
            MapKeyObligation::Comparable { key, span }
        } else {
            MapKeyObligation::Bounds { key, span }
        };
        self.scopes.record_map_key_obligation(check);
    }

    pub(super) fn infer_call(&mut self, call: Expression, expected_ty: &Type) -> Expression {
        let Expression::Call {
            expression,
            args,
            spread,
            type_arguments,
            span,
            ..
        } = call
        else {
            unreachable!("infer_call called with non-Call expression");
        };
        let type_args = type_arguments.into_annotations();
        let callee_path = self.call_callee_path(&expression);

        if let Some(path @ ("Array.new" | "Array.from" | "Map.make" | "Channel.make")) =
            callee_path.as_deref()
        {
            let call = MissingConstructorCall {
                expression,
                args,
                spread,
                type_args,
            };

            return self.infer_builtin_constructor_call(path, call, span, expected_ty);
        }

        let qualified = QualifiedCall {
            callee: &expression,
            args: &args,
            spread: spread.as_deref(),
            type_args: &type_args,
            span,
        };

        if let Some(call) = self.infer_as_method_call(qualified, expected_ty) {
            return call;
        }

        let store = self.store;
        let callee_ty = self.new_type_var();

        let callee_expression = self.with_use_context(UseContext::Callee, |state| {
            state.infer_expression(*expression, &callee_ty)
        });
        let writable_receiver = self.writable_receiver_place(&callee_expression);

        if let Some(reported) =
            self.reject_self_type_arguments(&callee_expression, &type_args, span)
        {
            let call = InstantiatedCall {
                callee: callee_expression,
                callee_ty: Type::error(reported),
                args,
                spread,
                type_arguments: CallTypeArguments::none(),
                span,
            };
            return self.infer_rejected_call(call, reported, expected_ty);
        }

        let scheme = self.callee_type_for_instantiation(&callee_expression, &type_args);
        let (callee_ty, type_arguments) =
            self.instantiate_callee_type(&scheme, &type_args, &callee_expression, &span);

        if let Some(conversion) = callee::type_conversion(store, &callee_expression, &callee_ty) {
            let call = InstantiatedCall {
                callee: callee_expression,
                callee_ty,
                args,
                spread,
                type_arguments,
                span,
            };

            return match conversion {
                TypeConversion::GoFunction(underlying_fn) => {
                    self.infer_type_conversion_call(call, &underlying_fn, expected_ty)
                }
                TypeConversion::FunctionAlias => self.reject_function_alias_call(call, expected_ty),
            };
        }

        let signature = self.infer_call_signature(callee_ty, &args, &callee_expression);
        self.hint_generic_call_return(
            &callee_expression,
            expected_ty,
            &signature.return_type,
            span,
        );
        self.constrain_constructor_call(&callee_expression, expected_ty, &signature.return_type);

        let site = CallSite {
            call_kind: self.classify_call(&callee_expression),
            writable_receiver,
            callee: callee_expression,
            callee_path,
            type_args,
            type_arguments,
            span,
        };

        self.infer_site_call(site, args, spread, signature, expected_ty)
    }

    fn constructor_owner(
        &self,
        callee: &Expression,
    ) -> Option<(TypeOwner, String, Option<String>)> {
        let (owner_expression, member) = match callee.unwrap_parens() {
            identifier @ Expression::Identifier { ty, .. } if ty.is_function() => {
                (identifier, None)
            }
            Expression::DotAccess {
                expression,
                member,
                resolution: DotAccessResolution::EnumVariant { .. },
                ..
            } => (expression.as_ref(), Some(member.to_string())),
            _ => return None,
        };
        let owner = self
            .resolve_type_owner(self.store, owner_expression)
            .filter(|owner| owner.fixes_arguments)?;
        Some((owner, owner_expression.as_dotted_path()?, member))
    }

    fn reject_self_type_arguments(
        &self,
        callee: &Expression,
        type_args: &[Annotation],
        span: Span,
    ) -> Option<ErrorReported> {
        if type_args.is_empty() {
            return None;
        }
        let (owner, owner_path, _) = self.constructor_owner(callee)?;
        (owner_path == SELF_TYPE_NAME).then(|| {
            self.sink.report(resolve::self_type_with_arguments(
                &owner.ty.body.to_string(),
                span,
            ))
        })
    }

    fn constrain_constructor_call(
        &mut self,
        callee: &Expression,
        expected_ty: &Type,
        return_ty: &Type,
    ) {
        let Some((owner, owner_path, member)) = self.constructor_owner(callee) else {
            return;
        };
        self.constrain_construction(
            &owner,
            expected_ty,
            return_ty,
            Construction::new(
                &owner_path,
                member.as_deref(),
                ConstructorShape::Tuple,
                callee.get_span(),
            ),
        );
    }

    fn infer_site_call(
        &mut self,
        mut site: CallSite,
        args: Vec<Expression>,
        spread: Option<Box<Expression>>,
        signature: CallSignature,
        expected_ty: &Type,
    ) -> Expression {
        let CallSignature {
            parameters,
            variadic,
            return_type: return_ty,
            bounds,
        } = signature;

        let store = self.store;
        let span = site.span;
        let variadic_parameter = variadic.as_ref().map(|variadic| &variadic.parameter);
        let (new_args, substring_range_idx) = self.infer_call_argument_list(
            &site,
            args,
            &parameters,
            variadic.as_ref().map(|variadic| variadic.first_index),
        );

        if spread.is_none() || variadic.is_some() {
            self.check_call_arity(&parameters, &new_args, &site.callee, &span);
        }
        self.check_aliased_writable_arguments(
            &new_args,
            &parameters,
            variadic_parameter,
            site.writable_receiver.take(),
        );
        self.check_range_to_for_variadic(&new_args, variadic_parameter);
        if let Some(idx) = substring_range_idx
            && let Some(arg) = new_args.get(idx)
        {
            self.infer_substring_range_arg(arg);
        }

        let callee_is_unresolved = site.callee.get_type().resolve_in(&self.env).is_error();
        let new_spread = spread.map(|spread_expr| {
            self.infer_spread_argument(spread_expr, variadic.as_ref(), callee_is_unresolved, span)
        });

        let return_ty = self.call_return_type(&site, &parameters, &new_args, return_ty);
        let resolved_expected = expected_ty.resolve_in(&self.env);
        let expected_is_map = matches!(
            resolved_expected.as_compound(),
            Some((CompoundKind::Map, _))
        );
        self.unify(expected_ty, &return_ty, &span);
        self.check_call_bounds(
            &bounds,
            &site.callee,
            site.callee_path.as_deref(),
            &new_args,
            &span,
        );

        let resolved_return = return_ty.resolve_in(&self.env);
        self.record_call_map_key_obligation(
            site.call_kind,
            &resolved_return,
            expected_is_map,
            span,
        );
        self.mark_receiver_mutated_by_native_call(&site.callee);
        self.check_native_equality_by_type_path(&site.callee, &new_args);

        let declared_callee_ty = self.declared_callee_type(&site.callee);
        let unfilled_variadic = variadic
            .as_ref()
            .filter(|variadic| new_spread.is_none() && new_args.len() <= variadic.first_index);
        self.record_generic_call_obligations(
            &site,
            &declared_callee_ty,
            &return_ty,
            &resolved_return,
            unfilled_variadic,
        );

        let call_ty = if !expected_ty.is_variable()
            && relate::same_definition(&resolved_expected, &resolved_return)
            && self
                .declarer()
                .wraps_interface_or_go_type(store, expected_ty)
        {
            expected_ty.clone()
        } else {
            return_ty.clone()
        };

        self.check_call_by_kind(&site, &return_ty, &call_ty, &new_args);

        if let Some(operation) = self.select_call_operation(&site.callee, site.call_kind) {
            self.record_native_equality(&site.callee, &operation, &new_args);
            let callee_type_arguments =
                Self::call_type_arguments(&site.callee, &site.type_arguments, &declared_callee_ty);
            self.record_callee(&site.callee, operation, callee_type_arguments);
        }

        let id = self.fresh_expression_id();
        if site.call_kind == CallKind::TupleStructConstructor {
            self.record_positional_fields(id, &call_ty);
        }
        Expression::Call {
            id,
            expression: site.callee.into(),
            args: new_args,
            spread: new_spread.map(Box::new),
            type_arguments: site.type_arguments,
            ty: call_ty,
            span,
        }
    }

    fn infer_call_argument_list(
        &mut self,
        site: &CallSite,
        args: Vec<Expression>,
        parameters: &[FunctionParameter],
        variadic_start: Option<usize>,
    ) -> (Vec<Expression>, Option<usize>) {
        let callee = &site.callee;
        let substring_range_idx =
            self.substring_range_parameter_index(site.call_kind, callee, parameters);
        let new_args = if let Some(idx) = substring_range_idx {
            let mut adjusted = parameters.to_vec();
            adjusted[idx] = adjusted[idx].with_type(self.new_type_var());
            self.infer_call_arguments(args, &adjusted, variadic_start, callee)
        } else if site.call_kind == CallKind::TupleStructConstructor {
            let adjusted = self.tuple_struct_expected_parameters(parameters, &args);
            self.infer_call_arguments(args, &adjusted, variadic_start, callee)
        } else if self.is_rejected_go_type_builtin(callee) {
            self.in_rejected_go_builtin_args(|s| {
                s.infer_call_arguments(args, parameters, variadic_start, callee)
            })
        } else {
            self.infer_call_arguments(args, parameters, variadic_start, callee)
        };

        (new_args, substring_range_idx)
    }

    fn call_return_type(
        &mut self,
        site: &CallSite,
        parameters: &[FunctionParameter],
        args: &[Expression],
        return_ty: Type,
    ) -> Type {
        if site.call_kind == CallKind::TupleStructConstructor {
            let grant = self.tuple_struct_construction_grant(parameters, args);
            if self.apply_construction_grant(site.span, grant) {
                return return_ty.resolve_in(&self.env).make_writable();
            }
            return return_ty;
        }
        if self.variant_constructor_grants_write(&site.callee, parameters) {
            return return_ty.resolve_in(&self.env).make_writable();
        }
        self.writable_native_clone_type(site.call_kind, &site.callee, args)
            .unwrap_or(return_ty)
    }

    fn record_generic_call_obligations(
        &mut self,
        site: &CallSite,
        declared_callee_ty: &TypeScheme,
        return_ty: &Type,
        resolved_return: &Type,
        unfilled_variadic: Option<&VariadicParameter>,
    ) {
        let span = site.span;
        let return_check_recorded = declared_callee_ty.is_generic()
            && site.type_args.is_empty()
            && !TaskState::is_enum_type(self.store, resolved_return);
        if return_check_recorded {
            self.record_call_obligation(return_ty.clone(), span, CallObligationKind::GenericCall);
        }
        if site.type_args.is_empty()
            && let Some(variadic) = unfilled_variadic
            && !(return_check_recorded
                && resolved_return.contains_type(&variadic.parameter.ty.resolve_in(&self.env)))
        {
            self.record_call_obligation(
                variadic.parameter.ty.clone(),
                span,
                CallObligationKind::GenericCall,
            );
        }
        if site.type_args.is_empty()
            && self.has_unsolved_uninferable_param(site, declared_callee_ty)
        {
            self.sink.push(infer::missing_type_argument(span));
        }
    }

    fn has_unsolved_uninferable_param(
        &self,
        site: &CallSite,
        declared_callee_ty: &TypeScheme,
    ) -> bool {
        let instantiation = resolved_instantiation(&site.callee);
        uninferable_type_params(declared_callee_ty)
            .iter()
            .any(|name| {
                instantiation
                    .and_then(|map| map.get(name))
                    .is_none_or(|ty| ty.resolve_in(&self.env).has_unbound_variables())
            })
    }

    fn check_call_by_kind(
        &mut self,
        site: &CallSite,
        return_ty: &Type,
        call_ty: &Type,
        args: &[Expression],
    ) {
        if site.call_kind == CallKind::TupleStructConstructor
            && let TypeKind::Nominal { id, .. } = call_ty.resolve_in(&self.env).into_kind()
        {
            let name = site
                .callee
                .unwrap_parens()
                .as_dotted_path()
                .unwrap_or_else(|| id.to_string());
            self.record_construction_obligations(&name, call_ty, None, site.span);
        }
        if site.call_kind == CallKind::AssertType {
            self.check_assert_type_target(return_ty, site.span);
            self.check_assert_type_has_values(return_ty, site.span);
            self.check_redundant_assert_type(return_ty, args, site.span);
        }
        if site.callee_path.as_deref() == Some("Slice.make") {
            self.record_call_obligation(call_ty.clone(), site.span, CallObligationKind::SliceMake);
        }
        self.check_negative_size_literal(
            site.call_kind,
            &site.callee,
            site.callee_path.as_deref(),
            args,
        );
    }

    fn infer_as_method_call(
        &mut self,
        qualified: QualifiedCall<'_>,
        expected_ty: &Type,
    ) -> Option<Expression> {
        let QualifiedCall {
            callee,
            args,
            spread,
            type_args,
            span,
        } = qualified;

        let (receiver, rest) = args.split_first()?;
        let Expression::DotAccess {
            expression: owner_expression,
            member,
            member_span,
            ..
        } = callee.unwrap_parens()
        else {
            return None;
        };
        let store = self.store;
        let owner = self.resolve_type_owner(store, owner_expression)?;
        if owner.is_generic_alias() || owner.ty.body.is_array() {
            return None;
        }
        store.get_method(&owner.target, member)?;
        let definition = MethodName::new(owner.target.clone(), member);
        let receiver = receiver.unwrap_parens();
        let call = Expression::Call {
            id: self.fresh_expression_id(),
            expression: Box::new(Expression::DotAccess {
                id: self.fresh_expression_id(),
                expression: Box::new(receiver.clone()),
                member: member.into(),
                ty: Type::uninferred(),
                span: callee.get_span(),
                member_span: *member_span,
                resolution: DotAccessResolution::Unresolved,
            }),
            args: rest.to_vec(),
            spread: spread.cloned().map(Box::new),
            type_arguments: CallTypeArguments::unresolved(type_args.to_vec()),
            ty: Type::uninferred(),
            span,
        };

        let inferred = self.attempt(|this| {
            let (inferred, reported) =
                this.tracking_diagnostics(|this| this.infer_call(call, expected_ty));
            (!reported && calls_method_as_written(&inferred, &definition, receiver))
                .then_some(inferred)
        })?;

        if let Expression::Call {
            expression: method, ..
        } = &inferred
            && let Expression::DotAccess {
                expression: receiver,
                ..
            } = method.as_ref()
        {
            self.constrain_to_owner(&owner, &receiver.get_type().strip_refs(), span);
        }
        if let Some((owner_span, owner_name)) = owner_name_span(callee) {
            self.track_name_usage(store, owner.written.symbol(), owner_name, owner_span);
        }
        self.facts.add_written_owner(inferred.id(), owner.written);
        Some(inferred)
    }

    fn infer_spread_argument(
        &mut self,
        spread_expr: Box<Expression>,
        variadic: Option<&VariadicParameter>,
        callee_is_unresolved: bool,
        span: Span,
    ) -> Expression {
        match variadic {
            Some(variadic) => {
                let element = if variadic.parameter.ty.is_unknown() {
                    self.new_type_var()
                } else {
                    variadic.parameter.ty.clone()
                };
                let expected =
                    Type::qualified_compound(CompoundKind::Slice, vec![element], variadic.writable);
                let inferred =
                    self.with_value_context(|s| s.infer_expression(*spread_expr, &expected));
                if variadic.writable {
                    self.mark_place_root_mutated(&inferred);
                }
                let param_ty = variadic.parameter.ty.resolve_in(&self.env);
                if !variadic.writable && param_ty.is_writable() {
                    let actual = inferred.get_type().resolve_in(&self.env);
                    let element_writable = actual
                        .get_type_params()
                        .and_then(|params| params.first().cloned())
                        .is_some_and(|element| element.resolve_in(&self.env).is_writable());
                    if !element_writable && !actual.is_error() {
                        self.sink.push(infer::spread_needs_writable(
                            &param_ty.to_string(),
                            &actual.to_string(),
                            inferred.get_span(),
                        ));
                    }
                }
                inferred
            }
            None => {
                let reported = if callee_is_unresolved {
                    self.sink
                        .delay_error("a spread on an unresolved callee has no diagnostic")
                } else {
                    self.sink.report(infer::spread_on_non_variadic(span))
                };

                self.with_value_context(|s| {
                    s.infer_expression(*spread_expr, &Type::error(reported))
                })
            }
        }
    }

    fn record_call_obligation(&mut self, ty: Type, span: Span, target: CallObligationKind) {
        let package_id = self.cursor.package_id().to_string();
        match target {
            CallObligationKind::GenericCall => {
                self.facts
                    .add_generic_call_obligation(GenericCallObligation {
                        ty,
                        span,
                        package_id,
                    });
            }
            CallObligationKind::SliceMake => {
                let param_bounds = self.visible_parameter_bounds();
                self.facts.add_slice_make_obligation(SliceMakeObligation {
                    ty,
                    span,
                    package_id,
                    param_bounds,
                });
            }
        }
    }

    fn infer_call_arguments(
        &mut self,
        args: Vec<Expression>,
        parameters: &[FunctionParameter],
        variadic_start: Option<usize>,
        callee_expression: &Expression,
    ) -> Vec<Expression> {
        let callee = callee_label(callee_expression);
        args.into_iter()
            .enumerate()
            .map(|(i, arg)| {
                let Some(param) = parameters.get(i) else {
                    let expected_ty = self.new_type_var();
                    return self.with_value_context(|s| s.infer_expression(arg, &expected_ty));
                };
                let expected_ty = param.ty.clone();
                if variadic_start.is_some_and(|start| i >= start) {
                    return self.with_value_context(|s| s.infer_expression(arg, &expected_ty));
                }
                let resolved_expected = expected_ty.resolve_in(&self.env);
                if resolved_expected.is_writable()
                    && let Some(name) = arg.get_var_name()
                    && self
                        .scopes
                        .lookup_binding_id(&name)
                        .and_then(|id| self.binding_mut_facts.get(&id))
                        .and_then(|binding| binding.as_let())
                        .is_some_and(|inference| inference.mutability.was_demoted())
                {
                    self.report_disallowed_mutation(&name, arg.get_span(), false, Some(&callee));
                    let demoted_expected = resolved_expected.demoted();
                    return self.with_value_context(|s| s.infer_expression(arg, &demoted_expected));
                }
                let expectation = Expectation {
                    role: ExpectationRole::CallArgument {
                        callee_label: callee.clone(),
                        index: i + 1,
                        parameter_name: param.name.as_ref().map(|name| name.to_string()),
                    },
                    span: arg.get_span(),
                    expected_ty: expected_ty.clone(),
                    write_context: resolved_expected
                        .is_writable()
                        .then(|| self.value_write_context(&arg))
                        .flatten(),
                };

                self.with_expectation(expectation, |s| {
                    s.with_value_context(|s| s.infer_expression(arg, &expected_ty))
                })
            })
            .collect()
    }

    fn check_range_to_for_variadic(
        &self,
        args: &[Expression],
        variadic: Option<&FunctionParameter>,
    ) {
        if variadic.is_none() {
            return;
        }

        let Some(arg) = args.last() else {
            return;
        };

        let Expression::Range {
            start: None,
            end: Some(inner),
            inclusive: false,
            ..
        } = arg
        else {
            return;
        };

        let inner_ty = inner.get_type().resolve_in(&self.env);
        if !inner_ty.is_slice() {
            return;
        }

        let var_name = match inner.as_ref() {
            Expression::Identifier { value, .. } => Some(value.as_str()),
            _ => None,
        };

        self.sink
            .push(infer::range_to_for_variadic(arg.get_span(), var_name));
    }
}

fn owner_name_span(callee: &Expression) -> Option<(Span, &str)> {
    let Expression::DotAccess { expression, .. } = callee.unwrap_parens() else {
        return None;
    };
    match expression.unwrap_parens() {
        Expression::Identifier {
            value, name_span, ..
        } => Some((*name_span, value.as_str())),
        Expression::DotAccess {
            member,
            member_span,
            ..
        } => Some((*member_span, member.as_str())),
        _ => None,
    }
}

fn calls_method_as_written(
    call: &Expression,
    definition: &MethodName,
    written: &Expression,
) -> bool {
    let Expression::Call { expression, .. } = call else {
        return false;
    };
    let Expression::DotAccess {
        expression: receiver,
        resolution:
            DotAccessResolution::InstanceMethod {
                receiver_coercion,
                method: Some(found),
                ..
            },
        ..
    } = &**expression
    else {
        return false;
    };
    let coerced_depth = match receiver_coercion {
        None => 0,
        Some(ReceiverCoercion::AutoAddress) => 1,
        Some(ReceiverCoercion::AutoDeref) => -1,
    };
    found == definition && reference_depth_to(written, receiver.get_span()) == Some(coerced_depth)
}

fn reference_depth_to(written: &Expression, span: Span) -> Option<i32> {
    if written.get_span() == span {
        return Some(0);
    }
    match written {
        Expression::Paren { expression, .. } => reference_depth_to(expression, span),
        Expression::Reference { expression, .. } => Some(reference_depth_to(expression, span)? + 1),
        Expression::Unary {
            operator: UnaryOperator::Deref,
            expression,
            ..
        } => Some(reference_depth_to(expression, span)? - 1),
        _ => None,
    }
}

fn single_argument_name(args: &[Expression]) -> Option<&str> {
    match args {
        [argument] => match argument.unwrap_parens() {
            Expression::Identifier { value, .. } => Some(value.as_str()),
            _ => None,
        },
        _ => None,
    }
}
