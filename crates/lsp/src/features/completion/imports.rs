use crate::workspace::packages::Importable;

use rustc_hash::FxHashSet;

use syntax::ast::Expression;
use syntax::attributes::unsupported_go_symbol;
use syntax::imports::FileImport;
use syntax::package_id::{is_go_import, strip_go_prefix};
use syntax::program::File;

use crate::protocol::position::{LineIndex, ranges_overlap};
use crate::protocol::*;
use crate::workspace::snapshot::AnalysisSnapshot;
use syntax::dependency_block;

const UNIMPORTED_SORT_PREFIX: &str = "~";

#[derive(Clone, Copy)]
pub(crate) struct EditTarget {
    pub(crate) insert: Range,
    pub(crate) replace: Range,
    pub(crate) insert_replace_support: bool,
}

pub(crate) fn not_yet_imported<'a>(
    packages: &'a [Importable],
    file: &File,
    snapshot: &AnalysisSnapshot,
) -> Vec<&'a Importable> {
    let imports = file.imports();
    let go_package_names = &snapshot.analysis.emit_input.go_package_names;

    let bound: FxHashSet<String> = imports
        .iter()
        .filter_map(|import| import.effective_alias(go_package_names))
        .collect();
    let imported: FxHashSet<&str> = imports
        .iter()
        .filter_map(|import| strip_go_prefix(&import.name))
        .collect();

    packages
        .iter()
        .filter(|importable| {
            !imported.contains(importable.package.path.as_str())
                && !bound.contains(&importable.name)
        })
        .collect()
}

pub(crate) fn member_completions(
    importable: &Importable,
    file: &File,
    line_index: &LineIndex,
    target: EditTarget,
) -> Vec<CompletionItem> {
    let Some(source) = importable.package.typedef_source() else {
        return Vec::new();
    };
    let edit = ImportSite::new(file, line_index).edit(&importable.package.path);
    let qualifier = format!(" · go:{}", importable.package.path);

    syntax::build_ast(&source, 0)
        .ast
        .iter()
        .filter(|item| unsupported_go_symbol(item).is_none())
        .filter_map(|item| {
            let (name, kind) = public_member(item)?;
            Some(with_import(
                CompletionItem {
                    label: name,
                    kind: Some(kind),
                    detail: Some(signature(item, &source) + &qualifier),
                    ..Default::default()
                },
                &edit,
                target,
            ))
        })
        .collect()
}

pub(crate) fn package_completions(
    packages: &[&Importable],
    file: &File,
    line_index: &LineIndex,
    target: EditTarget,
) -> Vec<CompletionItem> {
    let site = ImportSite::new(file, line_index);
    packages
        .iter()
        .map(|importable| {
            with_import(
                CompletionItem {
                    label: importable.name.clone(),
                    kind: Some(CompletionItemKind::MODULE),
                    detail: Some(format!("go:{}", importable.package.path)),
                    sort_text: Some(format!("{UNIMPORTED_SORT_PREFIX}{}", importable.name)),
                    ..Default::default()
                },
                &site.edit(&importable.package.path),
                target,
            )
        })
        .collect()
}

fn with_import(item: CompletionItem, import: &TextEdit, target: EditTarget) -> CompletionItem {
    if ranges_overlap(import.range, target.replace) {
        let combined = TextEdit {
            range: target.replace,
            new_text: format!("{}{}", import.new_text, item.label),
        };
        return CompletionItem {
            text_edit: serde_json::to_value(combined).ok(),
            ..item
        };
    }

    let text_edit = if target.insert_replace_support {
        serde_json::to_value(InsertReplaceEdit {
            new_text: item.label.clone(),
            insert: target.insert,
            replace: target.replace,
        })
    } else {
        serde_json::to_value(TextEdit {
            range: target.replace,
            new_text: item.label.clone(),
        })
    };

    CompletionItem {
        text_edit: text_edit.ok(),
        additional_text_edits: Some(vec![import.clone()]),
        ..item
    }
}

struct ImportSite<'a> {
    imports: Vec<FileImport>,
    source: &'a str,
    line_index: &'a LineIndex,
}

impl<'a> ImportSite<'a> {
    fn new(file: &'a File, line_index: &'a LineIndex) -> Self {
        Self {
            imports: file.imports(),
            source: &file.source,
            line_index,
        }
    }

    fn edit(&self, path: &str) -> TextEdit {
        let statement = format!("import \"go:{path}\"");

        let mut go_imports = self
            .imports
            .iter()
            .filter(|import| is_go_import(&import.name));

        if let Some(last) = go_imports.clone().next_back() {
            let following = go_imports
                .find(|import| format::import_sort_key(&import.name, import.alias.as_ref()) > path);
            let offset = match following {
                Some(import) => block_start(self.source, import.span.byte_offset, import_comment),
                None => next_line_start(self.source, last.span.byte_offset),
            };
            return self.insertion(offset, &statement, false);
        }

        match self.imports.first() {
            Some(import) => self.insertion(
                block_start(self.source, import.span.byte_offset, import_comment),
                &statement,
                true,
            ),
            None => self.insertion(header_end(self.source), &statement, true),
        }
    }

    fn insertion(&self, offset: u32, statement: &str, blank_line_after: bool) -> TextEdit {
        let (before, after) = self.source.split_at(offset as usize);
        let mut new_text = String::new();
        if !before.is_empty() && !before.ends_with('\n') {
            new_text.push('\n');
        }
        new_text.push_str(statement);
        new_text.push('\n');
        if blank_line_after && !after.trim().is_empty() {
            new_text.push('\n');
        }

        let position = self.line_index.offset_to_position(offset);
        TextEdit {
            range: Range {
                start: position,
                end: position,
            },
            new_text,
        }
    }
}

fn header_end(source: &str) -> u32 {
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with("//") && !trimmed.starts_with("#!") {
            return block_start(source, offset as u32, declaration_comment).max(table_end(source));
        }
        offset += line.len();
    }
    offset as u32
}

fn table_end(source: &str) -> u32 {
    dependency_block::scan_dependency_blocks(source, 0)
        .iter()
        .map(|block| block.span.byte_offset + block.span.byte_length)
        .max()
        .unwrap_or(0)
}

fn block_start(source: &str, offset: u32, attached: fn(&str) -> bool) -> u32 {
    let mut start = line_start(source, offset);
    while start > 0 {
        let previous = line_start(source, start - 1);
        let line = source.get(previous as usize..start as usize);
        if !line.is_some_and(|line| attached(line.trim())) {
            break;
        }
        start = previous;
    }
    start
}

fn import_comment(line: &str) -> bool {
    line.starts_with("//") && !line.starts_with("///") && !line.starts_with("//!")
}

fn declaration_comment(line: &str) -> bool {
    line.starts_with("//") && !line.starts_with("//!")
}

fn line_start(source: &str, offset: u32) -> u32 {
    source
        .get(..offset as usize)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |index| index as u32 + 1)
}

fn next_line_start(source: &str, offset: u32) -> u32 {
    source
        .get(offset as usize..)
        .and_then(|after| after.find('\n'))
        .map_or(source.len() as u32, |index| offset + index as u32 + 1)
}

fn public_member(item: &Expression) -> Option<(String, CompletionItemKind)> {
    let (name, visibility, kind) = match item {
        Expression::Function {
            name, visibility, ..
        } => (name, visibility, CompletionItemKind::FUNCTION),
        Expression::Struct {
            name, visibility, ..
        } => (name, visibility, CompletionItemKind::STRUCT),
        Expression::Enum {
            name, visibility, ..
        } => (name, visibility, CompletionItemKind::ENUM),
        Expression::Interface {
            name, visibility, ..
        } => (name, visibility, CompletionItemKind::INTERFACE),
        Expression::TypeAlias {
            name, visibility, ..
        } => (name, visibility, CompletionItemKind::TYPE_PARAMETER),
        Expression::VariableDeclaration {
            name, visibility, ..
        } => (name, visibility, CompletionItemKind::VARIABLE),
        Expression::Const {
            identifier,
            visibility,
            ..
        } => (identifier, visibility, CompletionItemKind::CONSTANT),
        _ => return None,
    };
    visibility.is_public().then(|| (name.to_string(), kind))
}

fn signature(item: &Expression, source: &str) -> String {
    let span = item.get_span();
    let start = span.byte_offset as usize;
    let text = source
        .get(start..start + span.byte_length as usize)
        .unwrap_or_default();
    let text = text.split_once('{').map_or(text, |(head, _)| head);

    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
