use crate::protocol::RpcResult;
use crate::protocol::*;
use crate::workspace::state::SharedState;

use crate::protocol::{InlayHint, InlayHintKind, InlayHintLabel};
use syntax::ast::{Annotation, Binding, Expression, Pattern, Span};
use syntax::types::{Type, TypeKind};

use crate::protocol::position::LineIndex;
use crate::workspace::snapshot::AnalysisSnapshot;

pub(crate) fn collect(
    snapshot: &AnalysisSnapshot,
    items: &[Expression],
    range: (u32, u32),
    line_index: &LineIndex,
) -> Vec<InlayHint> {
    let mut hints = Vec::new();
    for item in items {
        walk(snapshot, item, range, line_index, &mut hints);
    }
    hints
}

fn walk(
    snapshot: &AnalysisSnapshot,
    expression: &Expression,
    range: (u32, u32),
    line_index: &LineIndex,
    hints: &mut Vec<InlayHint>,
) {
    if !overlaps(expression.get_span(), range) {
        return;
    }

    match expression {
        Expression::Let { binding, .. } | Expression::For { binding, .. } => {
            binding_type_hint(binding, range, line_index, hints);
        }

        Expression::Match { arms, .. } => {
            for arm in arms {
                pattern_hints(snapshot, &arm.pattern, range, line_index, hints);
            }
        }

        Expression::IfLet { pattern, .. } | Expression::WhileLet { pattern, .. } => {
            pattern_hints(snapshot, pattern, range, line_index, hints);
        }

        Expression::Call {
            expression: callee,
            args,
            ..
        } => collect_parameter_hints(callee, args, range, line_index, hints),

        Expression::Lambda { .. } => lambda_hints(expression, range, line_index, hints),

        _ => {}
    }

    for child in expression.children() {
        walk(snapshot, child, range, line_index, hints);
    }
}

fn binding_type_hint(
    binding: &Binding,
    range: (u32, u32),
    line_index: &LineIndex,
    hints: &mut Vec<InlayHint>,
) {
    if binding.annotation.is_some() {
        return;
    }
    let Pattern::Identifier { span, .. } = &binding.pattern else {
        return;
    };
    let at = span.byte_offset + span.byte_length;
    push_type_hint(at, &binding.ty, range, line_index, hints);
}

fn pattern_hints(
    snapshot: &AnalysisSnapshot,
    pattern: &Pattern,
    range: (u32, u32),
    line_index: &LineIndex,
    hints: &mut Vec<InlayHint>,
) {
    pattern.for_each_binding(&mut |_, _, id| {
        if let Some(binding) = id.and_then(|id| snapshot.bindings().get(&id)) {
            push_type_hint(binding.span.end(), &binding.ty, range, line_index, hints);
        }
    });
}

fn lambda_hints(
    lambda: &Expression,
    range: (u32, u32),
    line_index: &LineIndex,
    hints: &mut Vec<InlayHint>,
) {
    let Expression::Lambda {
        params,
        return_annotation,
        body,
        ty,
        ..
    } = lambda
    else {
        return;
    };
    for param in params {
        binding_type_hint(param, range, line_index, hints);
    }

    if matches!(return_annotation, Annotation::Unknown)
        && !matches!(body.as_ref(), Expression::Lambda { .. })
        && let Some(ret) = ty.get_function_ret()
        && !ret.is_unit()
        && !ret.is_variable()
        && !ret.is_uninferred()
        && !ret.is_error()
    {
        let at = leftmost_offset(body);
        if at >= range.0 && at < range.1 {
            hints.push(InlayHint {
                position: line_index.offset_to_position(at),
                label: InlayHintLabel::String(format!("-> {ret}")),
                kind: Some(InlayHintKind::TYPE),
                text_edits: None,
                tooltip: None,
                padding_left: None,
                padding_right: Some(true),
                data: None,
            });
        }
    }
}

fn push_type_hint(
    at: u32,
    ty: &Type,
    range: (u32, u32),
    line_index: &LineIndex,
    hints: &mut Vec<InlayHint>,
) {
    if ty.is_variable() || ty.is_uninferred() || ty.is_error() {
        return;
    }
    if at >= range.0 && at < range.1 {
        hints.push(InlayHint {
            position: line_index.offset_to_position(at),
            label: InlayHintLabel::String(format!(": {ty}")),
            kind: Some(InlayHintKind::TYPE),
            text_edits: None,
            tooltip: None,
            padding_left: None,
            padding_right: None,
            data: None,
        });
    }
}

fn collect_parameter_hints(
    callee: &Expression,
    args: &[Expression],
    range: (u32, u32),
    line_index: &LineIndex,
    hints: &mut Vec<InlayHint>,
) {
    let callee_ty = callee.get_type();
    let TypeKind::Function(f) = callee_ty.kind() else {
        return;
    };

    for (arg, parameter) in args.iter().zip(&f.params) {
        let Some(name) = &parameter.name else {
            continue;
        };

        if let Expression::Identifier { value, .. } = arg
            && value.as_str() == name.as_str()
        {
            continue;
        }

        let at = leftmost_offset(arg);
        if at >= range.0 && at < range.1 {
            hints.push(InlayHint {
                position: line_index.offset_to_position(at),
                label: InlayHintLabel::String(format!("{name}:")),
                kind: Some(InlayHintKind::PARAMETER),
                text_edits: None,
                tooltip: None,
                padding_left: None,
                padding_right: Some(true),
                data: None,
            });
        }
    }
}

fn overlaps(span: Span, range: (u32, u32)) -> bool {
    span.byte_offset < range.1 && span.byte_offset + span.byte_length > range.0
}

fn leftmost_offset(expr: &Expression) -> u32 {
    let mut min = expr.get_span().byte_offset;
    for child in expr.children() {
        min = min.min(leftmost_offset(child));
    }
    min
}

pub(crate) fn inlay_hint(
    state: &SharedState,
    params: InlayHintParams,
) -> RpcResult<Option<Vec<InlayHint>>> {
    let uri = &params.text_document.uri;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(document) = snapshot.document(uri) else {
        return Ok(None);
    };
    let file = document.file;
    let line_index = document.line_index;

    let eof = file.source.len() as u32;
    let start = line_index
        .position_to_offset(params.range.start)
        .unwrap_or(eof);
    let end = line_index
        .position_to_offset(params.range.end)
        .unwrap_or(eof);

    Ok(Some(collect(
        &snapshot,
        &file.items,
        (start, end),
        line_index,
    )))
}
