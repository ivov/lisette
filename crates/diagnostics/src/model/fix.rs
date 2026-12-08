use std::iter;
use std::ops::Range;

use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::lex::{sorted_comment_texts, top_level_token_ranges};

use crate::LisetteDiagnostic;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Edit {
    span: Span,
    content: Box<str>,
}

impl Edit {
    pub fn replacement(span: Span, content: impl Into<Box<str>>) -> Self {
        Self {
            span,
            content: content.into(),
        }
    }

    pub fn deletion(span: Span) -> Self {
        Self {
            span,
            content: Box::from(""),
        }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn content(&self) -> &str {
        &self.content
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Fix {
    message: String,
    first: Edit,
    rest: Box<[Edit]>,
}

impl Fix {
    pub(crate) fn try_map_spans(
        &mut self,
        map: &mut impl FnMut(Span) -> Option<Span>,
    ) -> Option<()> {
        self.first.span = map(self.first.span)?;
        for edit in &mut self.rest {
            edit.span = map(edit.span)?;
        }
        Some(())
    }

    pub fn new(message: impl Into<String>, edit: Edit) -> Self {
        Self {
            message: message.into(),
            first: edit,
            rest: Box::default(),
        }
    }

    pub fn replace_with(span: Span, replacement: impl Into<Box<str>>) -> Self {
        let replacement = replacement.into();
        Self::new(
            format!("Replace with `{replacement}`"),
            Edit::replacement(span, replacement),
        )
    }

    pub fn multi(message: impl Into<String>, first: Edit, rest: Vec<Edit>) -> Self {
        assert!(
            rest.iter()
                .all(|edit| edit.span.file_id == first.span.file_id),
            "one fix cannot edit multiple files",
        );
        Self {
            message: message.into(),
            first,
            rest: rest.into_boxed_slice(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn edits(&self) -> impl Iterator<Item = &Edit> + Clone {
        iter::once(&self.first).chain(self.rest.iter())
    }

    pub(crate) fn file_id(&self) -> u32 {
        self.first.span.file_id
    }

    fn changes_comments(&self, source: &str, multiline_ranges: &[Range<usize>]) -> bool {
        let mut edits: Vec<&Edit> = self.edits().collect();
        edits.sort_by_key(|edit| edit.span.byte_offset);
        let Some(window) = edit_window(source, &edits, multiline_ranges) else {
            return true;
        };

        let mut changed = String::with_capacity(window.len());
        let mut cursor = window.start;
        for edit in edits {
            let start = edit.span.byte_offset as usize;
            let Some(kept) = source.get(cursor..start) else {
                return true;
            };
            changed.push_str(kept);
            changed.push_str(&edit.content);
            cursor = edit.span.end() as usize;
        }
        let Some(rest) = source.get(cursor..window.end) else {
            return true;
        };
        changed.push_str(rest);

        match (
            sorted_comment_texts(&source[window]),
            sorted_comment_texts(&changed),
        ) {
            (Some(before), Some(after)) => before != after,
            _ => true,
        }
    }

    fn earliest_offset(&self) -> u32 {
        self.rest
            .iter()
            .fold(self.first.span.byte_offset, |offset, edit| {
                offset.min(edit.span.byte_offset)
            })
    }
}

#[derive(Debug)]
pub struct FixApplicationOutcome {
    pub source: String,
    pub applied: usize,
}

pub fn apply_fixes(source: &str, mut fixes: Vec<&Fix>) -> FixApplicationOutcome {
    fixes.sort_by_key(|fix| fix.earliest_offset());

    let mut accepted: Vec<&Edit> = Vec::new();
    let mut applied = 0;

    for fix in fixes {
        let internally_clear = fix.edits().enumerate().all(|(i, a)| {
            fix.edits()
                .skip(i + 1)
                .all(|b| !spans_share_byte(a.span(), b.span()))
        });
        let clear_of_accepted = fix.edits().all(|edit| {
            accepted
                .iter()
                .all(|other| !spans_overlap(edit.span(), other.span()))
        });
        if internally_clear && clear_of_accepted {
            accepted.extend(fix.edits());
            applied += 1;
        }
    }

    accepted.sort_by_key(|edit| edit.span().byte_offset);
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0usize;
    for edit in accepted {
        let start = edit.span().byte_offset as usize;
        out.push_str(&source[cursor..start]);
        out.push_str(edit.content());
        cursor = edit.span().end() as usize;
    }
    out.push_str(&source[cursor..]);
    FixApplicationOutcome {
        source: out,
        applied,
    }
}

pub fn drop_fixes_that_change_comments<'a>(
    diagnostics: &mut [LisetteDiagnostic],
    source_of: impl Fn(u32) -> Option<&'a str>,
) {
    let mut multiline_ranges_by_file: FxHashMap<u32, Vec<Range<usize>>> = FxHashMap::default();
    for diagnostic in diagnostics {
        let Some(fix) = diagnostic.suggested_fix() else {
            continue;
        };
        let file_id = fix.file_id();
        let Some(source) = source_of(file_id) else {
            continue;
        };
        let multiline_ranges = multiline_ranges_by_file
            .entry(file_id)
            .or_insert_with(|| multiline_top_level_ranges(source));
        if fix.changes_comments(source, multiline_ranges) {
            diagnostic.drop_fix();
        }
    }
}

fn multiline_top_level_ranges(source: &str) -> Vec<Range<usize>> {
    top_level_token_ranges(source)
        .into_iter()
        .filter(|range| {
            source
                .get(range.clone())
                .is_some_and(|text| text.contains('\n'))
        })
        .collect()
}

fn edit_window(
    source: &str,
    edits: &[&Edit],
    multiline_ranges: &[Range<usize>],
) -> Option<Range<usize>> {
    let first = edits.first()?.span.byte_offset as usize;
    let last = edits.iter().map(|edit| edit.span.end() as usize).max()?;
    let mut start = source
        .get(..first)?
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let mut end = source
        .get(last..)?
        .find('\n')
        .map_or(source.len(), |index| last + index);
    if let Some(range) = range_around(multiline_ranges, start) {
        start = range.start;
    }
    if let Some(range) = range_around(multiline_ranges, end) {
        end = range.end;
    }
    Some(start..end)
}

fn range_around(ranges: &[Range<usize>], offset: usize) -> Option<&Range<usize>> {
    let index = ranges.partition_point(|range| range.end <= offset);
    ranges.get(index).filter(|range| range.start < offset)
}

fn spans_overlap(a: Span, b: Span) -> bool {
    a.byte_offset <= b.end() && b.byte_offset <= a.end()
}
fn spans_share_byte(a: Span, b: Span) -> bool {
    a.byte_offset < b.end() && b.byte_offset < a.end()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(offset: u32, len: u32) -> Span {
        Span::new(0, offset, len)
    }

    #[test]
    fn applies_single_replacement() {
        let fix = Fix::new("x", Edit::replacement(span(0, 5), "y"));
        let applied = apply_fixes("hello world", vec![&fix]);
        assert_eq!(applied.source, "y world");
        assert_eq!(applied.applied, 1);
    }

    #[test]
    fn applies_deletion() {
        let fix = Fix::new("drop", Edit::deletion(span(5, 6)));
        let applied = apply_fixes("hello world!", vec![&fix]);
        assert_eq!(applied.source, "hello!");
    }

    #[test]
    fn applies_non_overlapping_fixes_left_to_right() {
        let a = Fix::new("a", Edit::replacement(span(0, 1), "A"));
        let b = Fix::new("b", Edit::replacement(span(2, 1), "C"));
        let applied = apply_fixes("abc", vec![&b, &a]);
        assert_eq!(applied.source, "AbC");
        assert_eq!(applied.applied, 2);
    }

    #[test]
    fn skips_overlapping_fix() {
        let a = Fix::new("a", Edit::replacement(span(0, 3), "X"));
        let b = Fix::new("b", Edit::replacement(span(2, 3), "Y"));
        let applied = apply_fixes("abcdef", vec![&a, &b]);
        assert_eq!(applied.source, "Xdef");
        assert_eq!(applied.applied, 1);
    }

    #[test]
    fn treats_boundary_adjacent_as_overlap() {
        let a = Fix::new("a", Edit::replacement(span(0, 2), "X"));
        let b = Fix::new("b", Edit::replacement(span(2, 2), "Y"));
        let applied = apply_fixes("abcd", vec![&a, &b]);
        assert_eq!(applied.source, "Xcd");
        assert_eq!(applied.applied, 1);
    }

    #[test]
    fn applies_all_edits_of_a_multi_edit_fix() {
        let fix = Fix::multi(
            "m",
            Edit::replacement(span(0, 1), "A"),
            vec![Edit::replacement(span(4, 1), "E")],
        );
        let applied = apply_fixes("abcde", vec![&fix]);
        assert_eq!(applied.source, "AbcdE");
        assert_eq!(applied.applied, 1);
    }

    #[test]
    fn applies_adjacent_edits_within_one_fix() {
        let fix = Fix::multi(
            "m",
            Edit::replacement(span(0, 1), "X"),
            vec![Edit::deletion(span(1, 2))],
        );
        let applied = apply_fixes("abcd", vec![&fix]);
        assert_eq!(applied.source, "Xd");
        assert_eq!(applied.applied, 1);
    }

    #[test]
    fn skips_whole_multi_edit_fix_when_one_edit_conflicts() {
        let blocker = Fix::new("b", Edit::replacement(span(0, 1), "Z"));
        let multi = Fix::multi(
            "m",
            Edit::replacement(span(0, 1), "A"),
            vec![Edit::replacement(span(4, 1), "E")],
        );
        let applied = apply_fixes("abcde", vec![&blocker, &multi]);
        assert_eq!(applied.source, "Zbcde");
        assert_eq!(applied.applied, 1);
    }

    #[test]
    fn malformed_fix_output_is_caught_by_reparse() {
        let fix = Fix::new("bad", Edit::replacement(span(0, 1), "((("));
        let applied = apply_fixes("x", vec![&fix]);
        assert_eq!(applied.source, "(((");
        assert!(
            !syntax::build_ast(&applied.source, 0).errors.is_empty(),
            "the CLI write-gate relies on build_ast rejecting malformed fix output"
        );
    }

    #[test]
    #[should_panic(expected = "one fix cannot edit multiple files")]
    fn rejects_edits_in_different_files() {
        let _ = Fix::multi(
            "invalid",
            Edit::deletion(Span::new(0, 0, 1)),
            vec![Edit::deletion(Span::new(1, 0, 1))],
        );
    }
}
