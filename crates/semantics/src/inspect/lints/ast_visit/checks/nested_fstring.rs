use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, FormatStringPart, Literal};

pub(crate) fn check_nested_fstring(expression: &Expression, state: &FileVisitState) {
    let Expression::Literal {
        literal: Literal::FormatString(parts),
        ..
    } = expression
    else {
        return;
    };

    if parts.len() < 2 {
        return;
    }

    for part in parts {
        let FormatStringPart::Expression(value) = part else {
            continue;
        };
        let Expression::Literal {
            literal: Literal::FormatString(inner_parts),
            span: inner_span,
            ..
        } = value.unwrap_parens()
        else {
            continue;
        };
        let has_interpolation = inner_parts
            .iter()
            .any(|part| matches!(part, FormatStringPart::Expression(_)));
        if !has_interpolation
            || state
                .facts
                .expression_only_fstrings()
                .iter()
                .any(|fact| fact.span == *inner_span)
        {
            continue;
        }
        state
            .sink
            .push(diagnostics::lint::nested_fstring(inner_span));
    }
}
