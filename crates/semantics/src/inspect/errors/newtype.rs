use diagnostics::LocalSink;
use diagnostics::infer;
use syntax::ast::{Expression, Span, UnaryOperator};
use syntax::resolution::DotAccessResolution;
use syntax::types::{TypeKind, unqualified_name};

use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let sink = state.sink;
    match expression {
        Expression::Assignment { target, span, .. } => {
            check_newtype_field_assignment(target, *span, state.store, sink);
        }
        Expression::Reference {
            expression, span, ..
        } if targets_newtype_field(expression) => {
            sink.push(infer::reference_through_newtype(*span));
        }
        _ => {}
    }
}

fn check_newtype_field_assignment(
    target: &Expression,
    span: Span,
    store: &Store,
    sink: &LocalSink,
) {
    match target {
        Expression::DotAccess {
            expression, member, ..
        } => {
            if member == "0"
                && let TypeKind::Nominal { id, .. } = expression.get_type().strip_refs().into_kind()
                && let Some(def) = store.get_definition(id.as_str())
                && def.named_type_field(&id).is_some()
            {
                let type_name = unqualified_name(&id);
                sink.push(infer::newtype_field_assignment(type_name, span));
                return;
            }
            check_newtype_field_assignment(expression, span, store, sink);
        }
        Expression::IndexedAccess { expression, .. } => {
            check_newtype_field_assignment(expression, span, store, sink);
        }
        Expression::Unary {
            operator: UnaryOperator::Deref,
            expression,
            ..
        } => {
            check_newtype_field_assignment(expression, span, store, sink);
        }
        _ => {}
    }
}

fn targets_newtype_field(expression: &Expression) -> bool {
    let mut current = expression;
    while let Expression::DotAccess {
        expression: inner,
        resolution,
        ..
    } = current
    {
        if matches!(
            resolution,
            DotAccessResolution::TupleStructField {
                is_newtype: true,
                ..
            }
        ) {
            return true;
        }
        current = inner;
    }
    false
}
