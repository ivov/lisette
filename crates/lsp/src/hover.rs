use syntax::ast::{Binding, Expression, Span};
use syntax::program::Definition;
use syntax::types::Type;

use crate::offset_in_span;
use crate::patterns::get_pattern_element_type;
use crate::snapshot::AnalysisSnapshot;
use crate::symbol::ResolvedSymbol;
use crate::traversal::find_expression_at;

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

/// Extract the type and span for hover display at the given offset within an expression.
pub(crate) fn get_hover_type_and_span(
    snapshot: &AnalysisSnapshot,
    expression: &Expression,
    offset: u32,
) -> Option<(Type, Span)> {
    fn get_binding_type(
        snapshot: &AnalysisSnapshot,
        binding: &Binding,
        offset: u32,
    ) -> Option<(Type, Span)> {
        get_pattern_element_type(snapshot, &binding.pattern, &binding.ty, offset)
    }

    match expression {
        Expression::Let { binding, .. } | Expression::For { binding, .. } => {
            if let Some(result) = get_binding_type(snapshot, binding, offset) {
                return Some(result);
            }
        }

        Expression::Function { params, .. } | Expression::Lambda { params, .. } => {
            for param in params {
                if let Some(result) = get_binding_type(snapshot, param, offset) {
                    return Some(result);
                }
            }
        }

        Expression::Match { subject, arms, .. } => {
            for arm in arms {
                if let Some(result) =
                    get_pattern_element_type(snapshot, &arm.pattern, &subject.get_type(), offset)
                {
                    return Some(result);
                }
            }
        }

        Expression::IfLet {
            pattern, scrutinee, ..
        } => {
            if offset_in_span(offset, &pattern.get_span()) {
                if let Some(result) =
                    get_pattern_element_type(snapshot, pattern, &scrutinee.get_type(), offset)
                {
                    return Some(result);
                }
                let ty = pattern.get_type().unwrap_or_else(|| scrutinee.get_type());
                return Some((ty, pattern.get_span()));
            }
        }

        Expression::WhileLet {
            pattern, scrutinee, ..
        } => {
            if offset_in_span(offset, &pattern.get_span()) {
                if let Some(result) =
                    get_pattern_element_type(snapshot, pattern, &scrutinee.get_type(), offset)
                {
                    return Some(result);
                }
                let ty = pattern.get_type().unwrap_or_else(|| scrutinee.get_type());
                return Some((ty, pattern.get_span()));
            }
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

/// Extract the doc comment from an AST expression at a given offset.
///
/// For expressions with sub-items (enum variants, struct fields), checks whether
/// the offset lands on a sub-item and returns that sub-item's doc instead.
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

/// Recover the doc comment from the AST expression at a definition's span.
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
