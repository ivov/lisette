use crate::infer::core::context::InferCtx;
use crate::infer::expressions::operators::literals::{is_float_literal, shifts_integer_literal};
use crate::infer::expressions::operators::numeric::{
    is_integer_adaptation_target, is_integer_type,
};
use crate::task::EnvResolve;
use syntax::ast::{Annotation, Expression, Span};
use syntax::program::ValueUseKey;
use syntax::types::Type;

fn is_cast_expression(expression: &Expression) -> bool {
    match expression {
        Expression::Cast { .. } => true,
        Expression::Paren { expression, .. } => is_cast_expression(expression),
        _ => false,
    }
}

impl InferCtx<'_> {
    pub(crate) fn infer_cast(
        &mut self,
        expression: Box<Expression>,
        target_type: Annotation,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;
        let target_ty = self.declarer().convert_to_type(store, &target_type, &span);

        let shift_takes_target = shifts_integer_literal(&expression)
            && is_integer_adaptation_target(&target_ty.resolve_in(&self.env), self.store);
        let source_ty_var = if shift_takes_target {
            target_ty.clone()
        } else {
            self.new_type_var()
        };
        let new_expression =
            self.with_value_context(|s| s.infer_expression(*expression, &source_ty_var));
        let source_ty = source_ty_var.resolve_in(&self.env);

        if is_cast_expression(&new_expression) {
            self.sink.push(diagnostics::infer::chained_cast(span));
        }

        if !shift_takes_target && !self.check_redundant_cast(&source_ty, &target_ty, span) {
            self.check_redundant_literal_cast(&new_expression, &target_ty, expected_ty, span);
        }

        let id = self.fresh_expression_id();
        let ((), witnesses) =
            self.selecting_witnesses(|this| this.check_valid_cast(&source_ty, &target_ty, span));
        self.record_value_use_with_source(
            ValueUseKey::cast_operand(id),
            source_ty.clone(),
            target_ty.clone(),
            witnesses,
            span,
        );

        if is_integer_type(&target_ty, &self.env, self.store) && is_float_literal(&new_expression) {
            self.sink
                .push(diagnostics::infer::float_literal_int_cast(span));
        }

        let result_ty = if let Some(reported) = source_ty
            .reported_error()
            .or_else(|| target_ty.reported_error())
        {
            Type::Error(reported)
        } else {
            target_ty.clone()
        };

        self.unify(expected_ty, &result_ty, &span);

        Expression::Cast {
            id,
            expression: new_expression.into(),
            target_type,
            ty: result_ty,
            span,
        }
    }
}
