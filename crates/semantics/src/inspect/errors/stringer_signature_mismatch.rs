use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use diagnostics::LocalSink;
use syntax::ast::Expression;
use syntax::types::{SimpleKind, Type};

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::ImplBlock { methods, .. } = expression {
        for method in methods {
            check_method(method, state.store, state.sink);
        }
    }
}

fn check_method(method: &Expression, store: &Store, sink: &LocalSink) {
    let Expression::Function {
        name,
        name_span,
        params,
        return_type,
        ..
    } = method
    else {
        return;
    };

    if !is_reserved_stringer_name(name) {
        return;
    }

    let returns_string = matches!(
        store.unaliased(return_type).into_type(),
        Type::Simple(SimpleKind::String)
    );
    if params.len() == 1 && returns_string {
        return;
    }

    sink.push(diagnostics::infer::stringer_signature_mismatch(
        name, *name_span,
    ));
}

fn is_reserved_stringer_name(name: &str) -> bool {
    matches!(name, "string" | "String" | "goString" | "GoString")
}
