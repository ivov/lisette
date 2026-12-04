use crate::infer::expressions::operators::literals::is_float_literal;
use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::{Expression, Literal, UnaryOperator};
use syntax::constant::{self, ConstantError, Value};
use syntax::types::{SimpleKind, Type};

pub(super) fn check(expression: &Expression, state: &mut FileVisitState) {
    let span = expression.get_span();
    if state.is_claimed(ClaimKind::ConstantOverflow, &span) {
        return;
    }
    let evaluation = constant::evaluate(expression, state);
    if matches!(evaluation, Ok(None)) {
        return;
    }

    claim_operands(expression, state);

    let ty = expression.get_type();
    if ty.contains_error()
        || is_negated_literal(expression)
        || is_checker_rejected_cast(expression, state)
    {
        return;
    }

    let error = match evaluation {
        Ok(Some(constant)) if constant.go_type.is_none() => {
            let Some(kind) = target_kind(&ty, &constant.value, state) else {
                return;
            };
            match constant::represent(constant.value, kind, span) {
                Ok(_) => return,
                Err(error) => error,
            }
        }
        Ok(_) => return,
        Err(error) => error,
    };

    report_constant_error(error, expression, &ty, state);
}

pub(super) fn claim_constant_subtree(expression: &Expression, state: &mut FileVisitState) {
    state.claim(ClaimKind::ConstantOverflow, expression.get_span());
    claim_operands(expression, state);
}

fn claim_operands(expression: &Expression, state: &mut FileVisitState) {
    if constant::builtin_length_receiver(expression).is_some() {
        return;
    }
    for child in expression.children() {
        state.claim(ClaimKind::ConstantOverflow, child.get_span());
        claim_operands(child, state);
    }
}

fn target_kind(ty: &Type, value: &Value, state: &FileVisitState) -> Option<SimpleKind> {
    if let Some(kind) = state.store.underlying_simple_kind(ty)
        && kind != SimpleKind::Unit
    {
        return Some(kind);
    }
    if !ty.is_unknown() && !state.store.is_interface(ty) {
        return None;
    }
    Some(match value {
        Value::Integer(_) => SimpleKind::Int,
        Value::Rune(_) => SimpleKind::Rune,
        Value::Float(_) => SimpleKind::Float64,
        Value::Complex(..) => SimpleKind::Complex128,
        Value::Bool(_) | Value::String(_) => return None,
    })
}

fn report_constant_error(
    error: ConstantError,
    expression: &Expression,
    ty: &Type,
    state: &FileVisitState,
) {
    let diagnostic = match error {
        ConstantError::Overflow {
            span,
            value,
            kind,
            in_conversion,
        } => {
            let Some((min, max)) = kind.integer_range() else {
                state.sink.push(diagnostics::infer::float_literal_overflow(
                    kind.leaf_name(),
                    span,
                ));
                return;
            };

            let at_root = span == expression.get_span();
            let type_name = if at_root {
                ty.to_string()
            } else {
                kind.leaf_name().to_string()
            };
            if at_root && is_integer_or_char_literal(expression) {
                diagnostics::infer::integer_literal_overflow(kind.sized_name(), min, max, span)
            } else if in_conversion {
                diagnostics::infer::constant_cast_overflow(
                    &span,
                    &type_name,
                    &value.to_string(),
                    min,
                    max,
                )
            } else {
                diagnostics::infer::constant_overflow(
                    &span,
                    &type_name,
                    &value.to_string(),
                    min,
                    max,
                )
            }
        }
        ConstantError::Truncated { span } => {
            diagnostics::infer::fractional_float_constant_int_cast(span)
        }
        ConstantError::TooLarge { span } => diagnostics::infer::constant_too_large(span),
        ConstantError::DivisionByZero { .. } | ConstantError::ShiftCount { .. } => return,
    };

    state.sink.push(diagnostic);
}

fn is_negated_literal(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => matches!(
            expression.unwrap_parens(),
            Expression::Literal {
                literal: Literal::Integer { .. },
                ..
            }
        ),
        Expression::Literal {
            literal: Literal::Integer {
                text: Some(text), ..
            },
            ..
        } => text.starts_with('-'),
        _ => false,
    }
}

fn is_integer_or_char_literal(expression: &Expression) -> bool {
    matches!(
        expression.unwrap_parens(),
        Expression::Literal {
            literal: Literal::Integer { .. } | Literal::Char(_),
            ..
        }
    )
}

fn is_checker_rejected_cast(expression: &Expression, state: &FileVisitState) -> bool {
    let Expression::Cast {
        expression: operand,
        ty,
        ..
    } = expression.unwrap_parens()
    else {
        return false;
    };
    let target_is_integer = state
        .store
        .underlying_simple_kind(ty)
        .is_some_and(|kind| kind.integer_range().is_some());
    (target_is_integer && is_float_literal(operand))
        || (state.store.has_underlying_rune(&operand.get_type())
            && state.store.has_underlying_byte(ty))
}
