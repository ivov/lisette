use crate::inspect::walk::FileVisitState;
use crate::types::relate::identical;
use syntax::ast::{BindingId, Expression};

use super::helpers::binding_identifier;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let (Expression::Block { items, .. }
    | Expression::TryBlock { items, .. }
    | Expression::RecoverBlock { items, .. }) = expression
    else {
        return;
    };

    let mut index = 0;
    while index + 1 < items.len() {
        if check_swapped_pair(&items[index], &items[index + 1], state) {
            index += 2;
        } else {
            index += 1;
        }
    }
}

fn check_swapped_pair(first: &Expression, second: &Expression, state: &FileVisitState) -> bool {
    let Some((first_target, first_value)) = plain_assignment(first) else {
        return false;
    };
    let Some((second_target, second_value)) = plain_assignment(second) else {
        return false;
    };

    let (Some(first_to), Some(first_from)) = (
        binding_identifier(first_target),
        binding_identifier(first_value),
    ) else {
        return false;
    };

    let (Some(second_to), Some(second_from)) = (
        binding_identifier(second_target),
        binding_identifier(second_value),
    ) else {
        return false;
    };

    if first_to.id != second_from.id
        || first_from.id != second_to.id
        || first_to.id == first_from.id
    {
        return false;
    }

    if !is_mutable(first_to.id, state) || !is_mutable(first_from.id, state) {
        return false;
    }

    if !identical(state.store, first_to.ty, first_from.ty) {
        return false;
    }

    let span = first.get_span().merge(second.get_span());
    state.sink.push(diagnostics::lint::almost_swapped(
        &span,
        first_to.name,
        first_from.name,
    ));
    true
}

fn plain_assignment(item: &Expression) -> Option<(&Expression, &Expression)> {
    if let Expression::Assignment {
        target,
        value,
        compound_operator: None,
        ..
    } = item
    {
        Some((target.unwrap_parens(), value.unwrap_parens()))
    } else {
        None
    }
}

fn is_mutable(id: BindingId, state: &FileVisitState) -> bool {
    state
        .facts
        .bindings()
        .get(&id)
        .is_some_and(|binding| binding.kind.is_mutable())
}
