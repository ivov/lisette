use std::ptr;

use diagnostics::LocalSink;
use syntax::ast::{Expression, Generic, Span};
use syntax::program::{GoTypeTerm, GoTypeTerms, resolved_callee, resolved_instantiation};
use syntax::types::{SimpleKind, SubstitutionMap, Type, unqualified_name};

use crate::model::store::Store;
use crate::types::relate::identical;

const ORDERED_KINDS: [SimpleKind; 14] = [
    SimpleKind::Int,
    SimpleKind::Int8,
    SimpleKind::Int16,
    SimpleKind::Int32,
    SimpleKind::Int64,
    SimpleKind::Uint,
    SimpleKind::Uint8,
    SimpleKind::Uint16,
    SimpleKind::Uint32,
    SimpleKind::Uint64,
    SimpleKind::Uintptr,
    SimpleKind::Float32,
    SimpleKind::Float64,
    SimpleKind::String,
];

pub(crate) fn run(items: &[Expression], store: &Store, sink: &LocalSink) {
    let mut enclosing_generics = Vec::new();
    for item in items {
        check_instantiations(item, &mut enclosing_generics, None, store, sink);
    }
}

fn check_instantiations<'a>(
    expression: &'a Expression,
    enclosing_generics: &mut Vec<&'a Generic>,
    call_span: Option<Span>,
    store: &Store,
    sink: &LocalSink,
) {
    let depth = enclosing_generics.len();
    match expression {
        Expression::Function { generics, .. } | Expression::ImplBlock { generics, .. } => {
            enclosing_generics.extend(generics);
        }
        Expression::Identifier { .. } | Expression::DotAccess { .. } => {
            if let Some(instantiation) =
                resolved_instantiation(expression).filter(|instantiation| !instantiation.is_empty())
                && let Some(name) = resolved_callee(expression)
            {
                let name = name.qualified_name();
                let reference = Some((name.as_str(), instantiation));
                check_reference(
                    expression,
                    reference,
                    enclosing_generics,
                    store,
                    sink,
                    call_span,
                );
            }
        }
        _ => {}
    }
    let callee = match expression {
        Expression::Call {
            expression: callee,
            span,
            ..
        } => Some((callee.as_ref(), *span)),
        _ => None,
    };

    expression.for_each_child(|child| {
        let call_span = callee
            .filter(|(callee, _)| ptr::eq(*callee, child))
            .map(|(_, span)| span);
        check_instantiations(child, enclosing_generics, call_span, store, sink);
    });
    enclosing_generics.truncate(depth);
}

fn check_reference(
    expression: &Expression,
    reference: Option<(&str, &SubstitutionMap)>,
    enclosing_generics: &[&Generic],
    store: &Store,
    sink: &LocalSink,
    call_span: Option<Span>,
) {
    let Some((name, instantiation)) = reference else {
        return;
    };
    let Some(definition) = store.get_definition(name) else {
        return;
    };
    let span = call_span.unwrap_or_else(|| expression.get_span());
    for constraint in definition.go_type_terms() {
        let Some(argument) = instantiation.get(&constraint.parameter) else {
            continue;
        };
        let callee_path = expression
            .as_dotted_path()
            .unwrap_or_else(|| unqualified_name(name).to_string());
        if call_span.is_none()
            && store
                .unaliased(argument)
                .into_type()
                .has_unbound_variables()
        {
            sink.push(diagnostics::infer::cannot_infer_bounded_function_reference(
                &callee_path,
                &constraint.parameter,
                &constraint.display_terms(),
                span,
            ));
            continue;
        }
        if satisfies(store, argument, constraint, enclosing_generics) {
            continue;
        }
        sink.push(diagnostics::infer::type_outside_constraint(
            &argument.without_permissions().to_string(),
            matches!(store.unaliased(argument).into_type(), Type::Parameter(_)),
            &constraint.parameter,
            &callee_path,
            &constraint.display_terms(),
            span,
        ));
    }
}

fn satisfies(
    store: &Store,
    argument: &Type,
    constraint: &GoTypeTerms,
    enclosing_generics: &[&Generic],
) -> bool {
    let argument = store.unaliased(argument).into_type();
    if argument.is_variable() || argument.contains_error() {
        return true;
    }
    let Type::Parameter(name) = &argument else {
        return constraint
            .terms
            .iter()
            .any(|term| includes(store, term, &argument));
    };

    let is_ordered = enclosing_generics
        .iter()
        .rev()
        .find(|generic| &generic.name == name)
        .and_then(|generic| generic.resolved_bounds())
        .is_some_and(|mut bounds| {
            bounds.any(|bound| {
                matches!(
                    bound.get_qualified_id(),
                    Some("go:cmp.Ordered" | "prelude.Ordered")
                )
            })
        });
    is_ordered
        && ORDERED_KINDS.iter().all(|kind| {
            constraint.terms.iter().any(|term| {
                term.tilde
                    && matches!(term.ty, Type::Simple(simple_kind) if go_kind(simple_kind) == *kind)
            })
        })
}

fn includes(store: &Store, term: &GoTypeTerm, argument: &Type) -> bool {
    let argument = if term.tilde {
        store.peel_underlying(argument)
    } else {
        argument.clone()
    };
    identical(store, &argument, &term.ty)
}

fn go_kind(kind: SimpleKind) -> SimpleKind {
    match kind {
        SimpleKind::Byte => SimpleKind::Uint8,
        SimpleKind::Rune => SimpleKind::Int32,
        other => other,
    }
}
