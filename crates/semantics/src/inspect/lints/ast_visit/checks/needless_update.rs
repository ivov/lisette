use rustc_hash::FxHashSet;
use syntax::ast::{Expression, Span, StructSpread};
use syntax::program::is_go_import;
use syntax::types::Type;

use super::helpers::{cannot_panic_or_mutate, is_side_effect_free, struct_field_names};
use crate::inspect::lints::span_edit::list_item_deletion;
use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use crate::types::relate::identical;
use diagnostics::{Edit, Fix};

pub(crate) fn check_needless_update(expression: &Expression, state: &FileVisitState) {
    let Expression::StructCall {
        name,
        field_assignments,
        spread,
        ty,
        ..
    } = expression
    else {
        return;
    };

    let StructSpread::From(base) = spread else {
        return;
    };
    if !is_side_effect_free(base) || !cannot_panic_or_mutate(base, state.store) {
        return;
    }
    if is_go_imported(ty) {
        return;
    }
    if !same_nominal_type(&base.get_type(), ty, state.store) {
        return;
    }

    let Some(fields) = struct_field_names(state.store, ty, name) else {
        return;
    };
    let assigned: FxHashSet<&str> = field_assignments.iter().map(|f| f.name.as_str()).collect();
    if !fields.iter().all(|f| assigned.contains(f.as_str())) {
        return;
    }

    let base_span = base.get_span();
    let span = spread_span(state.source(), base_span);
    let base_text = state
        .source()
        .get(base_span.byte_offset as usize..base_span.end() as usize)
        .unwrap_or("");
    let deletion = list_item_deletion(state.source(), span);
    state.sink.push(
        diagnostics::lint::needless_update(&span, base_text).with_fix(Fix::new(
            "Remove the redundant `..` update",
            Edit::deletion(deletion),
        )),
    );
}

fn is_go_imported(ty: &Type) -> bool {
    matches!(ty.strip_refs(), Type::Nominal { id, .. } if is_go_import(&id))
}

fn same_nominal_type(left: &Type, right: &Type, store: &Store) -> bool {
    let left = left.strip_refs();
    matches!(left, Type::Nominal { .. }) && identical(store, &left, &right.strip_refs())
}

fn spread_span(source: &str, base_span: Span) -> Span {
    let start = source
        .get(..base_span.byte_offset as usize)
        .and_then(|prefix| prefix.rfind(".."))
        .map(|pos| pos as u32)
        .unwrap_or(base_span.byte_offset);
    Span::new(base_span.file_id, start, base_span.end() - start)
}
