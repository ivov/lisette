use std::iter::successors;

use syntax::ast::{Expression, Pattern, Span};

use crate::protocol::position::offset_in_span;

pub(crate) fn find_expression_at(items: &[Expression], offset: u32) -> Option<&Expression> {
    expression_ancestors(items, offset).last()
}

pub(crate) fn expression_ancestors(
    items: &[Expression],
    offset: u32,
) -> impl Iterator<Item = &Expression> {
    let root = items
        .iter()
        .find(|item| offset_in_span(offset, &item.get_span()));
    successors(root, move |expression| {
        child_containing_offset(expression, offset)
    })
}

pub(crate) fn shorthand_field_at(items: &[Expression], span: Span) -> Option<&str> {
    expression_ancestors(items, span.byte_offset).find_map(|expression| match expression {
        Expression::StructCall {
            field_assignments, ..
        } => field_assignments
            .iter()
            .find(|field| field.name_span == span && field.value.get_span() == span)
            .map(|field| field.name.as_str()),
        _ => {
            let mut field = None;
            expression.introduced_patterns(|pattern, _| {
                field = field.or_else(|| pattern_shorthand_field_at(pattern, span));
            });
            field
        }
    })
}

fn pattern_shorthand_field_at(pattern: &Pattern, span: Span) -> Option<&str> {
    match pattern {
        Pattern::Struct { fields, .. } => fields.iter().find_map(|field| {
            if field.name_span == span && field.value.get_span() == span {
                Some(field.name.as_str())
            } else {
                pattern_shorthand_field_at(&field.value, span)
            }
        }),
        Pattern::Tuple { elements, .. }
        | Pattern::Or {
            patterns: elements, ..
        }
        | Pattern::EnumVariant {
            fields: elements, ..
        }
        | Pattern::Slice {
            prefix: elements, ..
        } => elements
            .iter()
            .find_map(|pattern| pattern_shorthand_field_at(pattern, span)),
        Pattern::AsBinding { pattern, .. } => pattern_shorthand_field_at(pattern, span),
        Pattern::Identifier { .. }
        | Pattern::Literal { .. }
        | Pattern::Unit { .. }
        | Pattern::WildCard { .. } => None,
    }
}

fn child_containing_offset(expression: &Expression, offset: u32) -> Option<&Expression> {
    expression
        .children()
        .into_iter()
        .find(|child| offset_in_span(offset, &child.get_span()))
}

pub(crate) fn find_enclosing_call(items: &[Expression], offset: u32) -> Option<&Expression> {
    items
        .iter()
        .find_map(|item| find_call_in_expression(item, offset))
}

fn find_call_in_expression(expression: &Expression, offset: u32) -> Option<&Expression> {
    if !offset_in_span(offset, &expression.get_span()) {
        return None;
    }

    let mut current = expression;
    let mut deepest_call = None;

    loop {
        if let Expression::Call { expression, .. } = current {
            let callee = expression.get_span();
            if offset >= callee.byte_offset + callee.byte_length {
                deepest_call = Some(current);
            }
        }

        match child_containing_offset(current, offset) {
            Some(child) => current = child,
            None => break,
        }
    }

    deepest_call
}
