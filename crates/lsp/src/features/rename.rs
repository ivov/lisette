use crate::features::definition::is_generated_typedef_span;
use crate::features::references::{Completeness, reference_locations, spells_self};
use crate::features::symbol::resolve_symbol;
use crate::features::traversal::shorthand_field_at;
use crate::features::validation;
use crate::protocol::RpcResult;
use crate::protocol::*;
use syntax::casing::to_screaming_snake_case;
use syntax::types::SELF_TYPE_NAME;

use crate::features::traversal::find_expression_at;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::Arc;
use syntax::ast::Expression;
use syntax::casing::is_screaming_snake_case;

use syntax::ast::Span;

use crate::protocol::position::LineIndex;
use crate::protocol::{TextEdit, Url};
use crate::workspace::snapshot::AnalysisSnapshot;
use crate::workspace::state::SharedState;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Location {
    uri: Url,
    offset: u32,
}

struct EditedSources {
    sources: Vec<(Url, String)>,
    edited: HashSet<Location>,
    definitions: HashSet<Location>,
}

pub(crate) fn check_rename(
    state: &SharedState,
    origin: &AnalysisSnapshot,
    edits: &HashMap<Url, Vec<TextEdit>>,
    definitions: &[Span],
    new_name: &str,
    renames_field: bool,
) -> Result<(), String> {
    let definitions: HashSet<Location> = definitions
        .iter()
        .filter_map(|span| {
            Some(Location {
                uri: origin.source(span.file_id)?.uri.clone(),
                offset: span.byte_offset,
            })
        })
        .collect();
    let edited = apply_edits(state, edits, &definitions, new_name, renames_field)
        .ok_or("Cannot read a file that the rename edits")?;

    let mut keys = Vec::new();
    for (uri, _) in &edited.sources {
        if let Some(key) = state.key_for(uri)
            && !keys.contains(&key)
        {
            keys.push(key);
        }
    }
    let mut recorded = HashSet::new();
    for key in keys {
        let Some(before) = state.analysis_for(&key).ok().or_else(|| {
            let current = state.analyze_with_sources(&key, &[])?.ok()?;
            Some(Arc::new(current))
        }) else {
            continue;
        };
        let Some(after) = state.analyze_with_sources(&key, &edited.sources) else {
            continue;
        };
        let after = after.map_err(|diagnostics| {
            let reason = diagnostics
                .first()
                .map_or("", |diagnostic| diagnostic.message.as_str());
            format!("Renaming to `{new_name}` makes the file fail to parse: {reason}")
        })?;
        check_errors(&before, &after, new_name)?;
        check_uses(&after, &edited, new_name, &mut recorded)?;
    }
    check_all_recorded(&edited, &recorded, new_name)
}

fn apply_edits(
    state: &SharedState,
    edits: &HashMap<Url, Vec<TextEdit>>,
    definitions: &HashSet<Location>,
    new_name: &str,
    renames_field: bool,
) -> Option<EditedSources> {
    let mut result = EditedSources {
        sources: Vec::new(),
        edited: HashSet::new(),
        definitions: HashSet::new(),
    };
    let find_name: fn(&str, &str) -> Option<usize> = if renames_field {
        |text, name| text.find(name)
    } else {
        |text, name| text.rfind(name)
    };
    #[expect(clippy::iter_over_hash_type)]
    for (uri, file_edits) in edits {
        let before = current_text(state, uri)?;
        let line_index = LineIndex::new(&before);
        let mut ranges = file_edits
            .iter()
            .map(|edit| {
                let start = line_index.position_to_offset(edit.range.start)?;
                let end = line_index.position_to_offset(edit.range.end)?;
                Some((start, end, edit.new_text.as_str()))
            })
            .collect::<Option<Vec<_>>>()?;
        ranges.sort_by_key(|(start, _, _)| *start);

        let mut after = String::with_capacity(before.len());
        let mut copied = 0;
        for (start, end, new_text) in ranges {
            after.push_str(before.get(copied as usize..start as usize)?);
            let name_index = find_name(new_text, new_name)?;
            let location = Location {
                uri: uri.clone(),
                offset: (after.len() + name_index) as u32,
            };
            let original = Location {
                uri: uri.clone(),
                offset: start,
            };
            result
                .definitions
                .extend(definitions.contains(&original).then(|| location.clone()));
            result.edited.insert(location);
            after.push_str(new_text);
            copied = end;
        }
        after.push_str(before.get(copied as usize..)?);
        result.sources.push((uri.clone(), after));
    }
    Some(result)
}

fn current_text(state: &SharedState, uri: &Url) -> Option<String> {
    if let Some(document) = state.workspace().documents.get(uri) {
        return Some(document.content().to_string());
    }
    fs::read_to_string(uri.to_file_path().ok()?).ok()
}

fn check_errors(
    before: &AnalysisSnapshot,
    after: &AnalysisSnapshot,
    new_name: &str,
) -> Result<(), String> {
    let mut counts: HashMap<Option<&str>, i64> = HashMap::new();
    for error in before
        .analysis
        .errors()
        .iter()
        .filter(|error| error.is_error())
    {
        *counts.entry(error.code_str()).or_default() += 1;
    }
    for error in after
        .analysis
        .errors()
        .iter()
        .filter(|error| error.is_error())
    {
        let count = counts.entry(error.code_str()).or_default();
        *count -= 1;
        if *count < 0 {
            return Err(format!("Renaming to `{new_name}` adds an error: {error}"));
        }
    }
    Ok(())
}

fn check_uses(
    after: &AnalysisSnapshot,
    edited: &EditedSources,
    new_name: &str,
    recorded: &mut HashSet<Location>,
) -> Result<(), String> {
    let location = |span: Span| {
        Some(Location {
            uri: after.source(span.file_id)?.uri.clone(),
            offset: span.byte_offset,
        })
    };
    let line = |span: Span| {
        after.source(span.file_id).map_or(0, |source| {
            source.line_index.offset_to_position(span.byte_offset).line + 1
        })
    };

    #[expect(clippy::iter_over_hash_type)]
    for &file_id in after.files().keys() {
        if after.source(file_id).is_none() {
            continue;
        }
        let mut targets: HashMap<Span, Vec<Span>> = HashMap::new();
        for usage in after.usages().in_file(file_id) {
            targets
                .entry(usage.usage_span)
                .or_default()
                .push(usage.definition_span);
        }
        #[expect(clippy::iter_over_hash_type)]
        for (usage_span, definition_spans) in targets {
            let Some(usage) = location(usage_span) else {
                continue;
            };
            let refers_to_renamed = definition_spans.iter().any(|span| {
                location(*span).is_some_and(|definition| edited.definitions.contains(&definition))
            });
            let is_edited = edited.edited.contains(&usage);
            if is_edited {
                recorded.insert(usage.clone());
            }
            if is_edited
                && !edited.definitions.contains(&usage)
                && !refers_to_renamed
                && let Some(&captor) = definition_spans.first()
            {
                return Err(format!(
                    "Renaming to `{new_name}` makes the use on line {} refer to the `{new_name}` on line {}",
                    line(usage_span),
                    line(captor),
                ));
            }
            if !is_edited && refers_to_renamed && !spells_self(after, usage_span) {
                return Err(format!(
                    "Renaming to `{new_name}` makes the name on line {} refer to the renamed symbol",
                    line(usage_span),
                ));
            }
        }
    }
    Ok(())
}

fn check_all_recorded(
    edited: &EditedSources,
    recorded: &HashSet<Location>,
    new_name: &str,
) -> Result<(), String> {
    let Some(lost) = edited
        .edited
        .iter()
        .find(|location| !edited.definitions.contains(location) && !recorded.contains(location))
    else {
        return Ok(());
    };
    let line = edited
        .sources
        .iter()
        .find(|(uri, _)| *uri == lost.uri)
        .map_or(0, |(_, source)| {
            LineIndex::new(source).offset_to_position(lost.offset).line + 1
        });
    Err(format!(
        "Renaming to `{new_name}` makes the use on line {line} no longer refer to the renamed symbol"
    ))
}

pub(crate) fn is_constant_name(name: &str) -> bool {
    name.starts_with(char::is_uppercase) && is_screaming_snake_case(name)
}

pub(crate) fn names_a_constant(snapshot: &AnalysisSnapshot, definition_span: Span) -> bool {
    let Some(file) = snapshot.files().get(&definition_span.file_id) else {
        return false;
    };
    matches!(
        find_expression_at(&file.items, definition_span.byte_offset),
        Some(Expression::Const { identifier_span, .. }) if *identifier_span == definition_span
    )
}

pub(crate) fn names_a_field(snapshot: &AnalysisSnapshot, definition_span: Span) -> bool {
    let Some(file) = snapshot.files().get(&definition_span.file_id) else {
        return false;
    };
    match find_expression_at(&file.items, definition_span.byte_offset) {
        Some(Expression::Struct { fields, .. }) => fields
            .iter()
            .any(|field| field.name_span == definition_span),
        Some(Expression::Enum { variants, .. }) => variants
            .iter()
            .flat_map(|variant| variant.fields.iter())
            .any(|field| field.name_span == definition_span),
        _ => false,
    }
}

pub(crate) fn prepare_rename(
    state: &SharedState,
    params: TextDocumentPositionParams,
) -> RpcResult<Option<PrepareRenameResponse>> {
    let uri = &params.text_document.uri;
    let position = params.position;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(cursor) = snapshot.position(uri, position) else {
        return Ok(None);
    };
    let Some(symbol) = resolve_symbol(&snapshot, &cursor) else {
        return Ok(None);
    };
    let file = cursor.document.file;
    if let Some(Expression::Identifier { resolution, .. }) =
        find_expression_at(&file.items, symbol.occurrence_span.byte_offset)
        && let Some(name) = resolution.callee_name()
    {
        validation::check_rename_guards(&name.qualified_name())?;
    }
    if symbol.is_import()
        || is_generated_typedef_span(&snapshot, &symbol.reference_definition_span())
    {
        return Ok(None);
    }
    let span = symbol.occurrence_span;
    let Some(mut placeholder) = file
        .source
        .get(span.byte_offset as usize..(span.byte_offset + span.byte_length) as usize)
    else {
        return Ok(None);
    };
    if placeholder == SELF_TYPE_NAME {
        let definition = symbol.reference_definition_span();
        if let Some(name) = snapshot.files().get(&definition.file_id).and_then(|file| {
            file.source
                .get(definition.byte_offset as usize..definition.end() as usize)
        }) {
            placeholder = name;
        }
    }
    Ok(Some(PrepareRenameResponse::RangeWithPlaceholder {
        range: cursor.document.line_index.span_to_range(span),
        placeholder: placeholder.to_string(),
    }))
}

pub(crate) fn rename(
    state: &SharedState,
    params: RenameParams,
) -> RpcResult<Option<WorkspaceEdit>> {
    let uri = &params.text_document_position.text_document.uri;
    let position = params.text_document_position.position;
    let new_name = params.new_name;

    validation::validate_rename(&new_name).map_err(validation::rename_error)?;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(cursor) = snapshot.position(uri, position) else {
        return Ok(None);
    };
    let Some(symbol) = resolve_symbol(&snapshot, &cursor) else {
        return Ok(None);
    };
    let definition_span = symbol.reference_definition_span();
    let renamed_definitions = snapshot.usages().linked_methods(definition_span);
    if symbol.is_import()
        || renamed_definitions
            .iter()
            .any(|span| is_generated_typedef_span(&snapshot, span))
    {
        return Ok(None);
    }
    let mut edits: HashMap<Url, Vec<TextEdit>> = HashMap::new();

    if new_name == SELF_TYPE_NAME {
        return Err(validation::rename_error(format!(
            "'{SELF_TYPE_NAME}' is reserved for the type of an `impl` block"
        )));
    }

    if !is_constant_name(&new_name) && names_a_constant(&snapshot, definition_span) {
        let suggested = to_screaming_snake_case(new_name.trim_start_matches('_'));
        let message = "Constant names must be SCREAMING_SNAKE_CASE and start with a letter";
        return Err(validation::rename_error(if is_constant_name(&suggested) {
            format!("{message}, such as `{suggested}`")
        } else {
            message.to_string()
        }));
    }

    let renames_field = names_a_field(&snapshot, definition_span);
    let new_text = |shorthand_field: Option<&str>| match shorthand_field {
        Some(value) if renames_field => format!("{new_name}: {value}"),
        Some(field) => format!("{field}: {new_name}"),
        None => new_name.clone(),
    };

    for &renamed in &renamed_definitions {
        let Some(definition_source) = snapshot.source(renamed.file_id) else {
            return Ok(None);
        };
        let definition_shorthand_field = snapshot
            .files()
            .get(&renamed.file_id)
            .and_then(|file| shorthand_field_at(&file.items, renamed));
        edits
            .entry(definition_source.uri.clone())
            .or_default()
            .push(TextEdit {
                range: definition_source.line_index.span_to_range(renamed),
                new_text: new_text(definition_shorthand_field),
            });

        for site in reference_locations(state, uri, &snapshot, renamed, Completeness::Required)? {
            if site.spelled_self {
                continue;
            }
            edits.entry(site.location.uri).or_default().push(TextEdit {
                range: site.location.range,
                new_text: new_text(site.shorthand_field.as_deref()),
            });
        }
    }

    if edits.is_empty() {
        return Ok(None);
    }

    #[expect(clippy::iter_over_hash_type)]
    for file_edits in edits.values_mut() {
        file_edits.sort_by_key(|edit| {
            (
                edit.range.start.line,
                edit.range.start.character,
                edit.range.end.line,
                edit.range.end.character,
            )
        });
        file_edits.dedup_by(|left, right| left.range == right.range);
    }

    check_rename(
        state,
        &snapshot,
        &edits,
        &renamed_definitions,
        &new_name,
        renames_field,
    )
    .map_err(validation::rename_error)?;

    Ok(Some(WorkspaceEdit {
        changes: Some(edits),
        ..Default::default()
    }))
}
