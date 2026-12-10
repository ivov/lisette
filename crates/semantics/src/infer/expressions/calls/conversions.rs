use crate::infer::core::context::InferCtx;
use crate::infer::expressions::calls::single_argument_name;
use crate::task::EnvResolve;
use diagnostics::infer;
use syntax::ast::{CallTypeArguments, Expression, Span};
use syntax::program::CallOperation;
use syntax::resolution::resolved_instantiation;
use syntax::types::{
    ErrorReported, SubstitutionMap, Type, contains_write_permission, unqualified_name,
};

pub(super) struct InstantiatedCall {
    pub(super) callee: Expression,
    pub(super) callee_ty: Type,
    pub(super) args: Vec<Expression>,
    pub(super) spread: Option<Box<Expression>>,
    pub(super) type_arguments: CallTypeArguments,
    pub(super) span: Span,
}

impl InferCtx<'_> {
    pub(super) fn reject_function_alias_call(
        &mut self,
        call: InstantiatedCall,
        expected_ty: &Type,
    ) -> Expression {
        let reported = self.sink.report(infer::not_callable(
            &call.callee_ty,
            true,
            single_argument_name(&call.args),
            true,
            call.callee.get_span(),
        ));
        self.infer_rejected_call(call, reported, expected_ty)
    }

    pub(super) fn infer_rejected_call(
        &mut self,
        call: InstantiatedCall,
        reported: ErrorReported,
        expected_ty: &Type,
    ) -> Expression {
        let error_ty = Type::error(reported);
        let new_args: Vec<Expression> = call
            .args
            .into_iter()
            .map(|arg| self.with_value_context(|s| s.infer_expression(arg, &error_ty)))
            .collect();
        let new_spread = call
            .spread
            .map(|spread| self.with_value_context(|s| s.infer_expression(*spread, &error_ty)));
        self.record_callee(
            &call.callee,
            CallOperation::Unavailable,
            SubstitutionMap::default(),
        );
        self.unify(expected_ty, &error_ty, &call.span);
        Expression::Call {
            id: self.fresh_expression_id(),
            expression: call.callee.into(),
            args: new_args,
            spread: new_spread.map(Box::new),
            type_arguments: call.type_arguments,
            ty: error_ty,
            span: call.span,
        }
    }

    pub(super) fn infer_type_conversion_call(
        &mut self,
        call: InstantiatedCall,
        underlying_fn: &Type,
        expected_ty: &Type,
    ) -> Expression {
        let InstantiatedCall {
            callee: callee_expression,
            callee_ty: named_ty,
            args,
            spread,
            type_arguments,
            span,
        } = call;

        let callee_type_arguments =
            resolved_instantiation(callee_expression.unwrap_value_wrappers())
                .cloned()
                .unwrap_or_default();
        self.record_callee(
            &callee_expression,
            CallOperation::TypeConversion,
            callee_type_arguments,
        );
        if spread.is_some() || args.len() != 1 {
            let reported = if let Some(spread_expr) = spread {
                let reported = self.sink.report(infer::spread_on_non_variadic(span));
                self.with_value_context(|s| {
                    s.infer_expression(*spread_expr, &Type::error(reported))
                });
                reported
            } else {
                let Some(spelling) = named_ty.spelling() else {
                    unreachable!("a type conversion callee names an alias")
                };
                self.sink.report(infer::type_conversion_arity(
                    unqualified_name(&spelling.alias),
                    args.len(),
                    span,
                ))
            };

            let error_ty = Type::error(reported);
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

        let arg = args
            .into_iter()
            .next()
            .expect("a type conversion has one argument");
        let new_arg = self.with_value_context(|s| s.infer_expression(arg, underlying_fn));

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

    pub(super) fn is_rejected_go_type_builtin(&self, callee: &Expression) -> bool {
        let callee = callee.unwrap_parens();
        matches!(callee, Expression::Identifier { value, .. } if matches!(value.as_str(), "new" | "make"))
            && callee.get_type().resolve_in(&self.env).is_error()
    }

    pub(super) fn check_assert_type_target(&mut self, return_ty: &Type, span: Span) {
        let resolved_return = return_ty.resolve_in(&self.env);
        let Some(asserted_ty) = resolved_return.inner() else {
            return;
        };
        let asserted_ty = asserted_ty.resolve_in(&self.env);
        if contains_write_permission(&asserted_ty) {
            self.sink.push(infer::assert_type_grants_permission(
                &asserted_ty.to_string(),
                span,
            ));
        } else if asserted_ty.contains_type_parameter() {
            self.sink.push(infer::assert_type_needs_concrete(
                &asserted_ty.to_string(),
                span,
            ));
        }
    }

    pub(super) fn check_redundant_assert_type(
        &mut self,
        return_ty: &Type,
        args: &[Expression],
        span: Span,
    ) {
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

        if value_ty.same_spelling_as(&asserted_ty) {
            self.sink
                .push(infer::redundant_assert_type(&asserted_ty, span));
        }
    }
}
