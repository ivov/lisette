use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use crate::types::relate::identical;
use diagnostics::LocalSink;
use syntax::ast::{Expression, Pattern};
use syntax::types::Type;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::ImplBlock {
        ty: impl_ty,
        methods,
        ..
    } = expression
    {
        for method in methods {
            check_method_receiver(method, impl_ty, state.store, state.sink);
        }
    }
}

fn check_method_receiver(method: &Expression, impl_ty: &Type, store: &Store, sink: &LocalSink) {
    let Expression::Function { params, .. } = method else {
        return;
    };
    let Some(first_param) = params.first() else {
        return;
    };
    let Pattern::Identifier {
        identifier, span, ..
    } = &first_param.pattern
    else {
        return;
    };

    let receiver_ty = store.unaliased(&first_param.ty).into_type().strip_refs();
    let impl_ty_without_refs = store.unaliased(impl_ty).into_type().strip_refs();
    let types_match = identical(store, &receiver_ty, &impl_ty_without_refs);

    if types_match && identifier != "self" {
        sink.push(diagnostics::infer::receiver_must_be_named_self(
            identifier, *span,
        ));
    }

    if !types_match && identifier == "self" && !receiver_ty.contains_error() {
        let annotation_span = first_param
            .annotation
            .as_ref()
            .map(|a| a.get_span())
            .unwrap_or(*span);
        sink.push(diagnostics::infer::receiver_type_mismatch(
            &impl_ty.stringify(),
            &first_param.ty.strip_refs().stringify(),
            annotation_span,
        ));
    }
}
