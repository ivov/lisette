use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression, Span};

use super::helpers::{expression_text, replacement_drops_comment};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::If {
        condition,
        consequence,
        alternative,
        span,
        ..
    } = expression
    else {
        return;
    };

    if alternative.is_some() {
        return;
    }

    let Expression::Block { items, .. } = consequence.as_ref() else {
        return;
    };
    let [
        Expression::If {
            condition: inner_condition,
            consequence: inner_consequence,
            alternative: inner_alternative,
            span: inner_span,
            ..
        },
    ] = items.as_slice()
    else {
        return;
    };
    if inner_alternative.is_some() {
        return;
    }

    if !state.store.unaliased(&condition.get_type()).is_boolean()
        || !state
            .store
            .unaliased(&inner_condition.get_type())
            .is_boolean()
    {
        return;
    }

    let inner_if_keyword_span = Span::new(inner_span.file_id, inner_span.byte_offset, 2);
    let mut diagnostic = diagnostics::lint::collapsible_if(&inner_if_keyword_span);
    if let (Some(outer), Some(inner), Some(body)) = (
        as_and_operand(state.source(), condition),
        as_and_operand(state.source(), inner_condition),
        expression_text(state.source(), inner_consequence),
    ) {
        let replacement = format!("if {outer} && {inner} {body}");
        if !replacement_drops_comment(state.source(), *span, &replacement) {
            diagnostic = diagnostic.with_fix(Fix::new(
                format!("Collapse into `if {outer} && {inner}`"),
                Edit::replacement(*span, replacement),
            ));
        }
    }
    state.sink.push(diagnostic);
}

fn as_and_operand(source: &str, condition: &Expression) -> Option<String> {
    let inner = condition.unwrap_parens();
    let text = expression_text(source, inner)?;
    let needs_parens = binds_looser_than_and(inner);
    Some(if needs_parens {
        format!("({text})")
    } else {
        text.to_string()
    })
}

fn binds_looser_than_and(expression: &Expression) -> bool {
    match expression {
        Expression::Binary {
            operator: BinaryOperator::Or,
            ..
        } => true,
        Expression::Call {
            expression: callee,
            args,
            ..
        } => args
            .iter()
            .any(|arg| arg.get_span().byte_offset < callee.get_span().byte_offset),
        _ => false,
    }
}
