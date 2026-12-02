use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::infer::expressions::call_effects::CallKind;
use crate::infer::expressions::calls::arrays::ArrayFromCall;
use crate::infer::expressions::calls::callee_type::{CallSignature, VariadicParameter};
use crate::infer::expressions::calls::constructors::PseudoConstructorCall;
use crate::infer::expressions::calls::conversions::TypeConversionCall;
use crate::infer::rules::callee::{self, TypeConversion, callee_label};
use crate::infer::rules::names::phantom_type_params;
use crate::model::facts::deferred::{GenericCallCheck, SliceMakeCheck};
use crate::task::EnvResolve;
use crate::types::relate;
use syntax::ast::{Annotation, CallTypeArguments, Expression, Span, UnaryOperator};
use syntax::program::{
    AliasKind, DefinitionBody, DotAccessResolution, MethodName, NativeTypeKind, PRELUDE_PREFIX,
    ReceiverCoercion,
};
use syntax::types::{CompoundKind, FunctionParameter, Symbol, Type, unqualified_name};

use crate::infer::core::context::{InferCtx, UseContext};
use crate::task::scopes::DeferredMapKeyCheck;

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

enum DeferredCallCheckTarget {
    GenericCall,
    SliceMake,
}

impl InferCtx<'_> {
    fn check_call_arity(
        &mut self,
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
        let generic_params = self.get_generic_param_names(callee_expression);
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
        self.sink.push(diagnostics::infer::arity_mismatch(
            &expected,
            &actual,
            &generic_params,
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

    pub(super) fn infer_function_call(
        &mut self,
        call: Expression,
        expected_ty: &Type,
    ) -> Expression {
        let Expression::Call {
            expression,
            args,
            spread,
            type_arguments,
            span,
            ..
        } = call
        else {
            unreachable!("infer_function_call called with non-Call expression");
        };
        let type_args = type_arguments.into_annotations();
        let callee_path = expression.unwrap_parens().as_dotted_path().filter(|path| {
            path.split_once('.').is_none_or(|(prefix, _)| {
                !self.imports.is_failed(prefix)
                    && (!matches!(prefix, "Array" | "Map" | "Channel")
                        || (self.scopes.lookup_binding_id(prefix).is_none()
                            && self.lookup_qualified_name(self.store, prefix).as_deref()
                                == Some(format!("{PRELUDE_PREFIX}{prefix}").as_str())))
            })
        });

        // `Array.new` and `Array.from` have no prelude signature (no const
        // generics), so resolve them inline.
        if callee_path.as_deref() == Some("Array.new") {
            return self.infer_array_new_call(&expression, args, type_args, span, expected_ty);
        }
        if callee_path.as_deref() == Some("Array.from") {
            return self.infer_array_from_call(
                ArrayFromCall {
                    callee_span: expression.get_span(),
                    args,
                    spread,
                    type_args,
                    span,
                },
                expected_ty,
            );
        }

        let pseudo_constructor_diagnostic = match callee_path.as_deref() {
            Some("Map.make") => Some(diagnostics::infer::map_no_make_constructor(span)),
            Some("Channel.make") => Some(diagnostics::infer::channel_no_make_constructor(span)),
            _ => None,
        };
        if let Some(diagnostic) = pseudo_constructor_diagnostic {
            return self.reject_pseudo_constructor(
                diagnostic,
                PseudoConstructorCall {
                    expression,
                    args,
                    spread,
                    type_args,
                },
                span,
            );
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

        let forall_ty = self.resolve_callee_forall_type(&callee_expression, &type_args);
        let (callee_ty, type_arguments) =
            self.instantiate_callee_type(&forall_ty, &type_args, &callee_expression, &span);

        if let Some(conversion) = callee::type_conversion(store, &callee_expression, &callee_ty) {
            let call = TypeConversionCall {
                callee: callee_expression,
                target_ty: callee_ty,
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

        let CallSignature {
            parameters,
            variadic,
            return_type: return_ty,
            bounds,
        } = self.extract_call_signature(callee_ty, &args, &callee_expression);

        if self.is_generic_callee(&callee_expression) && !expected_ty.is_ignored() {
            let resolved_expected = expected_ty.resolve_in(&self.env);
            if !resolved_expected.is_variable()
                && (self.is_enum_type(store, &return_ty.resolve_in(&self.env))
                    || !store.contains_unknown(&resolved_expected))
            {
                let peeled = store.unaliased(&resolved_expected).into_type();
                let _ = self.unify_speculatively(|this| this.try_unify(&peeled, &return_ty, &span));
            }
        }

        let call_kind = self.classify_call(&callee_expression);

        let substring_range_idx =
            self.substring_carve_out_param_idx(call_kind, &callee_expression, &parameters);
        let variadic_start = variadic.as_ref().map(|variadic| variadic.first_index);
        let new_args = if let Some(idx) = substring_range_idx {
            let mut adjusted = parameters.clone();
            adjusted[idx] = adjusted[idx].with_type(self.new_type_var());
            self.infer_call_arguments(args, &adjusted, variadic_start, &callee_expression)
        } else if call_kind == CallKind::TupleStructConstructor {
            let adjusted = self.tuple_struct_expected_parameters(&parameters, &args);
            self.infer_call_arguments(args, &adjusted, variadic_start, &callee_expression)
        } else if self.is_rejected_go_type_builtin(&callee_expression) {
            self.in_rejected_go_builtin_args(|s| {
                s.infer_call_arguments(args, &parameters, variadic_start, &callee_expression)
            })
        } else {
            self.infer_call_arguments(args, &parameters, variadic_start, &callee_expression)
        };
        if spread.is_none() || variadic.is_some() {
            self.check_call_arity(&parameters, &new_args, &callee_expression, &span);
        }
        self.check_aliased_writable_arguments(
            &new_args,
            &parameters,
            variadic.as_ref().map(|variadic| &variadic.parameter),
            writable_receiver,
        );

        self.check_range_to_for_variadic(
            &new_args,
            variadic.as_ref().map(|variadic| &variadic.parameter),
        );

        if let Some(idx) = substring_range_idx
            && let Some(arg) = new_args.get(idx)
        {
            self.validate_substring_range_arg(arg);
        }

        let callee_is_unresolved = callee_expression
            .get_type()
            .resolve_in(&self.env)
            .is_error();

        let new_spread = spread.map(|spread_expr| {
            self.infer_spread_argument(spread_expr, variadic.as_ref(), callee_is_unresolved, span)
        });

        let return_ty = if call_kind == CallKind::TupleStructConstructor {
            let grant = self.tuple_struct_construction_grants_write(&parameters, &new_args);
            if self.record_construction_grant(span, grant) {
                return_ty.resolve_in(&self.env).make_writable()
            } else {
                return_ty
            }
        } else if self.constructor_call_grants_write(&callee_expression, &parameters) {
            return_ty.resolve_in(&self.env).make_writable()
        } else if let Some(promoted) =
            self.native_clone_promotion(call_kind, &callee_expression, &new_args)
        {
            promoted
        } else {
            return_ty
        };

        let resolved_expected = self.peel_resolved(expected_ty);
        let expected_is_map = matches!(
            resolved_expected.as_compound(),
            Some((CompoundKind::Map, _))
        );
        self.unify(expected_ty, &return_ty, &span);
        self.unify_trait_bounds(
            &bounds,
            &callee_expression,
            callee_path.as_deref(),
            &new_args,
            &span,
        );

        let resolved_return = self.peel_resolved(&return_ty);
        if let Some((CompoundKind::Map, arguments)) = resolved_return.as_compound()
            && let Some(key) = arguments.first()
        {
            let check = if matches!(
                call_kind,
                CallKind::NativeConstructor(NativeTypeKind::Map)
                    | CallKind::NativeMethod(NativeTypeKind::Map)
                    | CallKind::NativeMethodIdentifier(NativeTypeKind::Map)
            ) && !expected_is_map
            {
                DeferredMapKeyCheck::Comparable {
                    key: key.clone(),
                    span,
                }
            } else {
                DeferredMapKeyCheck::Bounds {
                    key: key.clone(),
                    span,
                }
            };
            self.scopes.defer_map_key_check(check);
        }

        self.mark_native_mutating_call(&callee_expression);
        self.check_native_equality_ufcs(&callee_expression, &new_args);

        // Nothing below unifies, so one resolution answers both checks on the callee.
        let declared_callee_ty = self.declared_callee_type(&callee_expression);
        let return_check_recorded = matches!(declared_callee_ty, Type::Forall { .. })
            && type_args.is_empty()
            && !self.is_enum_type(store, &resolved_return);
        if return_check_recorded {
            self.record_generic_call_check(
                return_ty.clone(),
                span,
                DeferredCallCheckTarget::GenericCall,
            );
        }

        // A zero-variadic-arg call can't infer its `VarArgs<T>` parameter from args.
        // Record the element type; the deferred pass rejects it only if it stays
        // unbound. Skip when the return-type check above already records it.
        if type_args.is_empty()
            && new_spread.is_none()
            && let Some(variadic) = &variadic
            && new_args.len() <= variadic.first_index
        {
            let already_covered = return_check_recorded
                && resolved_return.contains_type(&variadic.parameter.ty.resolve_in(&self.env));
            if !already_covered {
                self.record_generic_call_check(
                    variadic.parameter.ty.clone(),
                    span,
                    DeferredCallCheckTarget::GenericCall,
                );
            }
        }

        if type_args.is_empty() && !phantom_type_params(&declared_callee_ty).is_empty() {
            self.sink
                .push(diagnostics::infer::cannot_infer_type_argument(span));
        }

        // Widen to the expected interface container for codegen, only when the return is the same container.
        let call_ty = if !expected_ty.is_variable()
            && relate::same_definition(&resolved_expected, &resolved_return)
            && self
                .declarer()
                .is_generic_container_with_interface(store, expected_ty)
        {
            expected_ty.clone()
        } else {
            return_ty.clone()
        };

        if call_kind == CallKind::AssertType {
            self.check_assert_type_permission(&return_ty, span);
            self.check_assert_type_has_values(&return_ty, span);
            self.check_redundant_assert_type(&return_ty, &new_args, span);
        }

        if callee_path.as_deref() == Some("Slice.make") {
            self.record_generic_call_check(
                call_ty.clone(),
                span,
                DeferredCallCheckTarget::SliceMake,
            );
        }

        self.check_negative_size_literal(
            call_kind,
            &callee_expression,
            callee_path.as_deref(),
            &new_args,
        );

        if let Some(operation) = self.select_call_operation(&callee_expression, call_kind) {
            let callee_type_arguments =
                self.call_type_arguments(&callee_expression, &type_arguments, &declared_callee_ty);
            self.record_callee(&callee_expression, operation, callee_type_arguments);
        }

        let id = self.fresh_expression_id();
        if call_kind == CallKind::TupleStructConstructor {
            self.record_positional_fields(id, &call_ty);
        }
        Expression::Call {
            id,
            expression: callee_expression.into(),
            args: new_args,
            spread: new_spread.map(Box::new),
            type_arguments,
            ty: call_ty,
            span,
        }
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
        let path = callee.unwrap_parens().as_dotted_path()?;
        let (owner, member) = path.rsplit_once('.')?;
        let root = owner.split('.').next().unwrap_or(owner);
        if self.scopes.lookup_binding_id(root).is_some() {
            return None;
        }
        let owner_id =
            self.method_owner(&self.lookup_qualified_name(self.store, owner)?, member)?;
        let definition = MethodName::new(Symbol::from_raw(owner_id), member);
        let receiver = receiver.unwrap_parens();
        let call = Expression::Call {
            id: self.fresh_expression_id(),
            expression: Box::new(Expression::DotAccess {
                id: self.fresh_expression_id(),
                expression: Box::new(receiver.clone()),
                member: member.into(),
                ty: Type::uninferred(),
                span: callee.get_span(),
                resolution: DotAccessResolution::Unresolved,
            }),
            args: rest.to_vec(),
            spread: spread.cloned().map(Box::new),
            type_arguments: CallTypeArguments::unresolved(type_args.to_vec()),
            ty: Type::uninferred(),
            span,
        };
        self.attempt(|this| {
            let (inferred, reported) =
                this.tracking_diagnostics(|this| this.infer_function_call(call, expected_ty));
            (!reported && calls_method_as_written(&inferred, &definition, receiver))
                .then_some(inferred)
        })
    }

    fn method_owner(&self, owner_id: &str, member: &str) -> Option<String> {
        let definition = self.store.get_definition(owner_id)?;
        if self.store.get_method(owner_id, member).is_some() {
            return Some(owner_id.to_string());
        }
        let DefinitionBody::TypeAlias {
            alias: AliasKind::Transparent { target, .. },
            generics,
            ..
        } = &definition.body
        else {
            return None;
        };
        let target_id = match target {
            Type::Nominal { id, .. } => id.to_string(),
            Type::Simple(kind) => format!("{PRELUDE_PREFIX}{}", kind.leaf_name()),
            Type::Compound { kind, .. } => format!("{PRELUDE_PREFIX}{}", kind.leaf_name()),
            _ => return None,
        };
        if !generics.is_empty() || target_id == owner_id {
            return None;
        }
        self.method_owner(&target_id, member)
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
                    let actual = self.peel_resolved(&inferred.get_type());
                    let element_writable = actual
                        .get_type_params()
                        .and_then(|params| params.first().cloned())
                        .is_some_and(|element| self.peel_resolved(&element).is_writable());
                    if !element_writable && !actual.is_error() {
                        self.sink.push(diagnostics::infer::spread_needs_writable(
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
                    self.sink
                        .report(diagnostics::infer::spread_on_non_variadic(span))
                };
                self.with_value_context(|s| {
                    s.infer_expression(*spread_expr, &Type::Error(reported))
                })
            }
        }
    }

    fn record_generic_call_check(&mut self, ty: Type, span: Span, target: DeferredCallCheckTarget) {
        let package_id = self.cursor.package_id().to_string();
        match target {
            DeferredCallCheckTarget::GenericCall => {
                self.facts.defer_generic_call(GenericCallCheck {
                    ty,
                    span,
                    package_id,
                });
            }
            DeferredCallCheckTarget::SliceMake => {
                let param_bounds = self.visible_parameter_bounds();
                self.facts.defer_slice_make(SliceMakeCheck {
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
                let resolved_expected = self.peel_resolved(&expected_ty);
                if resolved_expected.is_writable()
                    && let Some(name) = arg.get_var_name()
                    && self
                        .scopes
                        .lookup_binding_id(&name)
                        .and_then(|id| self.binding_inference.get(&id))
                        .and_then(|binding| binding.as_let())
                        .is_some_and(|inference| inference.mutability.was_demoted())
                {
                    let store = self.store;
                    self.report_disallowed_mutation(
                        store,
                        &name,
                        arg.get_span(),
                        false,
                        Some(&callee),
                    );
                    let demoted_expected = self.store.demoted(&resolved_expected);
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
                    value_context: resolved_expected
                        .is_writable()
                        .then(|| self.value_context(&arg))
                        .flatten(),
                };
                self.with_expectation(expectation, |s| {
                    s.with_value_context(|s| s.infer_expression(arg, &expected_ty))
                })
            })
            .collect()
    }

    /// Suggests postfix `f(xs...)` when a `..xs` range arg lands against a variadic callee.
    fn check_range_to_for_variadic(
        &mut self,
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

        self.sink.push(diagnostics::infer::range_to_for_variadic(
            arg.get_span(),
            var_name,
        ));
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
