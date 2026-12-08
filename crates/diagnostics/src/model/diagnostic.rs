use std::fmt;
use std::iter;
use std::sync::Arc;

use crate::Lint;
use std::cmp::Ordering;
use std::error::Error;
use syntax::ParseError;
use syntax::ast::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) enum Severity {
    Error,
    Warning,
    Advice,
}

#[derive(Clone, Debug)]
pub struct IndexedSource {
    source: Arc<str>,
    line_starts: Arc<[usize]>,
}

impl IndexedSource {
    pub fn new(s: &str) -> Self {
        let line_starts: Vec<usize> = iter::once(0)
            .chain(s.match_indices('\n').map(|(index, _)| index + 1))
            .collect();
        Self {
            source: Arc::from(s),
            line_starts: Arc::from(line_starts),
        }
    }

    pub(crate) fn line_col(&self, offset: usize) -> (usize, usize) {
        let line = self.line_index_of_offset(offset);
        (line + 1, offset - self.line_starts[line] + 1)
    }

    pub(crate) fn text(&self) -> &str {
        &self.source
    }

    pub(crate) fn line_starts(&self) -> &[usize] {
        &self.line_starts
    }

    pub(crate) fn line_index_of_offset(&self, offset: usize) -> usize {
        match self.line_starts.binary_search(&offset) {
            Ok(exact) => exact,
            Err(index) => index.saturating_sub(1),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub(crate) struct Label {
    pub(crate) span: Span,
    pub(crate) text: String,
    pub(crate) primary: bool,
    pub(crate) stacked: Option<String>,
}

const STACK_LABEL_AT: usize = 60;

pub fn stacked_rows(rows: &[(&str, &str)]) -> String {
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0)
        + 1;
    rows.iter()
        .map(|(name, value)| {
            let token = format!("{name}:");
            format!("{token:<width$} `{value}`")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl From<ParseError> for LisetteDiagnostic {
    fn from(err: ParseError) -> Self {
        let mut diagnostic = LisetteDiagnostic::error(&err.message);

        for (span, label) in &err.labels {
            diagnostic = diagnostic.label(span, label);
        }

        if let Some(help) = err.help {
            diagnostic = diagnostic.help(help);
        }

        if !err.code.is_empty() {
            diagnostic = diagnostic.code(err.code);
        }

        if let Some((span, content)) = err.replacement {
            diagnostic = diagnostic.fix(crate::Fix::replace_with(span, content));
        }

        diagnostic
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct LisetteDiagnostic {
    message: String,
    labels: Vec<Label>,
    help: Option<String>,
    severity: Severity,
    code: Option<String>,
    fix: Option<crate::Fix>,
    file_location: Option<String>,
}

impl fmt::Display for LisetteDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for LisetteDiagnostic {}

impl LisetteDiagnostic {
    pub(crate) fn reports_same_as(&self, other: &LisetteDiagnostic) -> bool {
        self.severity == other.severity
            && self.code == other.code
            && self.message == other.message
            && self.labels == other.labels
    }

    pub fn try_map_spans(&self, mut map: impl FnMut(Span) -> Option<Span>) -> Option<Self> {
        let mut diagnostic = self.clone();
        for label in &mut diagnostic.labels {
            label.span = map(label.span)?;
        }
        if let Some(fix) = &mut diagnostic.fix {
            fix.try_map_spans(&mut map)?;
        }
        Some(diagnostic)
    }

    pub fn plain_message(&self) -> &str {
        &self.message
    }

    pub fn plain_label(&self) -> Option<&str> {
        self.labels
            .iter()
            .map(|label| label.text.as_str())
            .find(|text| !text.is_empty())
    }

    pub fn plain_help(&self) -> Option<&str> {
        self.help.as_deref()
    }

    pub fn rendered_help(&self) -> Option<&str> {
        let help = self.help.as_deref()?;
        Some(help.strip_suffix('.').unwrap_or(help))
    }

    fn new(message: impl Into<String>, severity: Severity) -> Self {
        Self {
            message: message.into(),
            labels: Vec::new(),
            help: None,
            severity,
            code: None,
            fix: None,
            file_location: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::new(message, Severity::Error)
    }

    pub fn warn(message: impl Into<String>) -> Self {
        Self::new(message, Severity::Warning)
    }

    pub fn info(message: impl Into<String>) -> Self {
        Self::new(message, Severity::Advice)
    }

    pub fn internal_error(detail: &str, span: Option<&Span>) -> Self {
        let diagnostic = Self::error("Internal compiler error")
            .infer_code("internal_error")
            .help(format!("Lisette has a bug: {detail}. Please report it"));
        match span {
            Some(span) => diagnostic.primary_label(span, "the compiler failed here"),
            None => diagnostic,
        }
    }

    pub fn label(mut self, span: &Span, text: impl Into<String>) -> Self {
        self.push_label(span, text.into(), false);
        self
    }

    pub fn primary_label(mut self, span: &Span, text: impl Into<String>) -> Self {
        self.push_label(span, text.into(), true);
        self
    }

    pub fn leading_label(mut self, span: &Span, text: impl Into<String>) -> Self {
        self.labels.insert(
            0,
            Label {
                span: *span,
                text: text.into(),
                primary: true,
                stacked: None,
            },
        );
        self
    }

    pub fn expected_found_label(self, span: &Span, expected: &str, found: &str) -> Self {
        self.push_expected_found_label(span, expected, found, false)
    }

    pub fn primary_expected_found_label(self, span: &Span, expected: &str, found: &str) -> Self {
        self.push_expected_found_label(span, expected, found, true)
    }

    fn push_expected_found_label(
        mut self,
        span: &Span,
        expected: &str,
        found: &str,
        primary: bool,
    ) -> Self {
        let text = format!("expected `{expected}`, found `{found}`");
        let stacked = (text.chars().count() > STACK_LABEL_AT)
            .then(|| stacked_rows(&[("expected", expected), ("found", found)]));
        self.labels.push(Label {
            span: *span,
            text,
            primary,
            stacked,
        });
        self
    }

    fn push_label(&mut self, span: &Span, text: String, primary: bool) {
        self.labels.push(Label {
            span: *span,
            text,
            primary,
            stacked: None,
        });
    }

    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn fix(mut self, fix: crate::Fix) -> Self {
        assert_eq!(
            self.file_id(),
            Some(fix.file_id()),
            "a fix must edit the file labeled by its diagnostic",
        );
        self.fix = Some(fix);
        self
    }

    pub fn suggested_fix(&self) -> Option<&crate::Fix> {
        self.fix.as_ref()
    }

    pub(crate) fn drop_fix(&mut self) {
        self.fix = None;
    }

    pub(crate) fn parse_code(mut self, code: &str) -> Self {
        self.code = Some(format!("parse.{code}"));
        self
    }

    pub fn resolve_code(mut self, code: &str) -> Self {
        self.code = Some(format!("resolve.{code}"));
        self
    }

    pub fn infer_code(mut self, code: &str) -> Self {
        self.code = Some(format!("infer.{code}"));
        self
    }

    pub(crate) fn lint(mut self, lint: Lint) -> Self {
        debug_assert!(
            matches!(self.severity, Severity::Warning | Severity::Advice),
            "lint requires Warning or Advice severity (got {:?}); \
             use a phase-specific code constructor for errors",
            self.severity,
        );
        self.code = Some(format!("lint.{}", lint.name()));
        self
    }

    pub(crate) fn attribute_code(mut self, code: &str) -> Self {
        self.code = Some(format!("attribute.{code}"));
        self
    }

    pub(crate) fn emit_code(mut self, code: &str) -> Self {
        self.code = Some(format!("emit.{code}"));
        self
    }

    fn code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    pub fn secondary_labels(&self) -> impl Iterator<Item = (Span, &str)> {
        self.labels
            .iter()
            .skip(1)
            .map(|label| (label.span, label.text.as_str()))
    }

    pub fn label_count(&self) -> usize {
        self.labels.len()
    }

    pub(crate) fn labels(&self) -> &[Label] {
        &self.labels
    }

    pub(crate) fn severity(&self) -> Severity {
        self.severity
    }

    pub fn first_label_span(&self) -> Option<(usize, usize)> {
        self.labels.first().map(|label| {
            (
                label.span.byte_offset as usize,
                label.span.byte_length as usize,
            )
        })
    }

    pub fn code_str(&self) -> Option<&str> {
        self.code.as_deref()
    }

    pub(crate) fn has_code(&self, phase: &str, name: &str) -> bool {
        self.code
            .as_deref()
            .and_then(|code| code.strip_prefix(phase))
            .and_then(|code| code.strip_prefix('.'))
            == Some(name)
    }

    pub fn reported_lint(&self) -> Option<Lint> {
        Lint::from_name(self.code.as_deref()?.strip_prefix("lint.")?)
    }

    pub fn primary_offset(&self) -> usize {
        self.labels
            .first()
            .map(|label| label.span.byte_offset as usize)
            .unwrap_or(0)
    }

    pub(crate) fn label_points(&self) -> Vec<(u32, usize)> {
        self.labels
            .iter()
            .map(|label| (label.span.file_id, label.span.byte_offset as usize))
            .collect()
    }

    pub(crate) fn label_spans(&self) -> impl Iterator<Item = Span> + '_ {
        self.labels.iter().map(|label| label.span)
    }

    fn location_label(&self) -> Option<&Label> {
        let file_id = self.file_id()?;
        self.labels
            .iter()
            .filter(|label| label.span.file_id == file_id)
            .find(|label| label.primary)
            .or_else(|| self.labels.first())
    }

    pub fn location_offset(&self) -> Option<usize> {
        self.location_label()
            .map(|label| label.span.byte_offset as usize)
    }

    pub fn file_location(mut self, display_path: impl Into<String>) -> Self {
        self.file_location = Some(display_path.into());
        self
    }

    pub fn display_path(&self) -> Option<&str> {
        self.file_location.as_deref()
    }

    pub fn located_label(&self) -> Option<&str> {
        self.location_label()
            .map(|label| label.text.as_str())
            .filter(|text| !text.is_empty())
            .or_else(|| self.plain_label())
    }

    pub fn file_id(&self) -> Option<u32> {
        self.labels.first().map(|label| label.span.file_id)
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    #[cfg_attr(not(test), expect(dead_code))]
    pub(crate) fn is_warning(&self) -> bool {
        self.severity == Severity::Warning
    }

    pub fn is_info(&self) -> bool {
        self.severity == Severity::Advice
    }

    pub fn dedup_key(&self) -> String {
        let mut key = format!(
            "{:?}\u{1}{}\u{1}{}\u{1}{}",
            self.severity,
            self.code.as_deref().unwrap_or(""),
            self.message,
            self.help.as_deref().unwrap_or(""),
        );
        for label in &self.labels {
            key.push('\u{2}');
            key.push_str(&format!(
                "{}:{}:{}:{}",
                label.span.file_id, label.span.byte_offset, label.span.byte_length, label.text
            ));
        }
        key
    }

    pub fn sort_key(a: &Self, b: &Self) -> Ordering {
        a.file_id()
            .cmp(&b.file_id())
            .then_with(|| a.primary_offset().cmp(&b.primary_offset()))
            .then_with(|| a.code_str().cmp(&b.code_str()))
            .then_with(|| a.plain_message().cmp(b.plain_message()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_constructor_is_advice_severity() {
        let diagnostic = LisetteDiagnostic::info("advisory");
        assert!(diagnostic.is_info());
        assert!(!diagnostic.is_error());
        assert!(!diagnostic.is_warning());
    }

    #[test]
    #[should_panic(expected = "a fix must edit the file labeled by its diagnostic")]
    fn rejects_fix_for_a_different_file() {
        let fix = crate::Fix::new("invalid", crate::Edit::deletion(Span::new(1, 0, 1)));
        let _ = LisetteDiagnostic::error("invalid")
            .label(&Span::new(0, 0, 1), "label")
            .fix(fix);
    }

    #[test]
    fn labels_keep_their_own_file_identity() {
        let diagnostic = LisetteDiagnostic::error("cross-file")
            .primary_label(&Span::new(3, 4, 1), "first")
            .label(&Span::new(7, 8, 1), "second");

        assert_eq!(diagnostic.file_id(), Some(3));
        assert_eq!(diagnostic.label_points(), vec![(3, 4), (7, 8)]);
    }
}
