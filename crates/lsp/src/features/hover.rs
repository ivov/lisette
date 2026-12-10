use crate::features::symbol::resolve_symbol;
use crate::protocol::RpcResult;
use crate::protocol::position::cursor_offset;
use crate::protocol::*;
use crate::workspace::state::SharedState;
use syntax::doc_text::to_markdown;

use syntax::ast::{Expression, Span};
use syntax::program::Definition;
use syntax::types::Type;

use crate::features::patterns::pattern_type_at;
use crate::features::symbol::ResolvedSymbol;
use crate::features::traversal::find_expression_at;
use crate::protocol::position::offset_in_span;
use crate::workspace::snapshot::AnalysisSnapshot;

pub(crate) fn resolve_declaration_hover(
    expression: &Expression,
    symbol: Option<&ResolvedSymbol>,
    snapshot: &AnalysisSnapshot,
) -> Option<(Type, Span)> {
    if !matches!(
        expression,
        Expression::TypeAlias { .. }
            | Expression::Function { .. }
            | Expression::Enum { .. }
            | Expression::Struct { .. }
            | Expression::Interface { .. }
    ) {
        return None;
    }
    let symbol = symbol?;
    let definition = definition_named_at(snapshot, symbol.definition_span)?;
    let ty = definition
        .instantiate_alias_target(&[], false)
        .unwrap_or_else(|| definition.ty.body.clone());
    Some((ty, symbol.occurrence_span))
}

fn definition_named_at(snapshot: &AnalysisSnapshot, span: Span) -> Option<&Definition> {
    snapshot
        .definitions()
        .values()
        .find(|definition| definition.name_span == Some(span))
}

pub(crate) fn get_hover_type_and_span(
    snapshot: &AnalysisSnapshot,
    expression: &Expression,
    offset: u32,
) -> Option<(Type, Span)> {
    let mut in_pattern = None;
    expression.introduced_patterns(|pattern, _| {
        if in_pattern.is_none() {
            in_pattern = pattern_type_at(snapshot, pattern, offset);
        }
    });
    if in_pattern.is_some() {
        return in_pattern;
    }

    match expression {
        Expression::IfLet { pattern, .. } | Expression::WhileLet { pattern, .. }
            if offset_in_span(offset, &pattern.get_span()) =>
        {
            return None;
        }

        Expression::StructCall {
            field_assignments, ..
        } => {
            if let Some(fa) = field_assignments
                .iter()
                .find(|fa| offset_in_span(offset, &fa.name_span))
            {
                return Some((fa.value.get_type(), fa.name_span));
            }
        }

        Expression::Struct { fields, .. } => {
            if let Some(field) = fields.iter().find(|f| offset_in_span(offset, &f.name_span)) {
                return Some((field.ty.clone(), field.name_span));
            }
        }

        Expression::Const { ty, .. } => return Some((ty.clone(), expression.get_span())),

        _ => {}
    }

    expression
        .value_type()
        .map(|ty| (ty, expression.get_span()))
}

fn extract_doc_from_expression(expression: &Expression, offset: u32) -> Option<String> {
    match expression {
        Expression::Const { doc, .. } | Expression::VariableDeclaration { doc, .. } => doc.clone(),

        Expression::Function { doc, name_span, .. }
        | Expression::TypeAlias { doc, name_span, .. }
        | Expression::Interface { doc, name_span, .. } => offset_in_span(offset, name_span)
            .then(|| doc.clone())
            .flatten(),

        Expression::Enum { doc, variants, .. } => variants
            .iter()
            .find(|v| offset_in_span(offset, &v.name_span))
            .and_then(|v| v.doc.clone())
            .or_else(|| doc.clone()),

        Expression::Struct { doc, fields, .. } => fields
            .iter()
            .find(|f| offset_in_span(offset, &f.name_span))
            .and_then(|f| f.doc.clone())
            .or_else(|| doc.clone()),

        _ => None,
    }
}

fn find_doc_at_definition_span(
    definition_span: Span,
    snapshot: &AnalysisSnapshot,
) -> Option<String> {
    let file = snapshot.files().get(&definition_span.file_id)?;
    let expression = find_expression_at(&file.items, definition_span.byte_offset)?;
    extract_doc_from_expression(expression, definition_span.byte_offset)
}

pub(crate) fn get_hover_doc(
    expression: &Expression,
    offset: u32,
    symbol: Option<&ResolvedSymbol>,
    snapshot: &AnalysisSnapshot,
) -> Option<String> {
    if let Some(doc) = extract_doc_from_expression(expression, offset) {
        return Some(doc);
    }
    let definition_span = symbol?.definition_span;
    find_doc_at_definition_span(definition_span, snapshot)
        .or_else(|| definition_named_at(snapshot, definition_span)?.doc.clone())
}

pub(crate) fn hover(state: &SharedState, params: HoverParams) -> RpcResult<Option<Hover>> {
    let uri = &params.text_document_position_params.text_document.uri;
    let position = params.text_document_position_params.position;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(cursor) = snapshot.position(uri, position) else {
        return Ok(None);
    };
    let file = cursor.document.file;
    let line_index = cursor.document.line_index;
    let Some(offset) = cursor_offset(&file.source, cursor.offset) else {
        return Ok(None);
    };

    let Some(expression) = find_expression_at(&file.items, offset) else {
        return Ok(None);
    };

    let symbol = resolve_symbol(&snapshot, &cursor);
    let Some((ty, span)) = resolve_declaration_hover(expression, symbol.as_ref(), &snapshot)
        .or_else(|| get_hover_type_and_span(&snapshot, expression, offset))
    else {
        return Ok(None);
    };

    if ty.is_variable() || ty.is_uninferred() || ty.is_error() {
        return Ok(None);
    }

    let doc = get_hover_doc(expression, offset, symbol.as_ref(), &snapshot).or_else(|| {
        let type_id = ty.get_qualified_id()?;
        snapshot.definitions().get(type_id)?.doc.clone()
    });

    let content = match doc {
        Some(doc) => format!("```lisette\n{ty}\n```\n\n---\n\n{}", to_markdown(&doc)),
        None => format!("```lisette\n{ty}\n```"),
    };

    Ok(Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: content,
        }),
        range: Some(line_index.span_to_range(span)),
    }))
}
