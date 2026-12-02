use crate::infer::core::context::InferCtx;
use crate::infer::expressions::call_effects::CallKind;
use crate::types::zero::MapZero;
use syntax::ast::{
    Annotation, CallTypeArguments, Expression, IdentifierResolution, Literal, Span, UnaryOperator,
};
use syntax::program::{CallOperation, NativeTypeKind};
use syntax::types::{SubstitutionMap, Type};

pub(super) struct ArrayFromCall {
    pub(super) callee_span: Span,
    pub(super) args: Vec<Expression>,
    pub(super) spread: Option<Box<Expression>>,
    pub(super) type_args: Vec<Annotation>,
    pub(super) span: Span,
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

impl InferCtx<'_> {
    pub(super) fn check_negative_size_literal(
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
    pub(super) fn infer_array_new_call(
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

    pub(super) fn infer_array_from_call(
        &mut self,
        call: ArrayFromCall,
        expected_ty: &Type,
    ) -> Expression {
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
}
