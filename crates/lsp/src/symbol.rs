use syntax::ast::{Expression, Generic, Span, VariantFields};
use syntax::program::File;

use crate::analysis::{cursor_offset, offset_in_span};
use crate::snapshot::{AnalysisSnapshot, SnapshotPosition};
use crate::traversal::expression_ancestors;

pub(crate) enum OccurrenceKind {
    Declaration,
    Reference,
    Import,
    ShorthandBinding { binding_span: Span },
}

pub(crate) struct ResolvedSymbol {
    pub(crate) kind: OccurrenceKind,
    pub(crate) occurrence_span: Span,
    pub(crate) definition_span: Span,
}

impl ResolvedSymbol {
    pub(crate) fn reference_definition_span(&self) -> Span {
        match self.kind {
            OccurrenceKind::ShorthandBinding { binding_span } => binding_span,
            _ => self.definition_span,
        }
    }

    pub(crate) fn is_import(&self) -> bool {
        matches!(self.kind, OccurrenceKind::Import)
    }
}

pub(crate) fn resolve_symbol(
    snapshot: &AnalysisSnapshot,
    cursor: &SnapshotPosition<'_>,
) -> Option<ResolvedSymbol> {
    let file = cursor.document.file;
    let file_id = cursor.document.file_id;
    let offset = cursor_offset(&file.source, cursor.offset)?;
    recorded_use_at(snapshot, file, file_id, offset)
        .or_else(|| declaration_at(snapshot, file, file_id, offset))
}

fn recorded_use_at(
    snapshot: &AnalysisSnapshot,
    file: &File,
    file_id: u32,
    offset: u32,
) -> Option<ResolvedSymbol> {
    let is_binding = |span: Span| {
        snapshot
            .binding_at(span.file_id, span.byte_offset)
            .is_some_and(|binding| binding.span == span)
    };
    let uses: Vec<_> = snapshot
        .usages()
        .in_file(file_id)
        .iter()
        .filter(|usage| offset_in_span(offset, &usage.usage_span))
        .collect();
    let usage = uses
        .iter()
        .find(|usage| !is_binding(usage.definition_span))
        .or_else(|| uses.first())?;
    let occurrence_span = usage.usage_span;
    let definition_span = usage.definition_span;
    let shorthand_binding = || {
        snapshot
            .binding_at(file_id, offset)
            .map(|binding| binding.span)
            .filter(|span| *span == occurrence_span)
            .or_else(|| {
                uses.iter()
                    .map(|usage| usage.definition_span)
                    .find(|span| is_binding(*span))
            })
    };
    let kind = if file
        .imports()
        .iter()
        .any(|import| import.span == definition_span)
    {
        OccurrenceKind::Import
    } else if !is_binding(definition_span)
        && let Some(binding_span) = shorthand_binding()
    {
        OccurrenceKind::ShorthandBinding { binding_span }
    } else {
        OccurrenceKind::Reference
    };
    Some(ResolvedSymbol {
        kind,
        occurrence_span,
        definition_span,
    })
}

fn declaration_at(
    snapshot: &AnalysisSnapshot,
    file: &File,
    file_id: u32,
    offset: u32,
) -> Option<ResolvedSymbol> {
    let span = snapshot
        .binding_at(file_id, offset)
        .map(|binding| binding.span)
        .or_else(|| {
            expression_ancestors(&file.items, offset)
                .find_map(|expression| declared_name_at(expression, offset))
        })?;
    Some(ResolvedSymbol {
        kind: OccurrenceKind::Declaration,
        occurrence_span: span,
        definition_span: span,
    })
}

fn declared_name_at(expression: &Expression, offset: u32) -> Option<Span> {
    let generic_names = |generics: &[Generic]| {
        generics
            .iter()
            .map(|generic| {
                Span::new(
                    generic.span.file_id,
                    generic.span.byte_offset,
                    generic.name.len() as u32,
                )
            })
            .collect::<Vec<_>>()
    };
    let spans: Vec<Span> = match expression {
        Expression::Function {
            name_span,
            generics,
            ..
        }
        | Expression::TypeAlias {
            name_span,
            generics,
            ..
        }
        | Expression::Interface {
            name_span,
            generics,
            ..
        } => [*name_span]
            .into_iter()
            .chain(generic_names(generics))
            .collect(),
        Expression::ImplBlock { generics, .. } => generic_names(generics),
        Expression::Struct {
            name_span,
            fields,
            generics,
            ..
        } => [*name_span]
            .into_iter()
            .chain(generic_names(generics))
            .chain(fields.as_slice().iter().map(|field| field.name_span))
            .collect(),
        Expression::Enum {
            name_span,
            variants,
            generics,
            ..
        } => [*name_span]
            .into_iter()
            .chain(generic_names(generics))
            .chain(variants.iter().flat_map(|variant| {
                let fields = match &variant.fields {
                    VariantFields::Unit => [].as_slice(),
                    VariantFields::Tuple(fields) | VariantFields::Struct(fields) => fields,
                };
                [variant.name_span]
                    .into_iter()
                    .chain(fields.iter().map(|field| field.name_span))
            }))
            .collect(),
        Expression::Const {
            identifier_span, ..
        } => vec![*identifier_span],
        Expression::VariableDeclaration { name_span, .. } => vec![*name_span],
        _ => return None,
    };
    spans.into_iter().find(|span| offset_in_span(offset, span))
}
