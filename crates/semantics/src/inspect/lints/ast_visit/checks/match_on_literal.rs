use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, Literal};

pub(crate) fn check_match_on_literal(expression: &Expression, state: &FileVisitState) {
    let Expression::Match { subject, .. } = expression else {
        return;
    };

    let unwrapped = subject.unwrap_parens();

    if !unwrapped.is_all_literals() {
        return;
    }

    let span = match unwrapped {
        Expression::Literal {
            literal: Literal::Slice(_),
            span,
            ..
        } => Some(span),
        Expression::Tuple { span, .. } => Some(span),
        _ => None,
    };

    if let Some(span) = span {
        state.sink.push(diagnostics::lint::match_on_literal(span));
    }
}
