use syntax::ast::Expression;
use syntax::types::Type;

#[derive(Clone, Copy)]
pub(crate) enum Position<'a> {
    Value(&'a Type),
    Statement,
}

impl<'a> Position<'a> {
    pub(crate) fn of(expected_ty: &'a Type) -> Self {
        if expected_ty.is_ignored() {
            Self::Statement
        } else {
            Self::Value(expected_ty)
        }
    }

    pub(crate) fn is_value(&self) -> bool {
        matches!(self, Self::Value(_))
    }
}

pub(crate) fn is_statement_only(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Let { .. }
            | Expression::Assignment { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. }
            | Expression::Assert { .. }
    )
}

pub(crate) fn discards_value(expression: &Expression) -> bool {
    is_statement_only(expression)
        || expression.is_control_flow()
        || matches!(expression, Expression::Block { .. })
}
