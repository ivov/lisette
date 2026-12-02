use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{BinaryOperator, Expression, Literal, MatchArm, Pattern, Span};

use syntax::ast::{collect_pattern_bindings, outermost_or_patterns};

use super::helpers::{expression_text, is_float_operand, mentions_identifier};

pub(crate) fn check_redundant_guards(expression: &Expression, state: &FileVisitState) {
    let Expression::Match { arms, .. } = expression else {
        return;
    };

    for arm in arms {
        check_arm(arm, state);
    }
}

fn check_arm(arm: &MatchArm, state: &FileVisitState) {
    let Some(guard) = &arm.guard else {
        return;
    };
    if !outermost_or_patterns(&arm.pattern).is_empty() {
        return;
    }
    let Expression::Binary {
        operator: BinaryOperator::Equal,
        left,
        right,
        span,
        ..
    } = guard.unwrap_parens()
    else {
        return;
    };

    if state.facts.rejected_binary_spans().contains(span) {
        return;
    }

    let (binding_expression, binding, literal) =
        match (identifier_name(left), is_foldable_literal(right)) {
            (Some(name), true) => (left, name, right),
            _ => match (identifier_name(right), is_foldable_literal(left)) {
                (Some(name), true) => (right, name, left),
                _ => return,
            },
        };

    if is_float_operand(state.store, binding_expression) {
        return;
    }

    let bindings = collect_pattern_bindings(&arm.pattern);
    if bindings.iter().filter(|(name, _)| name == binding).count() != 1
        || !binds_as_identifier(&arm.pattern, binding)
    {
        return;
    }

    if mentions_identifier(&arm.expression, binding) {
        return;
    }

    let Some(literal_text) = expression_text(state.source(), literal) else {
        return;
    };

    let mut diagnostic = diagnostics::lint::redundant_guards(span, binding, literal_text);
    if let Some((_, binding_span)) = bindings.iter().find(|(name, _)| name == binding)
        && !is_bound_in_struct_pattern(&arm.pattern, binding)
    {
        let pattern_end = arm.pattern.get_span().end();
        let guard_end = guard.get_span().end();
        let guard_deletion = Span::new(span.file_id, pattern_end, guard_end - pattern_end);
        diagnostic = diagnostic.with_fix(Fix::multi(
            format!("Fold `{binding} == {literal_text}` into the pattern"),
            Edit::replacement(*binding_span, literal_text.to_string()),
            vec![Edit::deletion(guard_deletion)],
        ));
    }
    state.sink.push(diagnostic);
}

fn identifier_name(expression: &Expression) -> Option<&str> {
    match expression.unwrap_parens() {
        Expression::Identifier { value, .. } => Some(value.as_str()),
        _ => None,
    }
}

fn is_foldable_literal(expression: &Expression) -> bool {
    matches!(
        expression.unwrap_parens(),
        Expression::Literal {
            literal: Literal::Integer { .. } | Literal::String { .. },
            ..
        }
    )
}

fn is_bound_in_struct_pattern(pattern: &Pattern, name: &str) -> bool {
    match pattern {
        Pattern::Struct { fields, .. } => fields
            .iter()
            .any(|field| binds_as_identifier(&field.value, name)),
        Pattern::EnumVariant { fields, .. }
        | Pattern::Tuple {
            elements: fields, ..
        } => fields
            .iter()
            .any(|field| is_bound_in_struct_pattern(field, name)),
        Pattern::Slice { prefix, .. } => prefix.iter().any(|p| is_bound_in_struct_pattern(p, name)),
        Pattern::AsBinding { pattern, .. } => is_bound_in_struct_pattern(pattern, name),
        _ => false,
    }
}

fn binds_as_identifier(pattern: &Pattern, name: &str) -> bool {
    match pattern {
        Pattern::Identifier { identifier, .. } => identifier == name,
        Pattern::EnumVariant { fields, .. }
        | Pattern::Tuple {
            elements: fields, ..
        } => fields.iter().any(|field| binds_as_identifier(field, name)),
        Pattern::Struct { fields, .. } => fields
            .iter()
            .any(|field| binds_as_identifier(&field.value, name)),
        Pattern::Slice { prefix, .. } => prefix.iter().any(|p| binds_as_identifier(p, name)),
        Pattern::AsBinding { pattern, .. } => binds_as_identifier(pattern, name),
        _ => false,
    }
}
