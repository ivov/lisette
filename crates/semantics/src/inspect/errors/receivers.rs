use crate::inspect::walk::FileVisitState;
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
            check_method_receiver(method, impl_ty, state.sink);
        }
    }
}

fn check_method_receiver(method: &Expression, impl_ty: &Type, sink: &LocalSink) {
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

    let receiver_ty = first_param.ty.strip_refs();
    let types_match = receiver_ty.shallow_demoted() == impl_ty.strip_refs().shallow_demoted();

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
            &receiver_ty.stringify(),
            annotation_span,
        ));
    }
}
