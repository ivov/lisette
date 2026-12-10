use super::{id_is_in_package, without_trailing_identifier};
use crate::protocol::{CompletionItem, CompletionItemKind};
use semantics::MemberKind;
use semantics::promoted_members;
use syntax::ast::Expression;
use syntax::lex::{Lexer, Token, TokenKind};
use syntax::program::DefinitionBody;
use syntax::types::TypeList;
use syntax::types::{Type, TypeKind};

use crate::features::traversal::find_expression_at;
use crate::workspace::snapshot::AnalysisSnapshot;
use syntax::ast::{StructCallResolution, StructFieldAssignment};
use syntax::program;
use syntax::program::Definition;
use syntax::program::File;
use syntax::types;

pub(crate) fn get_instance_completions(
    type_id: &str,
    snapshot: &AnalysisSnapshot,
    current_package: &str,
) -> Vec<CompletionItem> {
    let same_package = id_is_in_package(type_id, current_package);
    let mut items = Vec::new();
    struct_field_completions(type_id, snapshot, same_package, &mut items);

    let ty = TypeKind::Nominal {
        id: types::Symbol::from_raw(type_id),
        params: TypeList::new(),
        writable: false,
    }
    .into();
    for method in program::methods_for_type(&ty, &Default::default(), |id| {
        snapshot.definitions().get(id)
    })
    .into_values()
    {
        if same_package || method.visibility.is_public() {
            items.push(CompletionItem {
                label: method.source_name.to_string(),
                kind: Some(CompletionItemKind::METHOD),
                detail: Some(method.ty.body.to_string()),
                ..Default::default()
            });
        }
    }

    promoted_member_completions(&ty, snapshot, current_package, &mut items);

    items
}

fn promoted_member_completions(
    ty: &Type,
    snapshot: &AnalysisSnapshot,
    current_package: &str,
    items: &mut Vec<CompletionItem>,
) {
    for (name, member) in promoted_members(ty, |id| snapshot.definitions().get(id)) {
        let is_public = match &member.kind {
            MemberKind::Field { visibility, .. } => visibility.is_public(),
            MemberKind::Method(method) => method.visibility.is_public(),
        };
        if !is_public && !id_is_in_package(member.declaring_type.as_str(), current_package) {
            continue;
        }
        let item = match &member.kind {
            MemberKind::Field { ty, .. } => CompletionItem {
                label: name.to_string(),
                kind: Some(CompletionItemKind::FIELD),
                detail: Some(ty.to_string()),
                ..Default::default()
            },
            MemberKind::Method(method) => CompletionItem {
                label: method.source_name.to_string(),
                kind: Some(CompletionItemKind::METHOD),
                detail: Some(method.ty.body.to_string()),
                ..Default::default()
            },
        };
        match items
            .iter_mut()
            .find(|existing| existing.label == item.label)
        {
            Some(existing) => *existing = item,
            None => items.push(item),
        }
    }
}

fn struct_field_completions(
    type_id: &str,
    snapshot: &AnalysisSnapshot,
    same_package: bool,
    items: &mut Vec<CompletionItem>,
) {
    if let Some(Definition {
        body: DefinitionBody::Struct { fields, .. },
        ..
    }) = snapshot.definitions().get(type_id)
    {
        for field in fields {
            if same_package || field.visibility.is_public() {
                items.push(CompletionItem {
                    label: field.name.to_string(),
                    kind: Some(CompletionItemKind::FIELD),
                    detail: Some(field.ty.to_string()),
                    ..Default::default()
                });
            }
        }
    }
}

pub(crate) fn detect_struct_literal_field_context(
    file: &File,
    offset: u32,
) -> Option<(&StructCallResolution, &Type, &[StructFieldAssignment])> {
    let tokens = Lexer::new(&file.source, 0).lex().tokens;
    let split = tokens.partition_point(|t| (t.byte_offset as usize) < offset as usize);
    if !in_field_name_position(tokens.get(..split)?) {
        return None;
    }

    let Expression::StructCall {
        resolution,
        ty,
        field_assignments,
        spread,
        ..
    } = find_expression_at(&file.items, offset)?
    else {
        return None;
    };

    if let Some(spread_span) = spread.span()
        && offset >= spread_span.byte_offset
    {
        return None;
    }

    Some((resolution, ty, field_assignments))
}

fn in_field_name_position(before: &[Token]) -> bool {
    matches!(
        without_trailing_identifier(before).last(),
        Some(token) if matches!(token.kind, TokenKind::LeftCurlyBrace | TokenKind::Comma)
    )
}

pub(crate) fn get_struct_literal_completions(
    type_id: &str,
    resolution: &StructCallResolution,
    snapshot: &AnalysisSnapshot,
    same_package: bool,
    assigned: &[StructFieldAssignment],
    offset: u32,
) -> Vec<CompletionItem> {
    let mut items = Vec::new();
    struct_field_completions(type_id, snapshot, same_package, &mut items);
    enum_variant_field_completions(type_id, resolution, snapshot, &mut items);
    items.retain(|item| {
        !assigned.iter().any(|assignment| {
            assignment.name.as_str() == item.label && !cursor_on_name(assignment, offset)
        })
    });
    items
}

fn enum_variant_field_completions(
    type_id: &str,
    resolution: &StructCallResolution,
    snapshot: &AnalysisSnapshot,
    items: &mut Vec<CompletionItem>,
) {
    let Some(Definition {
        body: DefinitionBody::Enum { variants, .. },
        ..
    }) = snapshot.definitions().get(type_id)
    else {
        return;
    };
    let Some(variant) = resolution
        .variant_name()
        .and_then(|variant_name| variants.by_name(variant_name))
    else {
        return;
    };
    for field in variant.fields.iter() {
        items.push(CompletionItem {
            label: field.name.to_string(),
            kind: Some(CompletionItemKind::FIELD),
            detail: Some(field.ty.to_string()),
            ..Default::default()
        });
    }
}

fn cursor_on_name(assignment: &StructFieldAssignment, offset: u32) -> bool {
    let start = assignment.name_span.byte_offset;
    offset >= start && offset <= start + assignment.name_span.byte_length
}
