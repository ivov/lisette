use ecow::EcoString;
use rustc_hash::FxHashSet;
use std::slice;
use syntax::ast::{
    BinaryOperator, Binding, BindingId, Expression, FormatStringPart, IdentifierResolution,
    Literal, MatchArm, Pattern, Span, UnaryOperator,
};
use syntax::program::{DefinitionBody, is_go_import};
use syntax::types::{SimpleKind, Type, unqualified_name};

use crate::inspect::lints::span_edit::span_text;
use crate::inspect::walk::walk_ast;
use crate::model::store::Store;

pub(super) use crate::inspect::comparison::{
    negated_comparison, signed_integer_literal, swap_comparison_sides,
};
pub(super) use crate::inspect::equivalence::{expressions_equivalent, is_repeatable};

pub(super) fn first_param_is_self(params: &[Binding]) -> bool {
    params.first().is_some_and(|param| {
        matches!(&param.pattern, Pattern::Identifier { identifier, .. } if identifier == "self")
    })
}

pub(super) fn struct_field_names(
    store: &Store,
    ty: &Type,
    variant_name: &str,
) -> Option<FxHashSet<EcoString>> {
    let Type::Nominal { id, .. } = ty.strip_refs() else {
        return None;
    };
    let definition = store.get_definition(id.as_str())?;
    match &definition.body {
        DefinitionBody::Struct { fields, .. } => {
            Some(fields.iter().map(|f| f.name.clone()).collect())
        }
        DefinitionBody::Enum { variants, .. } => {
            let variant = variants.by_name(unqualified_name(variant_name))?;
            Some(variant.fields.iter().map(|f| f.name.clone()).collect())
        }
        _ => None,
    }
}

pub(super) fn is_float_operand(store: &Store, expression: &Expression) -> bool {
    let unaliased = store.unaliased(&expression.get_type()).into_type();
    store
        .underlying_simple_kind(&unaliased)
        .is_some_and(SimpleKind::is_float)
}

pub(super) fn is_zero_literal(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Literal {
            literal: Literal::Integer { value: 0, .. },
            ..
        }
    )
}

pub(super) fn is_one_literal(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Literal {
            literal: Literal::Integer { value: 1, .. },
            ..
        }
    )
}

pub(super) fn bool_literal(expression: &Expression) -> Option<bool> {
    if let Expression::Literal {
        literal: Literal::Boolean(b),
        ..
    } = expression
    {
        Some(*b)
    } else {
        None
    }
}

pub(super) fn is_empty_block(expression: &Expression) -> bool {
    matches!(expression, Expression::Block { items, .. } if items.is_empty())
}

pub(super) fn is_eager_safe(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Identifier { .. } => true,
        Expression::Literal { literal, .. } => literal_is_eager_safe(literal),
        Expression::DotAccess {
            expression: inner, ..
        } => is_eager_safe(inner),
        _ => false,
    }
}

pub(super) fn is_eager_safe_mapper(expression: &Expression) -> bool {
    matches!(expression.unwrap_parens(), Expression::Lambda { .. }) || is_eager_safe(expression)
}

fn is_eager_safe_without_allocation(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Identifier { .. } => true,
        Expression::Literal { literal, .. } => {
            !matches!(literal, Literal::Slice(_)) && literal_is_eager_safe(literal)
        }
        Expression::DotAccess {
            expression: inner, ..
        } => is_eager_safe_without_allocation(inner),
        _ => false,
    }
}

pub(super) fn parameter_free_closure_body(argument: &Expression) -> Option<&Expression> {
    let Expression::Lambda { params, body, .. } = argument.unwrap_parens() else {
        return None;
    };
    let body = unwrap_block(body);
    if !is_eager_safe_without_allocation(body) {
        return None;
    }
    for param in params {
        match &param.pattern {
            Pattern::WildCard { .. } => {}
            Pattern::Identifier { identifier, .. } => {
                if mentions_identifier(body, identifier.as_str()) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(body)
}

fn literal_is_eager_safe(literal: &Literal) -> bool {
    match literal {
        Literal::Slice(elements) => elements.iter().all(is_eager_safe),
        Literal::FormatString(parts) => parts
            .iter()
            .all(|part| matches!(part, FormatStringPart::Text(_))),
        _ => true,
    }
}

pub(super) fn cannot_panic_or_mutate(expression: &Expression, store: &Store) -> bool {
    match expression.unwrap_parens() {
        Expression::Identifier { .. } => true,
        Expression::Literal { literal, .. } => literal_cannot_panic_or_mutate(literal, store),
        Expression::Unary {
            operator: UnaryOperator::Deref,
            ..
        } => false,
        Expression::Unary {
            expression: inner, ..
        } => cannot_panic_or_mutate(inner, store),
        Expression::Binary {
            operator,
            left,
            right,
            ..
        } => {
            binary_operator_cannot_panic(*operator, left, right, store)
                && cannot_panic_or_mutate(left, store)
                && cannot_panic_or_mutate(right, store)
        }
        Expression::DotAccess {
            expression: inner, ..
        } => !store.is_nilable_go_type(&inner.get_type()) && cannot_panic_or_mutate(inner, store),
        Expression::Block { items, .. } => {
            matches!(items.as_slice(), [single] if cannot_panic_or_mutate(single, store))
        }
        _ => false,
    }
}

fn binary_operator_cannot_panic(
    operator: BinaryOperator,
    left: &Expression,
    right: &Expression,
    store: &Store,
) -> bool {
    match operator {
        BinaryOperator::Division
        | BinaryOperator::Remainder
        | BinaryOperator::ShiftLeft
        | BinaryOperator::ShiftRight => false,
        BinaryOperator::Equal | BinaryOperator::NotEqual => {
            store.underlying_simple_kind(&left.get_type()).is_some()
                && store.underlying_simple_kind(&right.get_type()).is_some()
        }
        _ => true,
    }
}

fn literal_cannot_panic_or_mutate(literal: &Literal, store: &Store) -> bool {
    match literal {
        Literal::Slice(elements) => elements.iter().all(|e| cannot_panic_or_mutate(e, store)),
        Literal::FormatString(parts) => parts
            .iter()
            .all(|part| matches!(part, FormatStringPart::Text(_))),
        _ => true,
    }
}

pub(super) fn expression_text<'a>(source: &'a str, expression: &Expression) -> Option<&'a str> {
    span_text(source, expression.get_span())
}

pub(super) fn replacement_drops_comment(source: &str, span: Span, replacement: &str) -> bool {
    let Some(original) = span_text(source, span) else {
        return false;
    };
    original.matches("//").count() > replacement.matches("//").count()
}

pub(super) fn is_postfix_tight(expression: &Expression) -> bool {
    match expression {
        Expression::Identifier { .. }
        | Expression::Literal { .. }
        | Expression::DotAccess { .. }
        | Expression::IndexedAccess { .. }
        | Expression::Paren { .. }
        | Expression::Propagate { .. } => true,
        Expression::Call { .. } => !expression.is_piped_call(),
        _ => false,
    }
}

pub(super) fn lambda_is_annotated(expression: &Expression) -> bool {
    matches!(
        expression.unwrap_parens(),
        Expression::Lambda { params, return_annotation, .. }
            if !return_annotation.is_unknown()
                || params.iter().any(|param| param.annotation.is_some())
    )
}

pub(super) fn as_tight_operand(text: &str, expression: &Expression) -> String {
    if is_postfix_tight(expression) {
        text.to_string()
    } else {
        format!("({text})")
    }
}

pub(super) fn reads_as_method_call(receiver: &Expression, args: &[Expression]) -> bool {
    let receiver_end = receiver.get_span().end();
    args.iter()
        .all(|arg| arg.get_span().byte_offset >= receiver_end)
}

pub(super) fn enum_variant_binding<'a>(pattern: &'a Pattern, variant: &str) -> Option<&'a str> {
    let Pattern::EnumVariant {
        identifier,
        fields,
        rest,
        ..
    } = pattern
    else {
        return None;
    };
    if unqualified_name(identifier) != variant || *rest || fields.len() != 1 {
        return None;
    }
    let Pattern::Identifier {
        identifier: name, ..
    } = &fields[0]
    else {
        return None;
    };
    Some(name.as_str())
}

pub(super) fn wrapped_single_arg<'a>(
    expression: &'a Expression,
    variant: &str,
) -> Option<&'a Expression> {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    if args.len() != 1 {
        return None;
    }
    let Expression::Identifier { value, .. } = callee.unwrap_parens() else {
        return None;
    };
    if unqualified_name(value) != variant {
        return None;
    }
    Some(&args[0])
}

pub(super) fn is_bare_identifier(expression: &Expression, name: &str) -> bool {
    matches!(expression.unwrap_parens(), Expression::Identifier { value, .. }
        if value.as_str() == name)
}

pub(super) fn method_call<'a>(
    expression: &'a Expression,
    name: &str,
) -> Option<(&'a Expression, &'a [Expression], &'a Span)> {
    let Expression::Call {
        expression: callee,
        args,
        span,
        ..
    } = expression
    else {
        return None;
    };
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return None;
    };
    (member.as_str() == name).then_some((receiver.as_ref(), args.as_slice(), span))
}

pub(super) fn time_now_namespace(expression: &Expression) -> Option<&Expression> {
    let (namespace, args, _) = method_call(expression.unwrap_parens(), "Now")?;
    (args.is_empty() && namespace.get_type().as_import_namespace() == Some("go:time"))
        .then_some(namespace)
}

pub(super) fn unary_lambda(expression: &Expression) -> Option<(&str, &Expression)> {
    let Expression::Lambda { params, body, .. } = expression.unwrap_parens() else {
        return None;
    };
    let [param] = params.as_slice() else {
        return None;
    };
    let Pattern::Identifier { identifier, .. } = &param.pattern else {
        return None;
    };
    Some((identifier.as_str(), unwrap_block(body)))
}

pub(super) fn unwrap_block(expression: &Expression) -> &Expression {
    match expression.unwrap_parens() {
        Expression::Block { items, .. } if items.len() == 1 => unwrap_block(&items[0]),
        other => other,
    }
}

pub(super) fn is_identity_lambda(expression: &Expression) -> bool {
    unary_lambda(expression).is_some_and(|(param, body)| is_bare_identifier(body, param))
}

pub(super) fn wraps_binding(body: &Expression, variant: &str, binding: &str) -> bool {
    wrapped_single_arg(body, variant).is_some_and(|arg| is_bare_identifier(arg, binding))
}

pub(super) fn is_none_pattern(pattern: &Pattern) -> bool {
    matches!(pattern, Pattern::EnumVariant { identifier, fields, rest, .. }
        if unqualified_name(identifier) == "None" && fields.is_empty() && !*rest)
}

pub(super) fn two_arm_match(
    expression: &Expression,
) -> Option<(&Expression, &MatchArm, &MatchArm, &Span)> {
    let Expression::Match {
        subject,
        arms,
        span,
        ..
    } = expression
    else {
        return None;
    };
    let [first, second] = arms.as_slice() else {
        return None;
    };
    Some((subject, first, second, span))
}

pub(super) fn unguarded_two_arm_match(
    expression: &Expression,
) -> Option<(&Expression, &MatchArm, &MatchArm, &Span)> {
    two_arm_match(expression)
        .filter(|(_, first, second, _)| !first.has_guard() && !second.has_guard())
}

pub(super) fn success_and_failure_variants(
    store: &Store,
    ty: &Type,
) -> Option<(&'static str, &'static str)> {
    let ty = store.unaliased(ty);
    if ty.is_option() {
        Some(("Some", "None"))
    } else if ty.is_result() {
        Some(("Ok", "Err"))
    } else {
        None
    }
}

pub(super) fn failure_default<'a>(
    arm: &'a MatchArm,
    failure_variant: &str,
) -> Option<&'a Expression> {
    let Pattern::EnumVariant {
        identifier, fields, ..
    } = &arm.pattern
    else {
        return None;
    };
    (!arm.has_guard()
        && unqualified_name(identifier) == failure_variant
        && fields
            .iter()
            .all(|field| matches!(field, Pattern::WildCard { .. })))
    .then(|| arm.expression.unwrap_parens())
}

pub(super) fn is_go_imported(ty: &Type) -> bool {
    matches!(ty.strip_refs(), Type::Nominal { id, .. } if is_go_import(&id))
}

pub(super) fn enum_has_multiple_variants(ty: &Type, store: &Store) -> bool {
    matches!(ty.strip_refs(), Type::Nominal { id, .. }
        if store.variants_of(id.as_str()).is_some_and(|variants| variants.len() >= 2))
}

pub(super) fn mentions_identifier(expression: &Expression, name: &str) -> bool {
    let mut found = false;
    walk_ast(
        slice::from_ref(expression),
        &mut |node, _| {
            if let Expression::Identifier { value, .. } = node {
                found |= value.as_str() == name;
            }
        },
        &mut |_, _| {},
    );
    found
}

pub(super) fn contains_jump_or_defer(body: &Expression) -> bool {
    let mut found = false;
    walk_ast(
        slice::from_ref(body),
        &mut |node, _| {
            found |= matches!(
                node,
                Expression::Return { .. }
                    | Expression::Propagate { .. }
                    | Expression::Break { .. }
                    | Expression::Continue { .. }
                    | Expression::Defer { .. }
            );
        },
        &mut |_, _| {},
    );
    found
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LoopJumps {
    Continue,
    ContinueOrBreak,
}

pub(super) fn reaches_loop_jump(expression: &Expression, jumps: LoopJumps) -> bool {
    match expression {
        Expression::Continue { .. } => true,
        Expression::Break { .. } if jumps == LoopJumps::ContinueOrBreak => true,
        Expression::For { iterable, .. } => reaches_loop_jump(iterable, jumps),
        Expression::While { condition, .. } => reaches_loop_jump(condition, jumps),
        Expression::WhileLet { scrutinee, .. } => reaches_loop_jump(scrutinee, jumps),
        Expression::Loop { .. }
        | Expression::Function { .. }
        | Expression::Lambda { .. }
        | Expression::Task { .. } => false,
        _ => expression
            .children()
            .into_iter()
            .any(|child| reaches_loop_jump(child, jumps)),
    }
}

pub(super) fn is_catch_all(pattern: &Pattern) -> bool {
    matches!(
        pattern,
        Pattern::WildCard { .. } | Pattern::Identifier { .. }
    )
}

pub(super) struct BindingIdentifier<'a> {
    pub(super) id: BindingId,
    pub(super) name: &'a str,
    pub(super) ty: &'a Type,
}

pub(super) fn binding_identifier(expression: &Expression) -> Option<BindingIdentifier<'_>> {
    let Expression::Identifier {
        value,
        resolution: IdentifierResolution::Binding(id),
        ty,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    Some(BindingIdentifier {
        id: *id,
        name: value.as_str(),
        ty,
    })
}
