use super::helpers::{
    binding_identifier, is_bare_identifier, mentions_identifier, method_call,
    replacement_drops_comment,
};
use crate::inspect::walk::FileVisitState;
use crate::model::facts::Selections;
use crate::model::store::Store;
use crate::types::relate::identical;
use diagnostics::Fix;
use syntax::ast::{BindingId, Expression, Literal, Pattern, Span};
use syntax::program::{CallOperation, NativeTypeKind};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let (Expression::Block { items, .. }
    | Expression::TryBlock { items, .. }
    | Expression::RecoverBlock { items, .. }) = expression
    else {
        return;
    };
    if !items
        .iter()
        .any(|item| matches!(item, Expression::For { .. }))
    {
        return;
    }

    for (index, item) in items.iter().enumerate() {
        let Some(accumulator) =
            fresh_slice_declaration(item, state.store, state.facts.selections())
        else {
            continue;
        };
        for later in &items[index + 1..] {
            if let Some((span, iterable)) =
                extending_loop(later, &accumulator, state.store, state.facts.selections())
            {
                report_manual_extend(span, accumulator.name, iterable, state);
                break;
            }
            if mentions_identifier(later, accumulator.name) {
                break;
            }
        }
    }
}

struct Accumulator<'a> {
    id: BindingId,
    name: &'a str,
}

fn fresh_slice_declaration<'a>(
    item: &'a Expression,
    store: &Store,
    selections: &Selections,
) -> Option<Accumulator<'a>> {
    let Expression::Let { binding, value, .. } = item else {
        return None;
    };
    if !binding.is_mutable() {
        return None;
    }
    let Pattern::Identifier {
        identifier,
        binding: Some(id),
        ..
    } = &binding.pattern
    else {
        return None;
    };
    let is_fresh = match value.unwrap_parens() {
        Expression::Literal {
            literal: Literal::Slice(_),
            ty,
            ..
        } => store.unaliased(ty).is_slice(),
        call @ Expression::Call {
            expression: callee,
            args,
            ..
        } => {
            matches!(
                selections.call_operation(call),
                Some(CallOperation::NativeConstructor {
                    kind: NativeTypeKind::Slice,
                    ..
                })
            ) && args.is_empty()
                && is_bare_identifier(callee, "Slice.new")
        }
        _ => false,
    };

    if !is_fresh {
        return None;
    }
    Some(Accumulator {
        id: *id,
        name: identifier.as_str(),
    })
}

fn extending_loop<'a>(
    item: &'a Expression,
    accumulator: &Accumulator,
    store: &Store,
    selections: &Selections,
) -> Option<(Span, &'a str)> {
    let Expression::For {
        binding,
        iterable,
        body,
        span,
        ..
    } = item
    else {
        return None;
    };

    let iterable = binding_identifier(iterable)?;
    if iterable.id == accumulator.id
        || !store.unaliased(iterable.ty).is_slice()
        || iterable.ty.contains_error()
    {
        return None;
    }

    let Expression::Block { items, .. } = body.as_ref() else {
        return None;
    };
    let [
        Expression::Assignment {
            target,
            value,
            compound_operator: None,
            ..
        },
    ] = items.as_slice()
    else {
        return None;
    };
    if target.binding_id() != Some(accumulator.id) {
        return None;
    }

    let value = value.unwrap_parens();
    let Expression::Call {
        expression: callee,
        spread: None,
        ..
    } = value
    else {
        return None;
    };
    if !matches!(callee.unwrap_parens(), Expression::DotAccess { .. })
        || !matches!(
            selections.call_operation(value),
            Some(CallOperation::Native {
                kind: NativeTypeKind::Slice,
                ..
            })
        )
    {
        return None;
    }
    let Some((receiver, [element], _)) = method_call(value, "append") else {
        return None;
    };
    let receiver = binding_identifier(receiver)?;
    if receiver.id != accumulator.id {
        return None;
    }

    let Pattern::Identifier {
        binding: Some(element_id),
        ..
    } = &binding.pattern
    else {
        return None;
    };
    if element.binding_id() != Some(*element_id) {
        return None;
    }

    if !identical(store, &receiver.ty.demoted(), &iterable.ty.demoted()) {
        return None;
    }

    Some((*span, iterable.name))
}

fn report_manual_extend(
    span: Span,
    accumulator_name: &str,
    iterable_name: &str,
    state: &FileVisitState,
) {
    let replacement = format!("{accumulator_name} = {accumulator_name}.append({iterable_name}...)");
    let mut diagnostic = diagnostics::lint::manual_extend(&span, &replacement);
    if !replacement_drops_comment(state.source(), span, &replacement) {
        diagnostic = diagnostic.with_fix(Fix::replace_with(span, replacement));
    }
    state.sink.push(diagnostic);
}
