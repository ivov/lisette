use crate::protocol::RpcResult;
use crate::protocol::position::LineIndex;
use crate::protocol::*;
use crate::workspace::state::SharedState;
use std::sync::atomic::Ordering;
use syntax::program::is_test_file;

use crate::workspace::snapshot::SnapshotDocument;
use imports::EditTarget;
use syntax::ast::{Expression, IdentifierResolution};
use syntax::lex::{BOOLEAN_LITERALS, Token, TokenKind};
use syntax::package_id::{PRELUDE_PACKAGE_ID, strip_prelude_prefix};
use syntax::program::{DefinitionBody, method_lookup_key};
use syntax::resolution::ARRAY_CONSTRUCTORS;
use syntax::resolution::{NativeTypeKind, resolved_definition_name};
use syntax::types::{CompoundKind, Type, TypeKind};
use syntax::types::{SELF_PARAMETER_NAME, SELF_TYPE_NAME};

use crate::features::definition::get_root_expression;
use crate::features::scope::visible_bindings;
use crate::features::traversal::find_expression_at;
use crate::workspace::snapshot::AnalysisSnapshot;
use syntax::program::AliasKind;
use syntax::program::Definition;
use syntax::program::File;

mod attribute_names;
mod imports;
mod members;

use members::{
    detect_struct_literal_field_context, get_instance_completions, get_struct_literal_completions,
};

pub(crate) use attribute_names::attribute_completions;

pub(crate) fn without_trailing_identifier<'source, 'tokens>(
    tokens: &'tokens [Token<'source>],
) -> &'tokens [Token<'source>] {
    match tokens.split_last() {
        Some((last, rest)) if last.kind == TokenKind::Identifier => rest,
        _ => tokens,
    }
}

pub(crate) fn get_package_prefix(source: &str, offset: usize) -> Option<(&str, usize)> {
    let before = source
        .get(..offset)?
        .trim_end_matches(|c: char| c.is_alphanumeric() || c == '_');
    let before_dot = before.strip_suffix('.')?;
    let dot_offset = before_dot.len();

    let base = match before_dot.strip_suffix(']') {
        Some(indexed) => indexed.rsplit_once('[')?.0,
        None => before_dot,
    };

    let identifier = base
        .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
        .next()?;
    if identifier.is_empty() || !identifier.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        return None;
    }
    Some((identifier, dot_offset))
}

pub(crate) fn definition_to_completion_kind(definition: &Definition) -> CompletionItemKind {
    match &definition.body {
        DefinitionBody::Struct { .. } => CompletionItemKind::STRUCT,
        DefinitionBody::Enum { .. } => CompletionItemKind::ENUM,
        DefinitionBody::Interface { .. } => CompletionItemKind::INTERFACE,
        DefinitionBody::TypeAlias { .. } => CompletionItemKind::TYPE_PARAMETER,
        DefinitionBody::Value { .. } => {
            if definition.ty.body.is_function() {
                CompletionItemKind::FUNCTION
            } else {
                CompletionItemKind::CONSTANT
            }
        }
    }
}

pub(crate) fn type_name(ty: &Type) -> Option<String> {
    let resolved = ty.without_spelling();
    if let TypeKind::Compound {
        kind: CompoundKind::Ref,
        args,
        ..
    } = resolved.kind()
    {
        return args.first().and_then(type_name);
    }
    method_lookup_key(&resolved).map(|key| key.to_string())
}

fn element_type_name(ty: &Type) -> Option<String> {
    if let TypeKind::Array { element, .. } = ty.kind() {
        return type_name(element);
    }

    match ty.as_compound()? {
        (CompoundKind::Slice | CompoundKind::EnumeratedSlice, args) => {
            args.first().and_then(type_name)
        }
        (CompoundKind::Map, args) => args.get(1).and_then(type_name),
        _ => None,
    }
}

pub(crate) fn resolve_variable_type(
    var_name: &str,
    file: &File,
    offset: u32,
    snapshot: &AnalysisSnapshot,
    indexed: bool,
) -> Option<String> {
    let bindings = visible_bindings(file, offset, snapshot);
    let ty = bindings.get(var_name)?;
    let (resolved, _) = Type::remove_vars(&[ty]);
    let ty = resolved.first()?;

    if indexed {
        element_type_name(ty)
    } else {
        type_name(ty)
    }
}

pub(crate) enum DotContext {
    Instance(String),
    TypeLevel(String),
}

pub(crate) fn detect_dot_context(
    file: &File,
    offset: u32,
    snapshot: &AnalysisSnapshot,
) -> Option<DotContext> {
    let Expression::DotAccess {
        expression, member, ..
    } = find_expression_at(&file.items, offset.saturating_sub(1))?
    else {
        return None;
    };

    if let Some(name) = resolved_definition_name(expression)
        && strip_prelude_prefix(name).and_then(NativeTypeKind::from_name)
            == Some(NativeTypeKind::Array)
    {
        return Some(DotContext::TypeLevel(name.to_string()));
    }
    if !member.is_empty() {
        if !matches!(
            get_root_expression(expression),
            Expression::Identifier {
                resolution,
                ..
            } if !matches!(resolution, IdentifierResolution::Binding(_))
        ) {
            let ty = expression.get_type();
            return type_name(&ty).map(DotContext::Instance);
        }
        return None;
    }

    if let Expression::Identifier {
        resolution: IdentifierResolution::Definition { name, .. },
        ..
    } = expression.as_ref()
        && snapshot
            .definitions()
            .get(name.as_str())
            .is_some_and(|definition| definition.is_type_definition())
    {
        return Some(DotContext::TypeLevel(name.to_string()));
    }

    let ty = expression.get_type();
    if let Some(type_id) = type_name(&ty) {
        return Some(DotContext::Instance(type_id));
    }

    None
}

pub(crate) fn get_type_completions(
    type_id: &str,
    snapshot: &AnalysisSnapshot,
    current_package: &str,
) -> Vec<CompletionItem> {
    if type_id == "prelude.Array" {
        return ARRAY_CONSTRUCTORS
            .iter()
            .map(|constructor| CompletionItem {
                label: constructor.name.to_string(),
                kind: Some(CompletionItemKind::METHOD),
                detail: Some(constructor.signature.to_string()),
                ..Default::default()
            })
            .collect();
    }

    let target = alias_target(type_id, snapshot);
    let method_id = target.as_deref().unwrap_or(type_id);

    let mut items = enum_variant_items(method_id, snapshot).unwrap_or_default();

    let same_package = id_is_in_package(method_id, current_package);
    let method_prefix = format!("{method_id}.");
    #[expect(clippy::iter_over_hash_type)]
    for (qname, definition) in snapshot.definitions().iter() {
        if let Some(method_name) = qname.strip_prefix(method_prefix.as_str())
            && !method_name.contains('.')
            && matches!(definition.body, DefinitionBody::Value { .. })
            && (same_package || definition.visibility.is_public())
            && !items.iter().any(|item| item.label == method_name)
        {
            items.push(CompletionItem {
                label: method_name.to_string(),
                kind: Some(CompletionItemKind::METHOD),
                detail: Some(definition.ty.body.to_string()),
                ..Default::default()
            });
        }
    }

    items
}

pub(crate) fn id_is_in_package(qualified_id: &str, package: &str) -> bool {
    qualified_id.starts_with(package) && qualified_id.as_bytes().get(package.len()) == Some(&b'.')
}

fn enum_variant_items(type_id: &str, snapshot: &AnalysisSnapshot) -> Option<Vec<CompletionItem>> {
    let to_item = |name: &str| CompletionItem {
        label: name.to_string(),
        kind: Some(CompletionItemKind::ENUM_MEMBER),
        ..Default::default()
    };
    match &snapshot.definitions().get(type_id)?.body {
        DefinitionBody::Enum { variants, .. } => {
            Some(variants.iter().map(|v| to_item(&v.name)).collect())
        }
        _ => None,
    }
}

fn alias_target(type_id: &str, snapshot: &AnalysisSnapshot) -> Option<String> {
    let def = snapshot.definitions().get(type_id)?;
    let DefinitionBody::TypeAlias {
        generics,
        alias: AliasKind::Transparent { .. },
        ..
    } = &def.body
    else {
        return None;
    };
    if !generics.is_empty() {
        return None;
    }
    let target = def.ty.body.without_spelling();
    if target.is_array() {
        return None;
    }
    let target = method_lookup_key(&target)?.to_string();
    (target != type_id).then_some(target)
}

pub(crate) fn imported_package_completions(
    package_name: &str,
    file: &File,
    snapshot: &AnalysisSnapshot,
) -> Option<Vec<CompletionItem>> {
    let imports = file.imports();
    let imp = imports.iter().find(|imp| {
        imp.effective_alias(&snapshot.analysis.emit_input.go_package_names)
            .as_deref()
            == Some(package_name)
    })?;

    let mut items = Vec::new();
    #[expect(clippy::iter_over_hash_type)]
    for (qname, definition) in snapshot.definitions().iter() {
        if let Some(rest) = qname.strip_prefix(imp.name.as_str())
            && let Some(name) = rest.strip_prefix('.')
            && !name.contains('.')
            && definition.visibility.is_public()
        {
            items.push(CompletionItem {
                label: name.to_string(),
                kind: Some(definition_to_completion_kind(definition)),
                detail: Some(definition.ty.body.to_string()),
                ..Default::default()
            });
        }
    }
    Some(items)
}

pub(crate) fn dot_context_completions(
    file: &File,
    offset: u32,
    snapshot: &AnalysisSnapshot,
) -> Option<Vec<CompletionItem>> {
    let context = detect_dot_context(file, offset, snapshot)?;
    Some(match context {
        DotContext::Instance(type_id) => {
            get_instance_completions(&type_id, snapshot, &file.package_id)
        }
        DotContext::TypeLevel(type_id) => {
            get_type_completions(&type_id, snapshot, &file.package_id)
        }
    })
}

pub(crate) fn package_prefix_completions(
    prefix: &str,
    document: &SnapshotDocument,
    offset: u32,
    target: EditTarget,
    snapshot: &AnalysisSnapshot,
) -> Vec<CompletionItem> {
    let file = document.file;
    for package in [file.package_id.as_str(), PRELUDE_PACKAGE_ID] {
        let qualified = format!("{package}.{prefix}");
        if let Some(definition) = snapshot.definitions().get(qualified.as_str())
            && definition.is_type_definition()
        {
            return get_type_completions(&qualified, snapshot, &file.package_id);
        }
    }

    for import in file.imports() {
        let qualified = format!("{}.{}", import.name, prefix);
        if let Some(definition) = snapshot.definitions().get(qualified.as_str())
            && definition.is_type_definition()
            && definition.visibility.is_public()
        {
            return get_type_completions(&qualified, snapshot, &file.package_id);
        }
    }

    let indexed = (offset as usize)
        .checked_sub(2)
        .and_then(|index| file.source.as_bytes().get(index))
        == Some(&b']');
    if let Some(type_id) = resolve_variable_type(prefix, file, offset, snapshot, indexed) {
        return get_instance_completions(&type_id, snapshot, &file.package_id);
    }

    let packages = snapshot.importable_packages();
    imports::not_yet_imported(&packages, file, snapshot)
        .into_iter()
        .filter(|importable| importable.name == prefix)
        .flat_map(|importable| {
            imports::member_completions(importable, file, document.line_index, target)
        })
        .collect()
}

pub(crate) fn struct_literal_field_completions(
    file: &File,
    offset: u32,
    snapshot: &AnalysisSnapshot,
) -> Option<Vec<CompletionItem>> {
    let (resolution, ty, assigned) = detect_struct_literal_field_context(file, offset)?;
    let type_id = type_name(ty)?;
    let same_package = id_is_in_package(&type_id, &file.package_id);
    Some(get_struct_literal_completions(
        &type_id,
        resolution,
        snapshot,
        same_package,
        assigned,
        offset,
    ))
}

pub(crate) fn general_completions(
    document: &SnapshotDocument,
    offset: u32,
    target: EditTarget,
    snapshot: &AnalysisSnapshot,
) -> Vec<CompletionItem> {
    let file = document.file;
    let mut items = Vec::new();

    let keywords = TokenKind::keyword_spellings()
        .chain(BOOLEAN_LITERALS)
        .chain([SELF_PARAMETER_NAME]);
    for keyword in keywords {
        items.push(CompletionItem {
            label: keyword.to_string(),
            kind: Some(CompletionItemKind::KEYWORD),
            ..Default::default()
        });
    }

    items.push(CompletionItem {
        label: SELF_TYPE_NAME.to_string(),
        kind: Some(CompletionItemKind::TYPE_PARAMETER),
        ..Default::default()
    });

    for package in [file.package_id.as_str(), PRELUDE_PACKAGE_ID] {
        let package_prefix = format!("{package}.");
        #[expect(clippy::iter_over_hash_type)]
        for (qname, definition) in snapshot.definitions().iter() {
            if let Some(name) = qname.strip_prefix(&package_prefix)
                && !name.contains('.')
                && !items.iter().any(|item| item.label == name)
            {
                items.push(CompletionItem {
                    label: name.to_string(),
                    kind: Some(definition_to_completion_kind(definition)),
                    detail: Some(definition.ty.body.to_string()),
                    ..Default::default()
                });
            }
        }
    }

    for import in file.imports() {
        let alias = import
            .effective_alias(&snapshot.analysis.emit_input.go_package_names)
            .unwrap_or_else(|| import.name.to_string());
        items.push(CompletionItem {
            label: alias,
            kind: Some(CompletionItemKind::MODULE),
            ..Default::default()
        });
    }

    let packages = snapshot.importable_packages();
    let unimported = imports::not_yet_imported(&packages, file, snapshot);
    items.extend(imports::package_completions(
        &unimported,
        file,
        document.line_index,
        target,
    ));

    let bindings = visible_bindings(file, offset, snapshot);
    items.retain(|item| !bindings.contains_key(&item.label));
    items.extend(bindings.into_iter().map(|(name, ty)| CompletionItem {
        label: name,
        kind: Some(CompletionItemKind::VARIABLE),
        detail: Some(ty.to_string()),
        ..Default::default()
    }));

    items
}

pub(crate) fn completion(
    state: &SharedState,
    params: CompletionParams,
) -> RpcResult<Option<CompletionResponse>> {
    let uri = &params.text_document_position.text_document.uri;
    let position = params.text_document_position.position;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(cursor) = snapshot.position(uri, position) else {
        return Ok(None);
    };
    let document = &cursor.document;
    let file = document.file;
    let offset = cursor.offset;

    let is_test_file = is_test_file(uri.path());
    if let Some(items) = attribute_completions(&file.source, offset as usize, is_test_file) {
        return Ok(Some(CompletionResponse::Array(items)));
    }

    let target = edit_target(state, &file.source, document.line_index, offset, position);

    let package_prefix = get_package_prefix(&file.source, offset as usize);

    if let Some((package_name, _)) = package_prefix
        && let Some(items) = imported_package_completions(package_name, file, &snapshot)
    {
        return Ok(Some(CompletionResponse::Array(items)));
    }

    if let Some(items) = dot_context_completions(file, offset, &snapshot) {
        return Ok(Some(CompletionResponse::Array(items)));
    }

    if let Some((prefix, dot_offset)) = package_prefix {
        let after_dot = dot_offset as u32 + 1;
        let items = package_prefix_completions(prefix, document, after_dot, target, &snapshot);
        return Ok(Some(CompletionResponse::Array(items)));
    }

    if let Some(items) = struct_literal_field_completions(file, offset, &snapshot) {
        return Ok(Some(CompletionResponse::Array(items)));
    }

    Ok(Some(CompletionResponse::Array(general_completions(
        document, offset, target, &snapshot,
    ))))
}

fn edit_target(
    state: &SharedState,
    source: &str,
    line_index: &LineIndex,
    offset: u32,
    position: Position,
) -> EditTarget {
    let offset = offset as usize;
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let (before, after) = source.split_at_checked(offset).unwrap_or((source, ""));
    let start = offset
        - before
            .rsplit(|c: char| !is_word(c))
            .next()
            .map_or(0, str::len);
    let end = offset
        + after
            .split(|c: char| !is_word(c))
            .next()
            .map_or(0, str::len);
    let start = line_index.offset_to_position(start as u32);

    EditTarget {
        insert: Range {
            start,
            end: position,
        },
        replace: Range {
            start,
            end: line_index.offset_to_position(end as u32),
        },
        insert_replace_support: state.insert_replace_support.load(Ordering::Relaxed),
    }
}
