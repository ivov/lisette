use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::Arc;

use syntax::ast::Span;
use syntax::types::SELF_TYPE_NAME;

use crate::position::LineIndex;
use crate::protocol::{TextEdit, Url};
use crate::snapshot::AnalysisSnapshot;
use crate::state::SharedState;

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

impl SharedState {
    pub(crate) fn check_rename(
        &self,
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
        let edited = self
            .apply_edits(edits, &definitions, new_name, renames_field)
            .ok_or("Cannot read a file that the rename edits")?;

        let mut keys = Vec::new();
        for (uri, _) in &edited.sources {
            if let Some(key) = self.key_for(uri)
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        let mut recorded = HashSet::new();
        for key in keys {
            let Some(before) = self.analysis_for(&key).ok().or_else(|| {
                let current = self.analyze_with_sources(&key, &[])?.ok()?;
                Some(Arc::new(current))
            }) else {
                continue;
            };
            let Some(after) = self.analyze_with_sources(&key, &edited.sources) else {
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
        &self,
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
        for (uri, file_edits) in edits {
            let before = self.current_text(uri)?;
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
                let name_index = if renames_field {
                    new_text.find(new_name)
                } else {
                    new_text.rfind(new_name)
                }?;
                let location = Location {
                    uri: uri.clone(),
                    offset: (after.len() + name_index) as u32,
                };
                if definitions.contains(&Location {
                    uri: uri.clone(),
                    offset: start,
                }) {
                    result.definitions.insert(location.clone());
                }
                result.edited.insert(location);
                after.push_str(new_text);
                copied = end;
            }
            after.push_str(before.get(copied as usize..)?);
            result.sources.push((uri.clone(), after));
        }
        Some(result)
    }

    fn current_text(&self, uri: &Url) -> Option<String> {
        if let Some(document) = self.workspace().documents.get(uri) {
            return Some(document.content().to_string());
        }
        fs::read_to_string(uri.to_file_path().ok()?).ok()
    }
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
            if is_edited && !edited.definitions.contains(&usage) && !refers_to_renamed {
                let captor = definition_spans[0];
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

pub(crate) fn spells_self(snapshot: &AnalysisSnapshot, span: Span) -> bool {
    snapshot.files().get(&span.file_id).is_some_and(|file| {
        file.source
            .get(span.byte_offset as usize..span.end() as usize)
            == Some(SELF_TYPE_NAME)
    })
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
