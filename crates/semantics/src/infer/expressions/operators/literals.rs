use crate::infer::core::context::InferCtx;
use crate::infer::expressions::operators::numeric::is_integer_adaptation_target;
use crate::infer::expressions::operators::{BinaryOperands, InferredOperand};
use crate::model::store::Store;
use crate::task::EnvResolve;
use BinaryOperator::*;
use UnaryOperator::*;
use syntax::ast::{BinaryOperator, Expression, Literal, Span, UnaryOperator};
use syntax::constant::{self, Literals, Value};
use syntax::types::{self, ScaledImaginary, SimpleKind, Type};

pub(crate) fn is_float_literal(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Literal {
            literal: Literal::Float { .. },
            ..
        } => true,
        Expression::Unary {
            operator: Negative,
            expression,
            ..
        } => is_float_literal(expression),
        _ => false,
    }
}

pub(super) fn is_numeric_literal(expression: &Expression) -> bool {
    match expression {
        Expression::Literal {
            literal: Literal::Integer { .. } | Literal::Float { .. },
            ..
        } => true,
        Expression::Paren { expression, .. } => is_numeric_literal(expression),
        _ => false,
    }
}

fn folds_to_integer(expression: &Expression) -> bool {
    is_literal_operation(expression)
        && matches!(
            constant::value_of(expression, &Literals),
            Some(Value::Integer(_) | Value::Rune(_))
        )
}

fn is_literal_operation(expression: &Expression) -> bool {
    match expression {
        Expression::Literal { .. } => true,
        Expression::Paren { expression, .. } | Expression::Unary { expression, .. } => {
            is_literal_operation(expression)
        }
        Expression::Binary { left, right, .. } => {
            is_literal_operation(left) && is_literal_operation(right)
        }
        _ => false,
    }
}

pub(crate) enum LiteralKind {
    Integer,
    IntegerExpression,
    Float,
    Imaginary,
    String,
    Boolean,
    None,
}

fn literal_kind(expression: &Expression) -> LiteralKind {
    match expression {
        Expression::Literal {
            literal: Literal::Integer { .. },
            ..
        } => LiteralKind::Integer,
        Expression::Literal {
            literal: Literal::Float { .. },
            ..
        } => LiteralKind::Float,
        Expression::Literal {
            literal: Literal::Imaginary(_),
            ..
        } => LiteralKind::Imaginary,
        Expression::Literal {
            literal: Literal::String { .. },
            ..
        } => LiteralKind::String,
        Expression::Literal {
            literal: Literal::Boolean(_),
            ..
        } => LiteralKind::Boolean,
        Expression::Paren { expression, .. } => literal_kind(expression),
        Expression::Unary {
            operator: Negative | BitwiseNot | Not,
            expression,
            ..
        } => literal_kind(expression),
        Expression::Binary { .. } if folds_to_integer(expression) => LiteralKind::IntegerExpression,
        Expression::Binary { .. } => match literal_arithmetic_kind(expression) {
            Some(LiteralArithmeticKind::Float) => LiteralKind::Float,
            Some(LiteralArithmeticKind::Imaginary) => LiteralKind::Imaginary,
            Some(LiteralArithmeticKind::Integer) | None => LiteralKind::None,
        },
        _ => LiteralKind::None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LiteralArithmeticKind {
    Integer,
    Float,
    Imaginary,
}

fn literal_arithmetic_kind(expression: &Expression) -> Option<LiteralArithmeticKind> {
    match expression {
        Expression::Literal { literal, .. } => match literal {
            Literal::Integer { .. } | Literal::Char(_) => Some(LiteralArithmeticKind::Integer),
            Literal::Float { .. } => Some(LiteralArithmeticKind::Float),
            Literal::Imaginary(_) => Some(LiteralArithmeticKind::Imaginary),
            _ => None,
        },
        Expression::Paren { expression, .. }
        | Expression::Unary {
            operator: Negative,
            expression,
            ..
        } => literal_arithmetic_kind(expression),
        Expression::Binary {
            operator,
            left,
            right,
            ..
        } if is_literal_arithmetic_operator(*operator) => {
            Some(literal_arithmetic_kind(left)?.max(literal_arithmetic_kind(right)?))
        }
        _ => None,
    }
}

pub(super) fn is_numeric_constant_operand(expression: &Expression) -> bool {
    folds_to_integer(expression)
        || literal_arithmetic_kind(expression)
            .is_some_and(|kind| kind > LiteralArithmeticKind::Integer)
}

fn is_literal_arithmetic_operator(operator: BinaryOperator) -> bool {
    matches!(operator, Addition | Subtraction | Multiplication | Division)
}

pub(super) fn scaled_imaginary(
    store: &Store,
    operator: &BinaryOperator,
    operands: &BinaryOperands<'_>,
    resolved_left: &Type,
    resolved_right: &Type,
) -> Option<(Type, f64)> {
    if !matches!(operator, Multiplication) {
        return None;
    }
    match types::scaled_imaginary(
        operands.left.imaginary_coefficient,
        store.unaliased(resolved_left).is_float(),
        operands.right.imaginary_coefficient,
        store.unaliased(resolved_right).is_float(),
    )? {
        ScaledImaginary::FloatLeft(coefficient) => Some((resolved_left.clone(), coefficient)),
        ScaledImaginary::FloatRight(coefficient) => Some((resolved_right.clone(), coefficient)),
    }
}

pub(super) fn operand_literal_kind(operator: BinaryOperator, operand: &Expression) -> LiteralKind {
    match literal_kind(operand) {
        LiteralKind::IntegerExpression if matches!(operator, ShiftLeft | ShiftRight) => {
            LiteralKind::None
        }
        kind => kind,
    }
}

pub(crate) fn literal_can_adapt_to(kind: &LiteralKind, target: &Type, store: &Store) -> bool {
    let named_backed_by = |k: SimpleKind| {
        matches!(target, Type::Nominal { .. }) && store.underlying_simple_kind(target) == Some(k)
    };
    match kind {
        LiteralKind::Integer => store.literal_adaptation_target(target).is_some(),
        LiteralKind::IntegerExpression => is_integer_adaptation_target(target, store),
        LiteralKind::Float => store
            .literal_adaptation_target(target)
            .is_some_and(|underlying| {
                let underlying = store.unaliased(&underlying);
                underlying.is_float() || underlying.is_complex()
            }),
        LiteralKind::Imaginary => store
            .literal_adaptation_target(target)
            .is_some_and(|underlying| store.unaliased(&underlying).is_complex()),
        LiteralKind::String => named_backed_by(SimpleKind::String),
        LiteralKind::Boolean => named_backed_by(SimpleKind::Bool),
        LiteralKind::None => false,
    }
}

pub(super) fn is_integer_literal_operand(expression: &Expression) -> bool {
    matches!(
        literal_kind(expression),
        LiteralKind::Integer | LiteralKind::IntegerExpression
    )
}

pub(super) fn shifts_integer_literal(expression: &Expression) -> bool {
    matches!(
        expression.unwrap_parens(),
        Expression::Binary { operator: ShiftLeft | ShiftRight, left, .. }
            if is_integer_literal_operand(left)
    )
}

impl InferCtx<'_> {
    pub(crate) fn adapts_as_constant(&self, expression: &Expression, expected_ty: &Type) -> bool {
        let is_operation = match expression {
            Expression::Binary { .. } => true,
            Expression::Unary {
                operator: Negative,
                expression: operand,
                ..
            } => !is_numeric_literal(operand),
            Expression::Unary {
                operator: BitwiseNot,
                ..
            } => true,
            _ => false,
        };

        is_operation
            && is_integer_adaptation_target(&expected_ty.resolve_in(&self.env), self.store)
            && (self.is_inside_constant_expression() || folds_to_integer(expression))
    }

    pub(crate) fn infer_constant_operation(
        &mut self,
        expression: Expression,
        expected_ty: &Type,
    ) -> Expression {
        self.in_constant_expression(|this| match expression {
            Expression::Binary {
                operator,
                left,
                right,
                span,
                ..
            } => {
                let right_ty = if matches!(operator, ShiftLeft | ShiftRight) {
                    this.new_type_var()
                } else {
                    expected_ty.clone()
                };
                let (left, right) = this.with_value_context(|this| {
                    let left = this.infer_expression(*left, expected_ty);
                    let right = this.infer_expression(*right, &right_ty);
                    (left, right)
                });
                let left = InferredOperand::new(left, expected_ty.clone());
                let right = InferredOperand::new(right, right_ty);
                this.finish_binary(operator, left, right, expected_ty, span)
                    .expression
            }
            Expression::Unary {
                operator,
                expression: operand,
                span,
                ..
            } => {
                let operand =
                    this.with_value_context(|this| this.infer_expression(*operand, expected_ty));
                Expression::Unary {
                    id: this.fresh_expression_id(),
                    operator,
                    expression: operand.into(),
                    ty: expected_ty.clone(),
                    span,
                }
            }
            _ => unreachable!("adapts_as_constant admits only unary and binary operations"),
        })
    }

    pub(super) fn literal_arithmetic_target(
        &mut self,
        operator: BinaryOperator,
        left_operand: &Expression,
        right_operand: &Expression,
        expected_ty: &Type,
    ) -> Option<Type> {
        if !is_literal_arithmetic_operator(operator) {
            return None;
        }
        let kind =
            literal_arithmetic_kind(left_operand)?.max(literal_arithmetic_kind(right_operand)?);
        let literal_kind = match kind {
            LiteralArithmeticKind::Integer => return self.literal_tree_target().cloned(),
            LiteralArithmeticKind::Float => LiteralKind::Float,
            LiteralArithmeticKind::Imaginary => LiteralKind::Imaginary,
        };
        let resolved = expected_ty.resolve_in(&self.env);
        if literal_can_adapt_to(&literal_kind, &resolved, self.store) {
            return Some(resolved);
        }
        (kind == LiteralArithmeticKind::Imaginary).then(|| Type::Simple(SimpleKind::Complex128))
    }

    pub(super) fn infer_literal_arithmetic(
        &mut self,
        left_operand: Expression,
        last_step: (BinaryOperator, Box<Expression>, Span),
        target_ty: &Type,
        expected_ty: &Type,
    ) -> Expression {
        let mut stack = vec![last_step];
        let mut current = left_operand;
        while let Expression::Binary {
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
        let first = self.with_literal_tree_target(target_ty, |s| {
            s.with_value_context(|s| s.infer_expression(current, target_ty))
        });
        let mut left = InferredOperand::new(first, target_ty.clone());
        while let Some((op, right, s)) = stack.pop() {
            let result_ty = if stack.is_empty() {
                expected_ty
            } else {
                target_ty
            };
            let right = self.with_literal_tree_target(target_ty, |s| {
                s.with_value_context(|s| s.infer_expression(*right, target_ty))
            });
            let right = InferredOperand::new(right, target_ty.clone());
            left = self.finish_binary(op, left, right, result_ty, s);
            if !stack.is_empty() {
                self.record_value_use(&left.expression, result_ty, Vec::new());
            }
        }
        left.expression
    }
}
