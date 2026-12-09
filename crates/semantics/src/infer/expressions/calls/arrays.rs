use crate::infer::core::context::InferCtx;
use crate::infer::expressions::call_effects::CallKind;
use crate::task::EnvResolve;
use crate::types::zero::MapZero;
use diagnostics::infer;
use syntax::ast::{
    Annotation, CallTypeArguments, Expression, IdentifierResolution, Literal, Span, UnaryOperator,
};
use syntax::package_id::PRELUDE_PACKAGE_ID;
use syntax::program::CallOperation;
use syntax::resolution::{DotAccessResolution, NativeTypeKind};
use syntax::types::{CompoundKind, SubstitutionMap, Symbol, Type, TypeKind};

pub(super) struct ArrayFromCall {
    pub(super) callee: Box<Expression>,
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
            self.sink
                .push(infer::negative_size_literal(what, arg.get_span()));
        }
    }

    pub(super) fn infer_array_new_call(
        &mut self,
        callee: &Expression,
        args: Vec<Expression>,
        type_args: Vec<Annotation>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;

        let resolved = if type_args.is_empty() {
            let peeled = expected_ty.resolve_in(&self.env);
            match peeled.kind() {
                TypeKind::Array { length, element } => Some((element.as_ref().clone(), *length)),
                _ => {
                    self.sink.push(infer::array_new_cannot_infer_size(span));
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
                .push(infer::array_type_arity(type_args.len(), span));
            None
        };

        if !args.is_empty() {
            self.sink
                .push(infer::array_new_takes_no_arguments(args.len(), span));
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
                let array_ty = TypeKind::Array {
                    length: len,
                    element: Box::new(elem),
                }
                .into();
                let from_package = self.cursor.package_id().to_string();
                if let Err(no_zero) = self.has_zero(&array_ty, &from_package, MapZero::Built) {
                    self.sink.push(infer::array_new_no_zero(
                        &no_zero.leaf_ty.stringify(),
                        no_zero.leaf_ty.is_type_parameter(),
                        span,
                    ));
                }
                array_ty
            }
            None => Type::error(
                self.sink
                    .delay_error("an `Array.new` size was rejected without a diagnostic"),
            ),
        };

        self.unify(expected_ty, &array_ty, &span);

        let callee_ty = Type::function(Vec::new(), Vec::new(), Box::new(array_ty.clone()));
        let callee_expression = self.array_constructor_callee(callee, &array_ty, callee_ty);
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
            callee,
            args,
            spread,
            type_args,
            span,
        } = call;

        let store = self.store;

        let resolved = if type_args.is_empty() {
            let shape = self.expected_option_array_element_and_length(expected_ty);
            if shape.is_none() {
                self.sink.push(infer::array_from_cannot_infer_size(span));
            }
            shape
        } else if type_args.len() == 2 {
            let elem = self.declarer().convert_to_type(store, &type_args[0], &span);
            self.declarer()
                .resolve_array_size(store, &type_args[1])
                .map(|length| (elem, length))
        } else {
            self.sink
                .push(infer::array_type_arity(type_args.len(), span));
            None
        };

        if let Some(spread_expr) = spread {
            let reported = self
                .sink
                .report(infer::spread_on_non_variadic(spread_expr.get_span()));
            self.with_value_context(|s| s.infer_expression(*spread_expr, &Type::error(reported)));
        } else if args.len() != 1 {
            self.sink
                .push(infer::array_from_takes_one_argument(args.len(), span));
        }

        let element_ty = resolved.as_ref().map(|(elem, _)| elem.clone());
        let new_args: Vec<Expression> = args
            .into_iter()
            .enumerate()
            .map(|(index, arg)| {
                let want = match (index, &element_ty) {
                    (0, Some(elem)) => Type::compound(CompoundKind::Slice, vec![elem.clone()]),
                    _ => self.new_type_var(),
                };
                self.with_value_context(|s| s.infer_expression(arg, &want))
            })
            .collect();

        let call_ty = match resolved {
            Some((elem, len)) => {
                let array_ty = TypeKind::Array {
                    length: len,
                    element: Box::new(elem),
                };
                Type::option_of(array_ty.into())
            }
            None => Type::error(
                self.sink
                    .delay_error("an `Array.from` size was rejected without a diagnostic"),
            ),
        };

        self.unify(expected_ty, &call_ty, &span);

        let callee_ty = Type::function(Vec::new(), Vec::new(), Box::new(call_ty.clone()));
        let callee_expression = self.array_constructor_callee(&callee, &call_ty, callee_ty);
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

    fn array_constructor_callee(
        &mut self,
        callee: &Expression,
        owner_ty: &Type,
        callee_ty: Type,
    ) -> Expression {
        let callee = callee.unwrap_parens();
        let (owner_span, member, member_span) = match callee {
            Expression::DotAccess {
                expression,
                member,
                member_span,
                ..
            } => (expression.get_span(), member.clone(), *member_span),
            _ => (callee.get_span(), Default::default(), callee.get_span()),
        };
        let owner = Expression::Identifier {
            id: self.fresh_expression_id(),
            value: "Array".into(),
            ty: owner_ty.clone(),
            span: owner_span,
            name_span: owner_span,
            resolution: IdentifierResolution::Definition {
                name: Symbol::from_parts(PRELUDE_PACKAGE_ID, "Array"),
                instantiation: SubstitutionMap::default(),
            },
        };
        self.record_value_use(&owner, owner_ty, Vec::new());
        let callee_expression = Expression::DotAccess {
            id: self.fresh_expression_id(),
            expression: Box::new(owner),
            member,
            ty: callee_ty,
            span: callee.get_span(),
            member_span,
            resolution: DotAccessResolution::BuiltinConstructor,
        };
        self.record_value_use(
            &callee_expression,
            &callee_expression.get_type(),
            Vec::new(),
        );
        callee_expression
    }

    fn expected_option_array_element_and_length(&self, expected_ty: &Type) -> Option<(Type, u64)> {
        let peeled = expected_ty.resolve_in(&self.env);
        if !peeled.is_option() {
            return None;
        }
        let inner = peeled.get_type_params()?.first()?;
        match inner.resolve_in(&self.env).into_kind() {
            TypeKind::Array { length, element } => Some((element.as_ref().clone(), length)),
            _ => None,
        }
    }
}
