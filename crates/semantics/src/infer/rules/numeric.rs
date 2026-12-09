use diagnostics::infer;
use syntax::ast::{Expression, Literal, Span};
use syntax::constant::evaluation::ConstantError;
use syntax::constant::value::Value;
use syntax::constant::{evaluation, value};
use syntax::types::{SimpleKind, Type};

use crate::infer::core::context::InferCtx;

impl InferCtx<'_> {
    pub(crate) fn check_float_literal_overflow(
        &mut self,
        value: f64,
        target_ty: &Type,
        span: Span,
    ) {
        let Some(kind @ (SimpleKind::Float32 | SimpleKind::Complex64)) =
            self.store.underlying_simple_kind(target_ty)
        else {
            return;
        };
        let Some(value) = Value::from_f64(value) else {
            return;
        };
        if evaluation::represent(value, SimpleKind::Float32, span).is_err() {
            self.sink
                .push(infer::float_literal_overflow(kind.leaf_name(), span));
        }
    }

    pub(crate) fn check_pattern_literal_overflow(
        &mut self,
        literal: &Literal,
        ty: &Type,
        span: Span,
    ) {
        if matches!(literal, Literal::Integer { text: Some(text), .. } if text.starts_with('-')) {
            return;
        }
        let Some(kind) = self.store.underlying_simple_kind(ty) else {
            return;
        };
        let Some(value) = value::literal_value(literal) else {
            return;
        };
        if !matches!(
            evaluation::represent(value, kind, span),
            Err(ConstantError::Overflow { .. })
        ) {
            return;
        }
        let diagnostic = match kind.integer_range() {
            Some((min, max)) => infer::integer_literal_overflow(kind.sized_name(), min, max, span),
            None => infer::float_literal_overflow(kind.leaf_name(), span),
        };

        self.sink.push(diagnostic);
    }

    pub(crate) fn check_negative_literal_overflow(
        &mut self,
        expression: &Expression,
        target_ty: &Type,
        span: Span,
    ) {
        let Some(value) = expression.as_integer() else {
            return;
        };

        self.check_negative_magnitude_overflow(value, target_ty, span);
    }

    pub(crate) fn check_negative_magnitude_overflow(
        &mut self,
        magnitude: u64,
        target_ty: &Type,
        span: Span,
    ) {
        let Some(kind) = self.store.underlying_simple_kind(target_ty) else {
            return;
        };

        if kind.is_unsigned() {
            if magnitude != 0 {
                let type_name = target_ty
                    .display_name()
                    .map_or_else(|| kind.leaf_name().to_string(), |name| name.to_string());
                self.sink
                    .push(infer::cannot_negate_unsigned(&type_name, span));
            }
            return;
        }

        let Some((min, max)) = kind.integer_range() else {
            return;
        };
        let value = Value::from_i128(-i128::from(magnitude));
        if evaluation::represent(value, kind, span).is_err() {
            self.sink.push(infer::integer_literal_overflow(
                kind.sized_name(),
                min,
                max,
                span,
            ));
        }
    }
}
