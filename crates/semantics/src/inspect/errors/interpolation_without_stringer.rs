use diagnostics::LocalSink;
use syntax::ast::{Expression, FormatStringPart, Literal};
use syntax::types::Type;

use crate::inspect::walk::walk_ast;
use crate::model::store::Store;

pub(crate) fn run(items: &[Expression], store: &Store, sink: &LocalSink) {
    walk_ast(
        items,
        &mut |expression, _| check_format_string(expression, store, sink),
        &mut |_, _| {},
    );
}

fn check_format_string(expression: &Expression, store: &Store, sink: &LocalSink) {
    if let Expression::Literal {
        literal: Literal::FormatString(parts),
        ..
    } = expression
    {
        for part in parts {
            if let FormatStringPart::Expression(interpolated) = part {
                check_interpolation(interpolated, store, sink);
            }
        }
    }
}

fn check_interpolation(interpolated: &Expression, store: &Store, sink: &LocalSink) {
    let ty = interpolated.get_type();
    if store.is_interpolatable(&ty) {
        return;
    }
    let unaliased = store.unaliased(&ty).into_type();
    let Type::Nominal { id, .. } = &unaliased else {
        return;
    };
    let Some(definition) = store.get_definition(id.as_str()) else {
        return;
    };
    sink.push(diagnostics::infer::interpolation_without_stringer(
        id.last_segment(),
        interpolated.get_span(),
        definition.is_pointer_backed_newtype(|id| store.get_definition(id)),
    ));
}
