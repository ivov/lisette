use syntax::ast::{Expression, Span};
use syntax::program::prelude_constructor;

use crate::infer::core::context::InferCtx;

impl InferCtx<'_> {
    pub(crate) fn check_failure_propagation_in_subexpression(
        &mut self,
        inner: &Expression,
        span: Span,
    ) {
        if always_fails(inner) {
            self.sink
                .push(diagnostics::infer::failure_propagation_in_expression(span));
        }
    }
}

pub(crate) fn always_fails(expression: &Expression) -> bool {
    let constructor = match expression {
        Expression::Call { expression, .. } => expression.as_ref(),
        expression => expression,
    };
    matches!(
        prelude_constructor(constructor),
        Some(("prelude.Option", "None") | ("prelude.Result", "Err"))
    )
}
