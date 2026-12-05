use diagnostics::LocalSink;
use syntax::ast::{Expression, IdentifierResolution, Span};
use syntax::types::{TypeKind, unqualified_name};

use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Identifier {
            resolution:
                IdentifierResolution::Definition {
                    name: qualified, ..
                },
            value,
            span,
            ..
        } => {
            if let Some((enum_id, variant_name)) = qualified.rsplit_once('.') {
                check_struct_variant_as_value(
                    enum_id,
                    variant_name,
                    value,
                    *span,
                    state.store,
                    state.sink,
                );
            }
        }
        Expression::DotAccess {
            expression: base,
            member,
            span,
            ..
        } => {
            if let TypeKind::Nominal { id, .. } = base.get_type().strip_refs().into_kind() {
                let display_name = format!("{}.{}", unqualified_name(&id), member);
                check_struct_variant_as_value(
                    &id,
                    member,
                    &display_name,
                    *span,
                    state.store,
                    state.sink,
                );
            }
        }
        _ => {}
    }
}

fn check_struct_variant_as_value(
    enum_id: &str,
    variant_name: &str,
    display_name: &str,
    span: Span,
    store: &Store,
    sink: &LocalSink,
) {
    let Some(variant) = store.variant_of(enum_id, variant_name) else {
        return;
    };
    if !variant.fields.is_struct() {
        return;
    }
    sink.push(diagnostics::infer::enum_variant_constructor_value(
        display_name,
        span,
    ));
}
