use crate::infer::expressions::operators::literals::{
    LiteralKind, is_integer_literal_operand, is_literal_operand, is_numeric_literal,
    literal_can_adapt_to, operand_literal_kind, scaled_imaginary,
};
use crate::infer::expressions::operators::numeric::{
    is_integer_adaptation_target, is_integer_type,
};
use crate::infer::expressions::primitives::references::{ReferenceKind, into_reference_operand};
use crate::task::EnvResolve;
use crate::types::relate;
use syntax::ast::{BinaryOperator, Expression, Span, UnaryOperator};
use syntax::program::OperandConversion;
use syntax::types::{NumericFamily, SimpleKind, Type};

use BinaryOperator::*;
use UnaryOperator::*;

use crate::infer::core::context::InferCtx;
use crate::types::comparability::BuiltinBound;

mod casts;
mod literals;
mod numeric;

pub(super) struct InferredOperand {
    pub(super) expression: Expression,
    pub(super) ty: Type,
}

impl InferredOperand {
    pub(super) fn new(expression: Expression, ty: Type) -> Self {
        Self { expression, ty }
    }
}

struct BinaryOperand<'a> {
    ty: &'a Type,
    span: Span,
    imaginary_coefficient: Option<f64>,
}

struct BinaryOperands<'a> {
    left: BinaryOperand<'a>,
    right: BinaryOperand<'a>,
}

impl InferCtx<'_> {
    pub(super) fn infer_unary(
        &mut self,
        operator: UnaryOperator,
        operand: Box<Expression>,
        expected_ty: &Type,
        span: Span,
    ) -> Expression {
        let propagate_to_operand = {
            let resolved = expected_ty.resolve_in(&self.env);
            match operator {
                Negative => {
                    resolved.is_numeric() || self.store.has_underlying_numeric_type(&resolved)
                }
                Not => self.store.underlying_simple_kind(&resolved) == Some(SimpleKind::Bool),
                _ => false,
            }
        };
        let operand_expected_ty = if propagate_to_operand {
            expected_ty.clone()
        } else {
            self.new_type_var()
        };

        let new_expression = if operator == Deref
            && matches!(operand.unwrap_parens(), Expression::Reference { .. })
        {
            let (operand, reference_span) = into_reference_operand(*operand);
            let checked =
                self.with_value_context(|this| this.check_reference(operand, reference_span));
            if let ReferenceKind::Fresh(_) = checked.kind {
                let value = self.finish_reference_value(checked);
                self.unify(expected_ty, &value.get_type(), &span);
                return value;
            }
            self.finish_reference_recorded(checked, reference_span, &operand_expected_ty)
        } else {
            self.with_value_context(|this| this.infer_expression(*operand, &operand_expected_ty))
        };
        let operand_span = new_expression.get_span();

        let checkpoint = self.sink.checkpoint();
        let expression_ty = match operator {
            Negative => {
                let resolved = operand_expected_ty.resolve_in(&self.env);
                if resolved.is_numeric() || self.store.underlying_numeric_type(&resolved).is_some()
                {
                    let is_literal = is_numeric_literal(&new_expression);
                    if !self.is_inside_constant_expression() {
                        // A Lisette rule, so a newtype such as `fs.FileMode` stays exempt.
                        let unsigned = self
                            .store
                            .unaliased(&resolved)
                            .simple_kind()
                            .is_some_and(SimpleKind::is_unsigned_int);
                        if unsigned && !is_literal {
                            let type_name = resolved
                                .display_name()
                                .map(|name| name.to_string())
                                .unwrap_or_default();
                            self.sink
                                .push(diagnostics::infer::cannot_negate_unsigned(&type_name, span));
                        }
                        self.check_negative_literal_overflow(&new_expression, &resolved, span);
                    }
                    operand_expected_ty.clone()
                } else {
                    if !resolved.is_error() {
                        self.sink
                            .push(diagnostics::infer::not_numeric(&resolved, operand_span));
                    }
                    operand_expected_ty.clone()
                }
            }
            Not => {
                let resolved = operand_expected_ty.resolve_in(&self.env);
                if !resolved.is_boolean()
                    && self.store.underlying_simple_kind(&resolved) == Some(SimpleKind::Bool)
                {
                    operand_expected_ty.clone()
                } else {
                    let bool_ty = Type::bool();
                    self.unify(&bool_ty, &operand_expected_ty, &span);
                    bool_ty
                }
            }
            BitwiseNot => {
                let resolved = operand_expected_ty.resolve_in(&self.env);
                if resolved.is_error()
                    || matches!(resolved, Type::Var { .. })
                    || is_integer_type(&resolved, &self.env, self.store)
                {
                    operand_expected_ty.clone()
                } else {
                    self.sink
                        .push(diagnostics::infer::not_integer(&resolved, operand_span));
                    operand_expected_ty.clone()
                }
            }
            Deref => {
                let inner_ty = self.new_type_var();
                let ref_ty = self.declarer().type_reference(inner_ty.clone());
                self.unify(&ref_ty, &operand_expected_ty, &span);
                inner_ty
            }
        };
        let expression_ty = if let Some(reported) = self.sink.error_since(&checkpoint) {
            Type::Error(reported)
        } else {
            expression_ty
        };

        self.unify(expected_ty, &expression_ty, &span);

        Expression::Unary {
            id: self.fresh_expression_id(),
            operator,
            expression: new_expression.into(),
            ty: expression_ty,
            span,
        }
    }

    pub(super) fn infer_binary(
        &mut self,
        operator: BinaryOperator,
        left_operand: Box<Expression>,
        right_operand: Box<Expression>,
        expected_ty: &Type,
        span: Span,
    ) -> Expression {
        if let Some(target_ty) =
            self.literal_arithmetic_target(operator, &left_operand, &right_operand, expected_ty)
        {
            return self.infer_literal_arithmetic(
                *left_operand,
                (operator, right_operand, span),
                &target_ty,
                expected_ty,
            );
        }

        if matches!(*left_operand, Expression::Binary { .. }) {
            let mut stack = vec![(operator, right_operand, span)];
            let mut current = *left_operand;
            while !is_literal_operand(&current)
                && let Expression::Binary {
                    operator: op,
                    left,
                    right,
                    span: s,
                    ..
                } = current
            {
                stack.push((op, right, s));
                current = *left;
            }
            let mut left = if is_literal_operand(&current) {
                let (op, right, s) = stack.pop().expect("a chain has an operation");
                let result_ty = if stack.is_empty() {
                    expected_ty.clone()
                } else {
                    self.new_type_var()
                };
                let inferred = self.infer_binary_impl(op, Box::new(current), right, &result_ty, s);
                if !stack.is_empty() {
                    self.record_value_use(&inferred, &result_ty, Vec::new());
                }
                InferredOperand::new(inferred, result_ty)
            } else {
                let left_ty = self.new_type_var();
                let left_inferred = self.infer_expression(current, &left_ty);
                InferredOperand::new(left_inferred, left_ty)
            };
            while let Some((op, right, s)) = stack.pop() {
                let result_ty = if stack.is_empty() {
                    expected_ty.clone()
                } else {
                    self.new_type_var()
                };
                left = self.infer_binary_with_left(op, left, right, &result_ty, s);
                if !stack.is_empty() {
                    self.record_value_use(&left.expression, &result_ty, Vec::new());
                }
            }
            return left.expression;
        }

        self.infer_binary_impl(operator, left_operand, right_operand, expected_ty, span)
    }

    /// Infer a binary expression where the left operand is already inferred.
    /// Returns the inferred expression and its result type.
    pub(super) fn infer_binary_with_left(
        &mut self,
        operator: BinaryOperator,
        left: InferredOperand,
        right_operand: Box<Expression>,
        expected_ty: &Type,
        span: Span,
    ) -> InferredOperand {
        let right_operand_ty = self.new_type_var();

        let right_literal_kind = operand_literal_kind(operator, &right_operand);
        let is_right_literal = !matches!(right_literal_kind, LiteralKind::None);

        let new_right_operand = self.with_value_context(|s| {
            if is_right_literal {
                let left_resolved = left.ty.resolve_in(&s.env);
                if literal_can_adapt_to(&right_literal_kind, &left_resolved, self.store) {
                    let _ = s.try_unify(&right_operand_ty, &left_resolved, &span);
                }
            }
            s.infer_expression(*right_operand, &right_operand_ty)
        });

        let right = InferredOperand::new(new_right_operand, right_operand_ty);
        self.finish_binary(operator, left, right, expected_ty, span)
    }

    fn infer_binary_impl(
        &mut self,
        operator: BinaryOperator,
        left_operand: Box<Expression>,
        right_operand: Box<Expression>,
        expected_ty: &Type,
        span: Span,
    ) -> Expression {
        let left_operand_ty = self.new_type_var();
        let right_operand_ty = self.new_type_var();

        if matches!(operator, ShiftLeft | ShiftRight)
            && is_integer_literal_operand(&left_operand)
            && is_integer_adaptation_target(&expected_ty.resolve_in(&self.env), self.store)
        {
            let (left, right) = self.with_value_context(|s| {
                let left = s.infer_expression(*left_operand, expected_ty);
                let right = s.infer_expression(*right_operand, &right_operand_ty);
                (left, right)
            });
            let left = InferredOperand::new(left, expected_ty.clone());
            let right = InferredOperand::new(right, right_operand_ty);
            return self
                .finish_binary(operator, left, right, expected_ty, span)
                .expression;
        }

        // Check for numeric literals before inference so we can propagate
        // type information from the non-literal operand to the literal.
        // This enables coercion like `b == 0` where b: float64 → 0 becomes float64.
        //
        // Integer literals adapt when the target `is_numeric()` (int, float, etc.).
        // Float literals adapt when the target is a float or complex type, and
        // imaginary literals adapt only when the target is a complex type.
        let left_literal_kind = operand_literal_kind(operator, &left_operand);
        let right_literal_kind = operand_literal_kind(operator, &right_operand);
        let is_left_literal = !matches!(left_literal_kind, LiteralKind::None);
        let is_right_literal = !matches!(right_literal_kind, LiteralKind::None);

        let (new_left_operand, new_right_operand) = self.with_value_context(|s| {
            if is_left_literal && !is_right_literal {
                // Infer the non-literal (right) first so its resolved type
                // can guide the literal's type adaptation.
                let right = s.infer_expression(*right_operand, &right_operand_ty);
                let right_resolved = right_operand_ty.resolve_in(&s.env);
                if literal_can_adapt_to(&left_literal_kind, &right_resolved, self.store) {
                    let _ = s.try_unify(&left_operand_ty, &right_resolved, &span);
                }
                let left = s.infer_expression(*left_operand, &left_operand_ty);
                (left, right)
            } else {
                let left = s.infer_expression(*left_operand, &left_operand_ty);
                if is_right_literal {
                    let left_resolved = left_operand_ty.resolve_in(&s.env);
                    if literal_can_adapt_to(&right_literal_kind, &left_resolved, self.store) {
                        let _ = s.try_unify(&right_operand_ty, &left_resolved, &span);
                    }
                }
                let right = s.infer_expression(*right_operand, &right_operand_ty);
                (left, right)
            }
        });

        let left = InferredOperand::new(new_left_operand, left_operand_ty);
        let right = InferredOperand::new(new_right_operand, right_operand_ty);
        self.finish_binary(operator, left, right, expected_ty, span)
            .expression
    }

    fn finish_binary(
        &mut self,
        operator: BinaryOperator,
        left: InferredOperand,
        right: InferredOperand,
        expected_ty: &Type,
        span: Span,
    ) -> InferredOperand {
        if matches!(operator, And | Or)
            && let Some(span) = Self::find_propagate(&right.expression)
        {
            self.sink
                .push(diagnostics::infer::propagate_in_condition(span));
        }

        let checkpoint = self.sink.checkpoint();
        let (expression_ty, conversion) = self.resolve_binary_type(
            &operator,
            BinaryOperands {
                left: BinaryOperand {
                    ty: &left.ty,
                    span: left.expression.get_span(),
                    imaginary_coefficient: left.expression.imaginary_coefficient(),
                },
                right: BinaryOperand {
                    ty: &right.ty,
                    span: right.expression.get_span(),
                    imaginary_coefficient: right.expression.imaginary_coefficient(),
                },
            },
            span,
        );
        let reported = self.sink.error_since(&checkpoint);
        let expression_ty = if let Some(reported) = reported {
            self.facts.add_type_error_span(span);
            Type::Error(reported)
        } else {
            expression_ty
        };

        self.unify(expected_ty, &expression_ty, &span);

        let id = self.fresh_expression_id();
        if reported.is_none()
            && let Some(conversion) = conversion
        {
            self.facts.add_operand_conversion(id, conversion);
        }
        let expression = Expression::Binary {
            id,
            operator,
            left: left.expression.into(),
            right: right.expression.into(),
            ty: expression_ty.clone(),
            span,
        };
        InferredOperand::new(expression, expression_ty)
    }

    /// Resolve the result type of a binary operation given already-inferred operand types, with the operand that converts to the type of the other.
    fn resolve_binary_type(
        &mut self,
        operator: &BinaryOperator,
        operands: BinaryOperands<'_>,
        span: Span,
    ) -> (Type, Option<OperandConversion>) {
        let left_operand_ty = operands.left.ty;
        let right_operand_ty = operands.right.ty;
        let left_span = &operands.left.span;
        let right_span = &operands.right.span;
        let resolved_left_operand = left_operand_ty.resolve_in(&self.env);
        let resolved_right_operand = right_operand_ty.resolve_in(&self.env);
        let same_operand_types =
            relate::identical(self.store, &resolved_left_operand, &resolved_right_operand);
        let mut conversion = None;
        let ty = match operator {
            Equal | NotEqual => {
                if !self.report_named_type_boundary(
                    &resolved_left_operand,
                    &resolved_right_operand,
                    span,
                ) {
                    if self.numerically_compatible(&resolved_left_operand, &resolved_right_operand)
                    {
                        conversion = self.plain_operand_conversion(
                            &resolved_left_operand,
                            &resolved_right_operand,
                        );
                    } else {
                        self.unify_binary_operands(
                            operator,
                            left_operand_ty,
                            right_operand_ty,
                            &span,
                        );
                    }
                }
                let operands_match = relate::identical(
                    self.store,
                    &left_operand_ty.resolve_in(&self.env),
                    &right_operand_ty.resolve_in(&self.env),
                );
                if self.ensure_comparable(left_operand_ty, left_span, operands_match) {
                    self.ensure_comparable(right_operand_ty, right_span, operands_match);
                }
                Type::bool()
            }

            And | Or => {
                if self.report_named_type_boundary(
                    &resolved_left_operand,
                    &resolved_right_operand,
                    span,
                ) {
                    left_operand_ty.clone()
                } else if self.store.underlying_simple_kind(&resolved_left_operand)
                    == Some(SimpleKind::Bool)
                    || self.store.underlying_simple_kind(&resolved_right_operand)
                        == Some(SimpleKind::Bool)
                {
                    self.unify_binary_operands(operator, left_operand_ty, right_operand_ty, &span);
                    left_operand_ty.clone()
                } else {
                    let bool_ty = Type::bool();
                    self.unify(left_operand_ty, &bool_ty, &span);
                    self.unify(right_operand_ty, &bool_ty, &span);
                    bool_ty
                }
            }

            LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual => {
                if self.report_named_type_boundary(
                    &resolved_left_operand,
                    &resolved_right_operand,
                    span,
                ) {
                    return (Type::bool(), None);
                }

                if self.numerically_compatible(&resolved_left_operand, &resolved_right_operand)
                    && self.store.is_orderable(&resolved_left_operand)
                    && self.store.is_orderable(&resolved_right_operand)
                {
                    conversion = self
                        .plain_operand_conversion(&resolved_left_operand, &resolved_right_operand);
                    Type::bool()
                } else {
                    let (_, mismatched) = self.tracking_diagnostics(|this| {
                        this.unify_binary_operands(
                            operator,
                            left_operand_ty,
                            right_operand_ty,
                            &span,
                        );
                    });
                    if !mismatched {
                        self.ensure_orderable(left_operand_ty, left_span);
                    }
                    Type::bool()
                }
            }

            Addition => {
                if let Some((result_ty, converts)) = self.try_operation_with_numeric_alias(
                    operator,
                    &resolved_left_operand,
                    &resolved_right_operand,
                    &span,
                ) {
                    conversion = converts;
                    result_ty
                } else if self.report_named_type_boundary(
                    &resolved_left_operand,
                    &resolved_right_operand,
                    span,
                ) {
                    left_operand_ty.clone()
                } else {
                    let is_string_like = |ty: &Type| {
                        self.store.underlying_simple_kind(ty) == Some(SimpleKind::String)
                    };
                    let ordered_parameter = same_operand_types
                        && matches!(&resolved_left_operand, Type::Parameter(name)
                            if self.parameter_satisfies_bound(name, BuiltinBound::Ordered));
                    let numeric_ok = if ordered_parameter {
                        true
                    } else if !is_string_like(&resolved_left_operand)
                        && !is_string_like(&resolved_right_operand)
                    {
                        let left_ok =
                            self.ensure_numeric_for_binary(operator, left_operand_ty, left_span);
                        if same_operand_types {
                            left_ok
                        } else {
                            self.ensure_numeric_for_binary(operator, right_operand_ty, right_span)
                                && left_ok
                        }
                    } else {
                        true
                    };

                    if numeric_ok {
                        self.unify_binary_operands(
                            operator,
                            left_operand_ty,
                            right_operand_ty,
                            &span,
                        );
                    }
                    left_operand_ty.clone()
                }
            }

            Subtraction | Multiplication | Division | Remainder => {
                if matches!(operator, Remainder)
                    && let Some(family) = [&resolved_left_operand, &resolved_right_operand]
                        .into_iter()
                        .filter_map(|ty| self.store.underlying_numeric_type(ty)?.numeric_family())
                        .find(|family| !family.is_integer())
                {
                    self.sink.push(diagnostics::infer::modulo_not_supported(
                        family == NumericFamily::Complex,
                        span,
                    ));
                }

                if let Some((result_ty, converts)) = self.try_operation_with_numeric_alias(
                    operator,
                    &resolved_left_operand,
                    &resolved_right_operand,
                    &span,
                ) {
                    conversion = converts;
                    result_ty
                } else if let Some((float_ty, coefficient)) = scaled_imaginary(
                    operator,
                    &operands,
                    &resolved_left_operand,
                    &resolved_right_operand,
                ) {
                    self.check_float_literal_overflow(coefficient, &float_ty, span);
                    Type::Simple(if float_ty.is_simple(SimpleKind::Float32) {
                        SimpleKind::Complex64
                    } else {
                        SimpleKind::Complex128
                    })
                } else {
                    let left_ok =
                        self.ensure_numeric_for_binary(operator, left_operand_ty, left_span);
                    let right_ok = if same_operand_types {
                        left_ok
                    } else {
                        self.ensure_numeric_for_binary(operator, right_operand_ty, right_span)
                    };
                    if left_ok && right_ok {
                        self.unify_binary_operands(
                            operator,
                            left_operand_ty,
                            right_operand_ty,
                            &span,
                        );
                    }
                    left_operand_ty.clone()
                }
            }

            BitwiseAnd | BitwiseOr | BitwiseXor | BitwiseAndNot => {
                if let Some((result_ty, converts)) = self.try_operation_with_numeric_alias(
                    operator,
                    &resolved_left_operand,
                    &resolved_right_operand,
                    &span,
                ) {
                    conversion = converts;
                    result_ty
                } else {
                    let left_ok =
                        self.ensure_integer_for_binary(operator, left_operand_ty, left_span);
                    let right_ok = if same_operand_types {
                        left_ok
                    } else {
                        self.ensure_integer_for_binary(operator, right_operand_ty, right_span)
                    };
                    if left_ok && right_ok {
                        self.unify_binary_operands(
                            operator,
                            left_operand_ty,
                            right_operand_ty,
                            &span,
                        );
                    }
                    left_operand_ty.clone()
                }
            }

            ShiftLeft | ShiftRight => {
                self.ensure_integer_for_binary(operator, left_operand_ty, left_span);
                self.ensure_integer_for_binary(operator, right_operand_ty, right_span);
                left_operand_ty.clone()
            }

            Pipeline => {
                unreachable!("pipeline expressions are lowered before binary inference")
            }
        };
        if let Some(conversion) = conversion
            && self.reject_narrowing_conversion(
                conversion,
                &resolved_left_operand,
                &resolved_right_operand,
                span,
            )
        {
            return (ty, None);
        }
        (ty, conversion)
    }

    fn unify_binary_operands(
        &mut self,
        operator: &BinaryOperator,
        left_operand_ty: &Type,
        right_operand_ty: &Type,
        span: &Span,
    ) {
        let (unification, reported) = self
            .tracking_diagnostics(|this| this.try_unify(left_operand_ty, right_operand_ty, span));
        if unification.is_err() {
            if !reported
                && self
                    .try_unify(right_operand_ty, left_operand_ty, span)
                    .is_ok()
            {
                return;
            }

            let left_resolved = left_operand_ty.resolve_in(&self.env);
            let right_resolved = right_operand_ty.resolve_in(&self.env);
            self.sink
                .push(diagnostics::infer::binary_operator_type_mismatch(
                    operator,
                    &left_resolved,
                    &right_resolved,
                    *span,
                ));
        }
    }

    pub(super) fn infer_range(
        &mut self,
        start: Option<Box<Expression>>,
        end: Option<Box<Expression>>,
        inclusive: bool,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;
        let element_ty = self.new_type_var();

        let (new_start, new_end) = self.with_value_context(|s| {
            let start =
                start.map(|expression| Box::new(s.infer_expression(*expression, &element_ty)));
            let end = end.map(|expression| Box::new(s.infer_expression(*expression, &element_ty)));
            (start, end)
        });

        let range_ty = match (&new_start, &new_end, inclusive) {
            (Some(_), Some(_), false) => self.declarer().type_range(store, element_ty.clone()),
            (Some(_), Some(_), true) => self
                .declarer()
                .type_range_inclusive(store, element_ty.clone()),
            (Some(_), None, _) => self.declarer().type_range_from(store, element_ty.clone()),
            (None, Some(_), false) => self.declarer().type_range_to(store, element_ty.clone()),
            (None, Some(_), true) => self
                .declarer()
                .type_range_to_inclusive(store, element_ty.clone()),
            (None, None, _) => {
                self.sink
                    .push(diagnostics::infer::range_full_not_valid_expression(span));
                let error_ty = self.new_type_var();
                self.declarer().type_range(store, error_ty)
            }
        };

        self.unify(expected_ty, &range_ty, &span);

        Expression::Range {
            id: self.fresh_expression_id(),
            start: new_start,
            end: new_end,
            inclusive,
            ty: range_ty,
            span,
        }
    }
}
