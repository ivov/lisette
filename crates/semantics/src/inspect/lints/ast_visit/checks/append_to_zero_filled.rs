use super::helpers::is_zero_literal;
use crate::inspect::walk::FileVisitState;
use crate::model::facts::Selections;
use diagnostics::lint;
use syntax::ast::{BindingId, Expression, IdentifierResolution, Literal, Pattern, Span};
use syntax::program::CallOperation;
use syntax::resolution::NativeTypeKind;
use syntax::resolution::resolved_type_member;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let selections = state.facts.selections();
    if let Some(receiver) = growing_append_receiver(expression, selections)
        && let Some(make) = zero_filled_make_call(receiver, selections)
    {
        state.sink.push(lint::append_to_zero_filled(
            &make.span,
            &expression.get_span(),
            make.length,
            &make.element_type_name,
        ));
    }

    let Expression::Block { items, .. } = expression else {
        return;
    };
    for (index, item) in items.iter().enumerate() {
        let Some((binding_id, make)) = zero_filled_make_binding(item, state) else {
            continue;
        };
        if let Some(FirstUse::AppendReceiver(append_span)) = items[index + 1..]
            .iter()
            .find_map(|later| first_use(later, binding_id, state.facts.selections()))
        {
            state.sink.push(lint::append_to_zero_filled(
                &make.span,
                &append_span,
                make.length,
                &make.element_type_name,
            ));
        }
    }
}

struct MakeCall {
    span: Span,
    length: Option<u64>,
    element_type_name: String,
}

fn zero_filled_make_call(expression: &Expression, selections: &Selections) -> Option<MakeCall> {
    let Expression::Call {
        expression: callee,
        args,
        span,
        ty,
        ..
    } = expression
    else {
        return None;
    };
    if !matches!(
        selections.call_operation(expression),
        Some(CallOperation::NativeConstructor {
            kind: NativeTypeKind::Slice,
            ..
        })
    ) {
        return None;
    }
    let length_arg = args.first()?;
    if is_zero_literal(length_arg) {
        return None;
    }
    if resolved_type_member(callee).as_deref() != Some("prelude.Slice.make") {
        return None;
    }
    let length = match length_arg {
        Expression::Literal {
            literal: Literal::Integer { value, .. },
            ..
        } if *value > 0 => Some(*value),
        _ => None,
    };

    let element_type_name = ty
        .get_type_params()
        .and_then(|params| params.first())
        .map(|element| element.to_string())
        .unwrap_or_else(|| "T".to_string());
    Some(MakeCall {
        span: *span,
        length,
        element_type_name,
    })
}

fn zero_filled_make_binding(
    item: &Expression,
    state: &FileVisitState,
) -> Option<(BindingId, MakeCall)> {
    let Expression::Let { binding, value, .. } = item else {
        return None;
    };
    let Pattern::Identifier {
        identifier, span, ..
    } = &binding.pattern
    else {
        return None;
    };
    let make = zero_filled_make_call(value, state.facts.selections())?;
    let (id, _) = state
        .facts
        .bindings()
        .iter()
        .find(|(_, fact)| fact.span == *span && fact.name == identifier.as_str())?;
    Some((*id, make))
}

enum FirstUse {
    AppendReceiver(Span),
    Other,
}

fn first_use(
    expression: &Expression,
    binding_id: BindingId,
    selections: &Selections,
) -> Option<FirstUse> {
    if let Expression::Assignment { target, value, .. } = expression
        && refers_to_binding(target, binding_id)
    {
        return first_use(value, binding_id, selections).or(Some(FirstUse::Other));
    }
    if let Some(receiver) = growing_append_receiver(expression, selections)
        && refers_to_binding(receiver, binding_id)
    {
        return Some(FirstUse::AppendReceiver(expression.get_span()));
    }
    if refers_to_binding(expression, binding_id) {
        return Some(FirstUse::Other);
    }
    if let Some((unconditional, branches)) = unconditional_and_branches(expression) {
        for part in unconditional {
            if let Some(found) = first_use(part, binding_id, selections) {
                return Some(found);
            }
        }
        return first_use_across_branches(&branches, binding_id, selections);
    }
    for child in expression.children() {
        if let Some(found) = first_use(child, binding_id, selections) {
            return Some(found);
        }
    }
    None
}

fn unconditional_and_branches(
    expression: &Expression,
) -> Option<(Vec<&Expression>, Vec<&Expression>)> {
    match expression {
        Expression::If {
            condition,
            consequence,
            alternative,
            ..
        } => {
            let mut branches = vec![consequence.as_ref()];
            if let Some(alternative) = alternative {
                branches.push(alternative);
            }
            Some((vec![condition], branches))
        }
        Expression::IfLet {
            scrutinee,
            consequence,
            alternative,
            ..
        } => {
            let mut branches = vec![consequence.as_ref()];
            if let Some(alternative) = alternative.expression() {
                branches.push(alternative);
            }
            Some((vec![scrutinee.as_ref()], branches))
        }
        Expression::Match { subject, arms, .. } => Some((
            vec![subject.as_ref()],
            arms.iter().map(|arm| arm.expression.as_ref()).collect(),
        )),
        _ => None,
    }
}

fn first_use_across_branches(
    branches: &[&Expression],
    binding_id: BindingId,
    selections: &Selections,
) -> Option<FirstUse> {
    let mut append_span = None;
    for branch in branches {
        match first_use(branch, binding_id, selections) {
            Some(FirstUse::Other) => return Some(FirstUse::Other),
            Some(FirstUse::AppendReceiver(span)) => {
                append_span.get_or_insert(span);
            }
            None => {}
        }
    }
    append_span.map(FirstUse::AppendReceiver)
}

fn growing_append_receiver<'e>(
    expression: &'e Expression,
    selections: &Selections,
) -> Option<&'e Expression> {
    let Expression::Call {
        expression: callee,
        args,
        spread,
        ..
    } = expression
    else {
        return None;
    };
    if !matches!(
        selections.call_operation(expression),
        Some(CallOperation::Native {
            kind: NativeTypeKind::Slice,
            ..
        })
    ) {
        return None;
    }
    match callee.as_ref() {
        Expression::DotAccess {
            expression: receiver,
            member,
            resolution,
            ..
        } if !resolution.is_type_member() => (member == "append"
            && (!args.is_empty() || spread.is_some()))
        .then(|| receiver.as_ref()),
        _ => {
            if resolved_type_member(callee).as_deref() != Some("prelude.Slice.append") {
                return None;
            }
            (args.len() > 1 || spread.is_some())
                .then(|| args.first())
                .flatten()
        }
    }
}

fn refers_to_binding(expression: &Expression, binding_id: BindingId) -> bool {
    matches!(
        expression,
        Expression::Identifier {
            resolution: IdentifierResolution::Binding(id),
            ..
        } if *id == binding_id
    )
}
