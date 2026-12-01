use crate::infer::expressions::call_effects::CallKind;
use crate::model::facts::GenericCallCheck;
use crate::model::facts::SliceMakeCheck;
use crate::task::EnvResolve;
use ecow::EcoString;
use std::sync::Arc;
use syntax::ast::CallTypeArguments;
use syntax::ast::{Annotation, Expression, IdentifierResolution, Literal, Span, UnaryOperator};
use syntax::program::{
    AliasKind, CallOperation, DefinitionBody, DotAccessResolution, MethodName, NativeTypeKind,
    PRELUDE_PREFIX, ReceiverCoercion, resolved_instantiation,
};
use syntax::types::{
    Bound, CompoundKind, FunctionParameter, SubstitutionMap, Symbol, Type, substitute,
    unqualified_name,
};

use crate::infer::core::context::InferCtx;
use crate::infer::core::context::{Expectation, ExpectationRole, UseContext};
use crate::infer::core::unify::BoundSite;
use crate::infer::expressions::permission::{ConstructionGrant, MissingSupply};
use crate::infer::expressions::struct_call::same_nominal;
use crate::task::scopes::DeferredMapKeyCheck;
use crate::types::zero::MapZero;

struct TypeConversionCall {
    callee: Expression,
    target_ty: Type,
    underlying_fn: Type,
    args: Vec<Expression>,
    spread: Option<Box<Expression>>,
    type_arguments: CallTypeArguments,
    span: Span,
}

struct ArrayFromCall {
    callee_span: Span,
    args: Vec<Expression>,
    spread: Option<Box<Expression>>,
    type_args: Vec<Annotation>,
    span: Span,
}

struct PseudoConstructorCall {
    expression: Box<Expression>,
    args: Vec<Expression>,
    spread: Option<Box<Expression>>,
    type_args: Vec<Annotation>,
}

struct QualifiedCall<'a> {
    callee: &'a Expression,
    args: &'a [Expression],
    spread: Option<&'a Expression>,
    type_args: &'a [Annotation],
    span: Span,
}

struct CallSignature {
    parameters: Vec<FunctionParameter>,
    variadic: Option<VariadicParameter>,
    return_type: Type,
    bounds: Vec<Bound>,
}

struct VariadicParameter {
    parameter: FunctionParameter,
    first_index: usize,
    writable: bool,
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

    fn get_generic_param_names(&self, expression: &Expression) -> Vec<String> {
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
}

impl InferCtx<'_> {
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

        if let Some(underlying_fn) = self.try_as_type_conversion(&callee_expression, &callee_ty) {
            return self.infer_type_conversion_call(
                TypeConversionCall {
                    callee: callee_expression,
                    target_ty: callee_ty,
                    underlying_fn,
                    args,
                    spread,
                    type_arguments,
                    span,
                },
                expected_ty,
            );
        }

        let CallSignature {
            parameters,
            variadic,
            return_type: return_ty,
            bounds,
        } = self.extract_call_signature(callee_ty, &args, &callee_expression);

        if self.is_panic_call(&callee_expression)
            && self.is_value_context()
            && !expected_ty.is_unit()
            && !expected_ty.is_ignored()
            && !expected_ty.is_never()
            && !expected_ty.is_variable()
        {
            self.sink
                .push(diagnostics::infer::panic_in_expression_position(span));
        }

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
            && same_nominal(&resolved_expected, &resolved_return)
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

    fn constructor_call_grants_write(
        &self,
        callee: &Expression,
        parameters: &[FunctionParameter],
    ) -> bool {
        let is_constructor = callee
            .get_var_name()
            .is_some_and(|name| self.enum_of_variant(self.store, &name).is_some());
        is_constructor
            && parameters
                .iter()
                .any(|param| self.store.demotion_changes(&param.ty.resolve_in(&self.env)))
    }

    fn tuple_struct_expected_parameters(
        &mut self,
        parameters: &[FunctionParameter],
        args: &[Expression],
    ) -> Vec<FunctionParameter> {
        parameters
            .iter()
            .enumerate()
            .map(|(i, param)| match args.get(i) {
                Some(arg) => {
                    let declared = param.ty.resolve_in(&self.env);
                    param.with_type(self.component_expected_type(&declared, arg))
                }
                None => param.clone(),
            })
            .collect()
    }

    fn tuple_struct_construction_grants_write(
        &self,
        parameters: &[FunctionParameter],
        args: &[Expression],
    ) -> ConstructionGrant {
        self.components_grant_write(
            parameters
                .iter()
                .enumerate()
                .map(|(i, param)| (format!(".{i}"), param.ty.resolve_in(&self.env), args.get(i))),
            MissingSupply::Absent,
        )
    }

    fn native_clone_promotion(
        &self,
        call_kind: CallKind,
        callee: &Expression,
        args: &[Expression],
    ) -> Option<Type> {
        let container = |kind: NativeTypeKind| {
            matches!(
                kind,
                NativeTypeKind::Slice | NativeTypeKind::Map | NativeTypeKind::EnumeratedSlice
            )
        };
        let receiver = match (call_kind, callee.unwrap_parens()) {
            (
                CallKind::NativeMethod(kind),
                Expression::DotAccess {
                    expression, member, ..
                },
            ) if member == "clone" && container(kind) => expression.as_ref(),
            (CallKind::NativeMethodIdentifier(kind), Expression::Identifier { value, .. })
                if value.ends_with(".clone") && container(kind) =>
            {
                args.first()?
            }
            _ => return None,
        };
        let receiver_ty = self
            .store
            .receiver_shape(&receiver.get_type().resolve_in(&self.env));
        Some(receiver_ty.writable_clone_result())
    }

    /// Error-recovery rebuild for `Map.make`/`Channel.make`, which have no constructor.
    fn reject_pseudo_constructor(
        &mut self,
        diagnostic: diagnostics::LisetteDiagnostic,
        call: PseudoConstructorCall,
        span: Span,
    ) -> Expression {
        let error_ty = Type::Error(self.sink.report(diagnostic));
        let new_args: Vec<Expression> = call
            .args
            .into_iter()
            .map(|arg| self.with_value_context(|s| s.infer_expression(arg, &error_ty)))
            .collect();
        let new_spread = call
            .spread
            .map(|s| self.with_value_context(|state| state.infer_expression(*s, &error_ty)));
        self.record_callee(
            &call.expression,
            CallOperation::Unavailable,
            SubstitutionMap::default(),
        );
        Expression::Call {
            id: self.fresh_expression_id(),
            expression: call.expression,
            args: new_args,
            spread: new_spread.map(Box::new),
            type_arguments: CallTypeArguments::checked_without_types(call.type_args),
            ty: error_ty,
            span,
        }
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

    fn check_negative_size_literal(
        &mut self,
        call_kind: CallKind,
        callee_expression: &Expression,
        callee_path: Option<&str>,
        args: &[Expression],
    ) {
        let sized = match call_kind {
            CallKind::NativeConstructor(NativeTypeKind::Slice)
                if callee_path == Some("Slice.make") =>
            {
                args.first().map(|arg| ("length", arg))
            }
            CallKind::NativeConstructor(NativeTypeKind::Channel)
                if callee_path == Some("Channel.buffered") =>
            {
                args.first().map(|arg| ("capacity", arg))
            }
            CallKind::NativeMethod(NativeTypeKind::Slice) => {
                match callee_expression.unwrap_parens() {
                    Expression::DotAccess { member, .. } if member == "reserve" => {
                        args.first().map(|arg| ("capacity", arg))
                    }
                    _ => None,
                }
            }
            CallKind::NativeMethodIdentifier(NativeTypeKind::Slice)
                if callee_path == Some("Slice.reserve") =>
            {
                args.get(1).map(|arg| ("capacity", arg))
            }
            _ => None,
        };
        if let Some((what, arg)) = sized
            && is_negative_integer_literal(arg)
        {
            self.sink.push(diagnostics::infer::negative_size_literal(
                what,
                arg.get_span(),
            ));
        }
    }

    /// Infer `Array.new<T, N>()`: the zero value of a fixed-size array.
    fn infer_array_new_call(
        &mut self,
        callee: &Expression,
        args: Vec<Expression>,
        type_args: Vec<Annotation>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;

        // Resolve (element, length) from the turbofish, else the expected type.
        let resolved = if type_args.is_empty() {
            let peeled = self.peel_resolved(expected_ty);
            match peeled {
                Type::Array { length, element } => Some((element.as_ref().clone(), length)),
                _ => {
                    self.sink
                        .push(diagnostics::infer::array_new_cannot_infer_size(span));
                    None
                }
            }
        } else if type_args.len() == 2 {
            let elem = self.declarer().convert_to_type(store, &type_args[0], &span);
            self.declarer()
                .resolve_array_size(store, &type_args[1])
                .map(|length| (elem, length))
        } else {
            self.sink
                .push(diagnostics::infer::array_type_arity(type_args.len(), span));
            None
        };

        // `Array.new` takes no value arguments, but still infer any for recovery.
        if !args.is_empty() {
            self.sink
                .push(diagnostics::infer::array_new_takes_no_arguments(
                    args.len(),
                    span,
                ));
        }
        let new_args: Vec<Expression> = args
            .into_iter()
            .map(|arg| {
                let var = self.new_type_var();
                self.with_value_context(|s| s.infer_expression(arg, &var))
            })
            .collect();

        let array_ty = match resolved {
            Some((elem, len)) => {
                let array_ty = self.declarer().type_array(len, elem);
                let from_package = self.cursor.package_id().to_string();
                if let Err(no_zero) = self.has_zero(&array_ty, &from_package, MapZero::Built) {
                    self.sink.push(diagnostics::infer::array_new_no_zero(
                        &no_zero.leaf_ty.stringify(),
                        matches!(*no_zero.leaf_ty, Type::Parameter(_)),
                        span,
                    ));
                }
                array_ty
            }
            None => Type::Error(
                self.sink
                    .delay_error("an `Array.new` size was rejected without a diagnostic"),
            ),
        };

        self.unify(expected_ty, &array_ty, &span);

        let callee_ty = Type::function(Vec::new(), Vec::new(), Box::new(array_ty.clone()));
        let callee_expression = Expression::Identifier {
            id: self.fresh_expression_id(),
            value: "Array.new".into(),
            ty: callee_ty,
            span: callee.get_span(),
            resolution: IdentifierResolution::Unresolved,
        };

        self.record_value_use(
            &callee_expression,
            &callee_expression.get_type(),
            Vec::new(),
        );
        self.record_callee(
            &callee_expression,
            CallOperation::NativeConstructor {
                kind: NativeTypeKind::Array,
                method: "new".into(),
            },
            SubstitutionMap::default(),
        );

        Expression::Call {
            id: self.fresh_expression_id(),
            expression: callee_expression.into(),
            args: new_args,
            spread: None,
            type_arguments: CallTypeArguments::checked_without_types(type_args),
            ty: array_ty,
            span,
        }
    }

    fn infer_array_from_call(&mut self, call: ArrayFromCall, expected_ty: &Type) -> Expression {
        let ArrayFromCall {
            callee_span,
            args,
            spread,
            type_args,
            span,
        } = call;
        let store = self.store;

        let resolved = if type_args.is_empty() {
            match self.expected_array_shape(expected_ty) {
                Some(shape) => Some(shape),
                None => {
                    self.sink
                        .push(diagnostics::infer::array_from_cannot_infer_size(span));
                    None
                }
            }
        } else if type_args.len() == 2 {
            let elem = self.declarer().convert_to_type(store, &type_args[0], &span);
            self.declarer()
                .resolve_array_size(store, &type_args[1])
                .map(|length| (elem, length))
        } else {
            self.sink
                .push(diagnostics::infer::array_type_arity(type_args.len(), span));
            None
        };

        if let Some(spread_expr) = spread {
            let reported = self.sink.report(diagnostics::infer::spread_on_non_variadic(
                spread_expr.get_span(),
            ));
            self.with_value_context(|s| s.infer_expression(*spread_expr, &Type::Error(reported)));
        } else if args.len() != 1 {
            self.sink
                .push(diagnostics::infer::array_from_takes_one_argument(
                    args.len(),
                    span,
                ));
        }

        let element_ty = resolved.as_ref().map(|(elem, _)| elem.clone());
        let new_args: Vec<Expression> = args
            .into_iter()
            .enumerate()
            .map(|(index, arg)| {
                let want = match (index, &element_ty) {
                    (0, Some(elem)) => self.declarer().type_slice(elem.clone()),
                    _ => self.new_type_var(),
                };
                self.with_value_context(|s| s.infer_expression(arg, &want))
            })
            .collect();

        let call_ty = match resolved {
            Some((elem, len)) => {
                let array_ty = self.declarer().type_array(len, elem);
                self.declarer().type_option(store, array_ty)
            }
            None => Type::Error(
                self.sink
                    .delay_error("an `Array.from` size was rejected without a diagnostic"),
            ),
        };

        self.unify(expected_ty, &call_ty, &span);

        let callee_ty = Type::function(Vec::new(), Vec::new(), Box::new(call_ty.clone()));
        let callee_expression = Expression::Identifier {
            id: self.fresh_expression_id(),
            value: "Array.from".into(),
            ty: callee_ty,
            span: callee_span,
            resolution: IdentifierResolution::Unresolved,
        };

        self.record_value_use(
            &callee_expression,
            &callee_expression.get_type(),
            Vec::new(),
        );
        self.record_callee(
            &callee_expression,
            CallOperation::NativeConstructor {
                kind: NativeTypeKind::Array,
                method: "from".into(),
            },
            SubstitutionMap::default(),
        );

        Expression::Call {
            id: self.fresh_expression_id(),
            expression: callee_expression.into(),
            args: new_args,
            spread: None,
            type_arguments: CallTypeArguments::checked_without_types(type_args),
            ty: call_ty,
            span,
        }
    }

    /// The `(element, length)` an expected `Option<Array<T, N>>` asks for.
    fn expected_array_shape(&self, expected_ty: &Type) -> Option<(Type, u64)> {
        let peeled = self.peel_resolved(expected_ty);
        if !peeled.is_option() {
            return None;
        }
        let inner = peeled.get_type_params()?.first()?;
        match self.peel_resolved(inner) {
            Type::Array { length, element } => Some((element.as_ref().clone(), length)),
            _ => None,
        }
    }

    fn resolve_callee_forall_type(
        &self,
        expression: &Expression,
        type_args: &[Annotation],
    ) -> Type {
        if type_args.is_empty() {
            return expression.get_type();
        }
        self.declared_callee_type(expression)
    }

    fn declared_callee_type(&self, expression: &Expression) -> Type {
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

    fn is_generic_callee(&self, expression: &Expression) -> bool {
        matches!(self.declared_callee_type(expression), Type::Forall { .. })
    }

    fn instantiate_callee_type(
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

    fn extract_call_signature(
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
                let callee_name = match callee_expression.unwrap_parens() {
                    Expression::Identifier {
                        value, resolution, ..
                    } if !matches!(resolution, IdentifierResolution::Binding(_)) => {
                        Some(value.as_str())
                    }
                    _ => None,
                };
                let arg_name = if args.len() == 1 {
                    match args[0].unwrap_parens() {
                        Expression::Identifier { value, .. } => Some(value.as_str()),
                        _ => None,
                    }
                } else {
                    None
                };
                let reported = self.sink.report(diagnostics::infer::not_callable(
                    &callee_ty,
                    callee_name,
                    arg_name,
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

    fn try_as_type_conversion(&self, callee: &Expression, callee_ty: &Type) -> Option<Type> {
        let store = self.store;
        let Type::Nominal {
            id,
            params,
            writable,
        } = callee_ty
        else {
            return None;
        };
        let definition = store.get_definition(id)?;
        let underlying = definition.instantiate_alias_target(params, *writable)?;
        if !matches!(underlying, Type::Function(_)) {
            return None;
        }

        let is_bare_type_name = match callee.unwrap_parens() {
            Expression::Identifier { resolution, .. } => {
                !matches!(resolution, IdentifierResolution::Binding(_))
            }
            Expression::DotAccess {
                expression: base, ..
            } => base
                .get_type()
                .resolve_in(&self.env)
                .as_import_namespace()
                .is_some(),
            _ => false,
        };

        if !is_bare_type_name {
            return None;
        }

        Some(underlying)
    }

    fn infer_type_conversion_call(
        &mut self,
        call: TypeConversionCall,
        expected_ty: &Type,
    ) -> Expression {
        let TypeConversionCall {
            callee: callee_expression,
            target_ty: named_ty,
            underlying_fn,
            args,
            spread,
            type_arguments,
            span,
        } = call;
        if let Some(operation) = self.select_call_operation(&callee_expression, CallKind::Regular) {
            let callee_type_arguments =
                resolved_instantiation(callee_expression.unwrap_value_wrappers())
                    .cloned()
                    .unwrap_or_default();
            self.record_callee(&callee_expression, operation, callee_type_arguments);
        }
        if spread.is_some() || args.len() != 1 {
            let reported = if let Some(spread_expr) = spread {
                let reported = self
                    .sink
                    .report(diagnostics::infer::spread_on_non_variadic(span));
                self.with_value_context(|s| {
                    s.infer_expression(*spread_expr, &Type::Error(reported))
                });
                reported
            } else {
                let Type::Nominal { id, .. } = &named_ty else {
                    unreachable!("type_conversion_underlying only fires for Constructor callees")
                };
                self.sink.report(diagnostics::infer::type_conversion_arity(
                    unqualified_name(id),
                    args.len(),
                    span,
                ))
            };
            let error_ty = Type::Error(reported);
            let new_args: Vec<Expression> = args
                .into_iter()
                .map(|arg| self.with_value_context(|s| s.infer_expression(arg, &error_ty)))
                .collect();
            self.unify(expected_ty, &error_ty, &span);
            return Expression::Call {
                id: self.fresh_expression_id(),
                expression: callee_expression.into(),
                args: new_args,
                spread: None,
                type_arguments,
                ty: error_ty,
                span,
            };
        }

        let arg = args.into_iter().next().unwrap();
        let new_arg = self.with_value_context(|s| s.infer_expression(arg, &underlying_fn));

        self.unify(expected_ty, &named_ty, &span);

        Expression::Call {
            id: self.fresh_expression_id(),
            expression: callee_expression.into(),
            args: vec![new_arg],
            spread: None,
            type_arguments,
            ty: named_ty,
            span,
        }
    }

    fn is_rejected_go_type_builtin(&self, callee: &Expression) -> bool {
        matches!(callee, Expression::Identifier { value, .. } if matches!(value.as_str(), "new" | "make"))
            && callee.get_type().resolve_in(&self.env).is_error()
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

    fn check_assert_type_permission(&mut self, return_ty: &Type, span: Span) {
        let resolved_return = return_ty.resolve_in(&self.env);
        let Some(asserted_ty) = resolved_return.inner() else {
            return;
        };
        let asserted_ty = asserted_ty.resolve_in(&self.env);
        if self.store.contains_write_permission(&asserted_ty) {
            self.sink
                .push(diagnostics::infer::assert_type_grants_permission(
                    &asserted_ty.to_string(),
                    span,
                ));
        } else if asserted_ty.contains_type_parameter() {
            self.sink
                .push(diagnostics::infer::assert_type_needs_concrete(
                    &asserted_ty.to_string(),
                    span,
                ));
        }
    }

    fn check_redundant_assert_type(&mut self, return_ty: &Type, args: &[Expression], span: Span) {
        let resolved_return = return_ty.resolve_in(&self.env);
        let Some(asserted_ty) = resolved_return.inner() else {
            return;
        };
        let asserted_ty = asserted_ty.resolve_in(&self.env);

        let Some(arg) = args.first() else {
            return;
        };
        let value_ty = arg.get_type().resolve_in(&self.env);
        if value_ty.is_unknown() {
            return;
        }

        if value_ty == asserted_ty {
            self.sink.push(diagnostics::infer::redundant_assert_type(
                &asserted_ty,
                span,
            ));
        }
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

    fn unify_trait_bounds(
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

pub(crate) fn phantom_type_params(ty: &Type) -> Vec<String> {
    let Type::Forall { vars, body } = ty else {
        return Vec::new();
    };
    let Type::Function(f) = body.as_ref() else {
        return Vec::new();
    };
    vars.iter()
        .filter(|var| {
            let param = Type::Parameter((**var).clone());
            let in_signature = f
                .params
                .iter()
                .any(|function_param| function_param.ty.contains_type(&param))
                || f.return_type.contains_type(&param);
            let is_bounded = f.bounds.iter().any(|bound| bound.param_name == **var);
            !in_signature && !is_bounded
        })
        .map(|var| var.to_string())
        .collect()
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

pub(super) fn callee_label(expr: &Expression) -> String {
    match expr {
        Expression::Identifier { value, .. } => format!("`{}()`", value),
        Expression::DotAccess {
            expression, member, ..
        } => match expression.as_ref() {
            Expression::Identifier { value, .. } => format!("`{}.{}()`", value, member),
            _ => "the function".to_string(),
        },
        _ => "the function".to_string(),
    }
}

fn is_negative_integer_literal(expression: &Expression) -> bool {
    matches!(
        expression.unwrap_parens(),
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression: inner,
            ..
        } if matches!(
            inner.unwrap_parens(),
            Expression::Literal { literal: Literal::Integer { value, .. }, .. } if *value > 0
        )
    )
}
