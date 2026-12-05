use crate::inspect::walk::FileVisitState;
use diagnostics::LocalSink;
use syntax::ast::Expression;
use syntax::types::{SimpleKind, TypeKind};

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::ImplBlock { methods, .. } = expression {
        for method in methods {
            check_method(method, state.sink);
        }
    }
}

fn check_method(method: &Expression, sink: &LocalSink) {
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
        return_type.clone().into_kind(),
        TypeKind::Simple(SimpleKind::String)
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
