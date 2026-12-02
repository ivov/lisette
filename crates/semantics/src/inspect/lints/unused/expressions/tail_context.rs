use syntax::ast::{Annotation, Expression, Span};
use syntax::types::Type;

use super::{TailContext, carries_no_value};

pub(super) fn tail_context_for_function<'a>(
    body: &Expression,
    return_type: &'a Type,
    return_annotation: &Annotation,
) -> Option<TailContext<'a>> {
    let is_implicit_return = matches!(return_annotation, Annotation::Unknown);
    let body_ty = body.get_type();
    let tail_is_discarded =
        is_implicit_return && (return_type.is_unit() || body_ty.is_ignored() || body_ty.is_never());
    tail_is_discarded.then(|| TailContext {
        expected_span: return_anchor_span(body.get_span()),
        expected_ty: return_type,
    })
}

pub(super) fn tail_context_for_lambda<'a>(
    ty: &'a Type,
    span: Span,
    return_annotation: &Annotation,
    body_ty: &'a Type,
) -> Option<TailContext<'a>> {
    let is_implicit_return = matches!(return_annotation, Annotation::Unknown);
    let lambda_returns_unit = matches!(ty, Type::Function(f) if f.return_type.is_unit());
    let tail_is_discarded =
        is_implicit_return && (lambda_returns_unit || carries_no_value(body_ty));
    let lambda_return_ty: &'a Type = match ty {
        Type::Function(f) => &f.return_type,
        _ => body_ty,
    };
    tail_is_discarded.then(|| TailContext {
        expected_span: return_anchor_span(span),
        expected_ty: lambda_return_ty,
    })
}

fn return_anchor_span(span: Span) -> Span {
    Span::new(span.file_id, span.byte_offset, 1)
}
