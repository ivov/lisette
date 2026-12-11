#![expect(clippy::print_stderr)]

use std::borrow::Cow;
use std::time::Duration;

use rustc_hash::FxHashMap;

use crate::LisetteDiagnostic;
mod graphical;

use crate::model::diagnostic::{IndexedSource, Severity};
use graphical::{FrameLabel, FrameReport, FrameSource, FrameTheme};
use owo_colors::{OwoColorize, Style};
use std::env;
use std::io::{self, IsTerminal};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Graphical,
    Unix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Errors,
    Warnings,
}

impl Filter {
    fn show_errors(&self) -> bool {
        matches!(self, Self::All | Self::Errors)
    }

    fn show_warnings(&self) -> bool {
        matches!(self, Self::All | Self::Warnings)
    }

    fn show_info(&self) -> bool {
        matches!(self, Self::All)
    }
}

fn use_color() -> bool {
    env::var("NO_COLOR").is_err() && io::stderr().is_terminal()
}

fn format_time(elapsed: Duration) -> String {
    if elapsed.as_secs() >= 1 {
        format!("{:.2}s", elapsed.as_secs_f64())
    } else if elapsed.as_millis() > 0 {
        format!("{}ms", elapsed.as_millis())
    } else {
        format!("{}μs", elapsed.as_micros())
    }
}

pub fn print_summary(
    file_count: usize,
    elapsed: Duration,
    errors: usize,
    warnings: usize,
    info: usize,
) {
    let time_string = format_time(elapsed);
    let use_color = use_color();
    let time_display = if use_color {
        format!("({})", time_string).dimmed().to_string()
    } else {
        format!("({})", time_string)
    };
    let files_str = if file_count == 1 {
        "1 file"
    } else {
        &format!("{} files", file_count)
    };

    if errors == 0 && warnings == 0 && info == 0 {
        let (mark, message) = if use_color {
            (
                "✓".green().to_string(),
                "All checks passed".green().to_string(),
            )
        } else {
            ("✓".to_string(), "All checks passed".to_string())
        };
        eprintln!("  {} {} · {} {}", mark, message, files_str, time_display);
    } else {
        let parts: Vec<String> = [
            summary_count(errors, "error", "errors", use_color.then_some(red)),
            summary_count(warnings, "warning", "warnings", use_color.then_some(yellow)),
            summary_count(info, "advisory", "advisories", use_color.then_some(blue)),
        ]
        .into_iter()
        .flatten()
        .collect();
        eprintln!("  {} · {} {}", parts.join(" · "), files_str, time_display);
    }
}

fn red(text: String) -> String {
    text.red().to_string()
}

fn yellow(text: String) -> String {
    text.yellow().to_string()
}

fn blue(text: String) -> String {
    text.blue().to_string()
}

fn summary_count(
    count: usize,
    singular: &str,
    plural: &str,
    paint: Option<fn(String) -> String>,
) -> Option<String> {
    let text = match count {
        0 => return None,
        1 => format!("1 {singular}"),
        _ => format!("{count} {plural}"),
    };
    Some(match paint {
        Some(paint) => paint(text),
        None => text,
    })
}

fn frame_theme(diagnostic: &LisetteDiagnostic, use_color: bool) -> FrameTheme {
    let icon = if diagnostic.is_error() {
        "✕"
    } else if diagnostic.is_info() {
        "●"
    } else {
        "▲"
    };
    if !use_color {
        return FrameTheme {
            icon,
            severity: Style::new(),
            highlight: Style::new(),
            line_number: Style::new(),
            location: Style::new(),
            help: Style::new(),
        };
    }
    let severity = if diagnostic.is_error() {
        Style::new().red()
    } else if diagnostic.is_info() {
        Style::new().blue()
    } else {
        Style::new().yellow()
    };
    FrameTheme {
        icon,
        severity,
        highlight: severity,
        line_number: Style::new().dimmed(),
        location: Style::new(),
        help: Style::new().dimmed(),
    }
}

fn format_with_backticks<F>(text: &str, use_color: bool, base_style: F) -> String
where
    F: Fn(&str) -> String,
{
    if !use_color {
        return text.to_string();
    }

    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('`') {
        if !before.is_empty() {
            result.push_str(&base_style(before));
        }
        let Some((quoted, tail)) = after.split_once('`') else {
            result.push_str(&base_style(&rest[before.len()..]));
            return result;
        };
        result.push_str(&format!("{}", quoted.bright_magenta()));
        rest = tail;
    }
    if !rest.is_empty() {
        result.push_str(&base_style(rest));
    }
    result
}

fn style_help(text: &str, use_color: bool) -> String {
    if use_color {
        format_with_backticks(text, true, |s| format!("{}", s.dimmed()))
    } else {
        text.to_string()
    }
}

fn style_code(code: &str, prefix: &str, use_color: bool) -> String {
    if use_color {
        format!(
            "{}{}",
            format!("{}code: ", prefix).dimmed(),
            format!("[{}]", code).dimmed()
        )
    } else {
        format!("{}code: [{}]", prefix, code)
    }
}

fn styled_message(diagnostic: &LisetteDiagnostic, use_color: bool) -> String {
    if !use_color {
        return diagnostic.plain_message().to_string();
    }
    match diagnostic.severity() {
        Severity::Error => format_with_backticks(diagnostic.plain_message(), true, |s| {
            format!("{}", s.red().bold())
        }),
        Severity::Warning => format_with_backticks(diagnostic.plain_message(), true, |s| {
            format!("{}", s.yellow().bold())
        }),
        Severity::Advice => format_with_backticks(diagnostic.plain_message(), true, |s| {
            format!("{}", s.blue().bold())
        }),
    }
}

fn styled_help_parts(
    diagnostic: &LisetteDiagnostic,
    use_color: bool,
) -> (Option<String>, Option<String>) {
    let combined = diagnostic
        .rendered_help()
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    let code = diagnostic.code_str();

    match (combined, code) {
        (None, None) => (None, None),
        (None, Some(code)) => (None, Some(style_code(code, "", use_color))),
        (Some(text), None) => (Some(style_help(&text, use_color)), None),
        (Some(text), Some(code)) if text.contains('\n') => (
            Some(style_help(&text, use_color)),
            Some(style_code(code, "", use_color)),
        ),
        (Some(text), Some(code)) => (
            Some(format!(
                "{}{}",
                style_help(&text, use_color),
                style_code(code, " · ", use_color)
            )),
            None,
        ),
    }
}

pub(crate) fn label_file_ids(diagnostic: &LisetteDiagnostic) -> Vec<u32> {
    let mut file_ids: Vec<u32> = Vec::new();
    for label in diagnostic.labels() {
        if !file_ids.contains(&label.span.file_id) {
            file_ids.push(label.span.file_id);
        }
    }
    file_ids
}

fn frame_labels(diagnostic: &LisetteDiagnostic, file_id: u32, use_color: bool) -> Vec<FrameLabel> {
    diagnostic
        .labels()
        .iter()
        .filter(|label| label.span.file_id == file_id)
        .map(|label| {
            let text = label.stacked.as_ref().unwrap_or(&label.text);
            let formatted = if use_color {
                let style = |s: &str| match diagnostic.severity() {
                    Severity::Error => format!("{}", s.red()),
                    Severity::Warning => format!("{}", s.yellow()),
                    Severity::Advice => format!("{}", s.blue()),
                };
                format_with_backticks(text, true, style)
            } else {
                text.clone()
            };
            FrameLabel::new(
                label.span.byte_offset as usize,
                label.span.byte_length as usize,
                formatted,
                label.primary,
            )
        })
        .collect()
}

fn severity_word(diagnostic: &LisetteDiagnostic) -> &'static str {
    match diagnostic.severity() {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Advice => "info",
    }
}

pub fn render_with_sources<F: Fn(u32) -> Option<(String, String)>>(
    diagnostic: &LisetteDiagnostic,
    sources: &mut SourceCache<F>,
    use_color: bool,
    context_lines: usize,
) -> String {
    let frames: Vec<FrameSource> = label_file_ids(diagnostic)
        .into_iter()
        .filter_map(|file_id| {
            let (source, filename) = sources.get(Some(file_id))?;
            Some(FrameSource {
                source,
                filename,
                labels: frame_labels(diagnostic, file_id, use_color),
            })
        })
        .collect();

    let (help, code) = styled_help_parts(diagnostic, use_color);
    let mut output = String::new();
    let _ = graphical::render_report(
        &mut output,
        &FrameReport {
            message: &styled_message(diagnostic, use_color),
            sources: &frames,
            help: help.as_deref(),
            code: code.as_deref(),
        },
        &frame_theme(diagnostic, use_color),
        context_lines,
    );
    output
}

pub fn render_to_string(
    diagnostic: &LisetteDiagnostic,
    source: &str,
    filename: &str,
    use_color: bool,
    context_lines: usize,
) -> String {
    let anchor = diagnostic.file_id();
    let mut sources = SourceCache::new(|file_id| {
        (Some(file_id) == anchor).then(|| (source.to_string(), filename.to_string()))
    });
    render_with_sources(diagnostic, &mut sources, use_color, context_lines)
}

fn render_group<F: Fn(u32) -> Option<(String, String)>>(
    diagnostics: &[&LisetteDiagnostic],
    use_color: bool,
    sources: &mut SourceCache<F>,
) {
    for diagnostic in diagnostics {
        eprintln!("{}", render_with_sources(diagnostic, sources, use_color, 1));
    }
}

pub struct Counts {
    pub files: usize,
    pub errors: usize,
    pub warnings: usize,
    pub info: usize,
}

pub struct SourceCache<F> {
    get_source: F,
    cache: FxHashMap<u32, Option<(IndexedSource, String)>>,
}

impl<F: Fn(u32) -> Option<(String, String)>> SourceCache<F> {
    pub fn new(get_source: F) -> Self {
        Self {
            get_source,
            cache: FxHashMap::default(),
        }
    }

    fn get(&mut self, file_id: Option<u32>) -> Option<(IndexedSource, String)> {
        let file_id = file_id?;
        let get_source = &self.get_source;
        let entry = self.cache.entry(file_id).or_insert_with(|| {
            get_source(file_id).map(|(source, name)| (IndexedSource::new(&source), name))
        });
        entry.clone()
    }
}

fn partition_diagnostics<'a>(
    diagnostics: &'a [LisetteDiagnostic],
    filter: &Filter,
) -> DiagnosticGroups<'a> {
    let mut groups = DiagnosticGroups::default();

    for diagnostic in diagnostics {
        if diagnostic.is_error() {
            if filter.show_errors() {
                groups.errors.push(diagnostic);
            }
        } else if diagnostic.is_info() {
            if filter.show_info() {
                groups.info.push(diagnostic);
            }
        } else if filter.show_warnings() {
            groups.warnings.push(diagnostic);
        }
    }

    groups
}

#[derive(Default)]
struct DiagnosticGroups<'a> {
    errors: Vec<&'a LisetteDiagnostic>,
    warnings: Vec<&'a LisetteDiagnostic>,
    info: Vec<&'a LisetteDiagnostic>,
}

impl DiagnosticGroups<'_> {
    fn is_empty(&self) -> bool {
        self.errors.is_empty() && self.warnings.is_empty() && self.info.is_empty()
    }

    fn counts(&self, file_count: usize) -> Counts {
        Counts {
            files: file_count.max(1),
            errors: self.errors.len(),
            warnings: self.warnings.len(),
            info: self.info.len(),
        }
    }
}

pub fn render_all(
    diagnostics: &[LisetteDiagnostic],
    mut sources: SourceCache<impl Fn(u32) -> Option<(String, String)>>,
    file_count: usize,
    filter: &Filter,
) -> Counts {
    let groups = partition_diagnostics(diagnostics, filter);

    if !groups.is_empty() {
        eprintln!();
    }

    let use_color = use_color();

    render_group(&groups.errors, use_color, &mut sources);
    render_group(&groups.warnings, use_color, &mut sources);
    render_group(&groups.info, use_color, &mut sources);

    groups.counts(file_count)
}

fn breaks_line(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\u{b}' | '\u{c}')
}

fn flatten_to_one_line(text: &str) -> Cow<'_, str> {
    if !text.contains(breaks_line) {
        return Cow::Borrowed(text);
    }

    let mut flattened = String::with_capacity(text.len());
    let mut chars = text.char_indices().peekable();
    while let Some((start, character)) = chars.next() {
        if !character.is_whitespace() {
            flattened.push(character);
            continue;
        }

        let mut end = start + character.len_utf8();
        while let Some(&(index, next)) = chars.peek() {
            if !next.is_whitespace() {
                break;
            }
            end = index + next.len_utf8();
            chars.next();
        }

        let run = &text[start..end];
        if run.contains(breaks_line) {
            flattened.push(' ');
        } else {
            flattened.push_str(run);
        }
    }

    Cow::Owned(flattened.trim().to_string())
}

pub fn unix_line(diagnostic: &LisetteDiagnostic, source: Option<(&IndexedSource, &str)>) -> String {
    let mut line = String::new();
    if let Some((source, filename)) = source
        && let Some(offset) = diagnostic.location_offset()
    {
        let (lineno, column) = source.line_col(offset);
        line.push_str(&format!(
            "{}:{}:{}: ",
            flatten_to_one_line(filename),
            lineno,
            column
        ));
    } else if let Some(path) = diagnostic.display_path() {
        line.push_str(&format!("{}:1:1: ", flatten_to_one_line(path)));
    }

    line.push_str(severity_word(diagnostic));
    line.push_str(": ");
    line.push_str(&flatten_to_one_line(diagnostic.plain_message()));

    if let Some(label) = diagnostic.located_label() {
        line.push_str(": ");
        line.push_str(&flatten_to_one_line(label));
    }

    if let Some(help) = diagnostic.rendered_help() {
        line.push_str(" · ");
        line.push_str(&flatten_to_one_line(help));
    }

    if let Some(code) = diagnostic.code_str() {
        line.push_str(&format!(" [{}]", code));
    }
    if diagnostic.suggested_fix().is_some() {
        line.push_str(" [autofixable]");
    }

    line
}

pub fn render_unix(
    diagnostics: &[LisetteDiagnostic],
    mut sources: SourceCache<impl Fn(u32) -> Option<(String, String)>>,
    file_count: usize,
    filter: &Filter,
) -> (String, Counts) {
    let groups = partition_diagnostics(diagnostics, filter);

    let mut output = String::new();
    for diagnostic in groups
        .errors
        .iter()
        .chain(&groups.warnings)
        .chain(&groups.info)
    {
        let source = sources.get(diagnostic.file_id());
        let source = source.as_ref().map(|(text, name)| (text, name.as_str()));
        output.push_str(&unix_line(diagnostic, source));
        output.push('\n');
    }

    let counts = groups.counts(file_count);
    (output, counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntax::ast::Span;

    const ENTRY_SOURCE: &str = "fn main() {\n  let x = 1;\n  let y = 2;\n}\n";

    fn show_all() -> Filter {
        Filter::All
    }

    fn entry_only(file_id: u32) -> Option<(String, String)> {
        (file_id == 0).then(|| (ENTRY_SOURCE.to_string(), "src/main.lis".to_string()))
    }

    fn points_into(file_id: u32) -> LisetteDiagnostic {
        LisetteDiagnostic::error("Points into another file")
            .primary_label(&Span::new(file_id, 32, 6), "over here")
    }

    fn graphical_output(diagnostic: &LisetteDiagnostic) -> String {
        let mut sources = SourceCache::new(entry_only);
        render_with_sources(diagnostic, &mut sources, false, 1)
    }

    #[test]
    fn each_severity_lands_in_its_own_bucket() {
        let diagnostics = vec![
            LisetteDiagnostic::error("e"),
            LisetteDiagnostic::warn("w"),
            LisetteDiagnostic::info("i"),
        ];
        let groups = partition_diagnostics(&diagnostics, &show_all());
        assert_eq!(
            (
                groups.errors.len(),
                groups.warnings.len(),
                groups.info.len()
            ),
            (1, 1, 1)
        );
    }

    #[test]
    fn info_hidden_under_errors_only() {
        let diagnostics = vec![LisetteDiagnostic::info("i")];
        let filter = Filter::Errors;
        let groups = partition_diagnostics(&diagnostics, &filter);
        assert!(groups.info.is_empty());
    }

    #[test]
    fn info_hidden_under_warnings_only() {
        let diagnostics = vec![LisetteDiagnostic::info("i")];
        let filter = Filter::Warnings;
        let groups = partition_diagnostics(&diagnostics, &filter);
        assert!(groups.info.is_empty());
    }

    fn hundred_line_source() -> String {
        let mut source = String::new();
        for i in 1..=100 {
            source.push_str(&format!("line number {}\n", i));
        }
        source
    }

    fn line_offset(source: &str, line: usize) -> u32 {
        source
            .lines()
            .take(line - 1)
            .map(|line| line.len() as u32 + 1)
            .sum()
    }

    #[test]
    fn distant_labels_render_separate_frames() {
        let source = hundred_line_source();
        let diagnostic = LisetteDiagnostic::warn("Two places")
            .primary_label(&Span::new(0, line_offset(&source, 50), 4), "first")
            .label(&Span::new(0, line_offset(&source, 80), 4), "second");
        let output = render_to_string(&diagnostic, &source, "src/main.lis", false, 1);
        assert_eq!(output.matches("╭─[").count(), 2);
        assert!(!output.contains("line number 65"));
    }

    #[test]
    fn touching_labels_share_one_frame() {
        let source = hundred_line_source();
        let diagnostic = LisetteDiagnostic::warn("Two neighbors")
            .primary_label(&Span::new(0, line_offset(&source, 50), 4), "first")
            .label(&Span::new(0, line_offset(&source, 52), 4), "second");
        let output = render_to_string(&diagnostic, &source, "src/main.lis", false, 1);
        assert_eq!(output.matches("╭─[").count(), 1);
        assert!(output.contains("first"));
        assert!(output.contains("second"));
    }

    #[test]
    fn unix_omits_the_location_of_an_unresolved_file() {
        let (output, _) = render_unix(
            &[points_into(7)],
            SourceCache::new(entry_only),
            1,
            &show_all(),
        );
        assert_eq!(output, "error: Points into another file: over here\n");
    }

    #[test]
    fn unix_locates_a_resolved_file() {
        let (output, _) = render_unix(
            &[points_into(0)],
            SourceCache::new(entry_only),
            1,
            &show_all(),
        );
        assert_eq!(
            output,
            "src/main.lis:3:8: error: Points into another file: over here\n"
        );
    }

    #[test]
    fn graphical_omits_the_source_frame_of_an_unresolved_file() {
        let output = graphical_output(&points_into(7));
        assert!(output.contains("Points into another file"));
        assert!(!output.contains("src/main.lis"));
        assert!(!output.contains("let y = 2"));
    }

    #[test]
    fn graphical_draws_the_source_frame_of_a_resolved_file() {
        let output = graphical_output(&points_into(0));
        assert!(output.contains("src/main.lis"));
        assert!(output.contains("let y = 2"));
    }

    #[test]
    fn unix_counts_and_labels_info_separately() {
        let diagnostics = vec![LisetteDiagnostic::info("advisory")];
        let (output, counts) =
            render_unix(&diagnostics, SourceCache::new(|_| None), 1, &show_all());
        assert_eq!(counts.errors, 0);
        assert_eq!(counts.warnings, 0);
        assert_eq!(counts.info, 1);
        assert!(output.contains("info: advisory"));
    }

    #[test]
    fn expected_found_label_stacks_only_when_long() {
        let span = Span::new(0, 0, 1);
        let short = LisetteDiagnostic::error("short").expected_found_label(&span, "int", "string");
        let long = LisetteDiagnostic::error("long").expected_found_label(
            &span,
            "(mut Slice<int>, mut Slice<int>)",
            "(Slice<int>, Slice<int>)",
        );

        let frame = |text: &str| vec![FrameLabel::new(0, 1, text.to_string(), false)];
        assert!(frame_labels(&short, 0, false) == frame("expected `int`, found `string`"));
        assert!(
            frame_labels(&long, 0, false)
                == frame(
                    "expected: `(mut Slice<int>, mut Slice<int>)`\nfound:    `(Slice<int>, Slice<int>)`"
                )
        );
    }

    #[test]
    fn frames_follow_the_files_of_the_labels() {
        let diagnostic = LisetteDiagnostic::error("cross-file")
            .primary_label(&Span::new(3, 4, 1), "first")
            .label(&Span::new(7, 8, 1), "second");

        assert_eq!(label_file_ids(&diagnostic), vec![3, 7]);
        assert_eq!(frame_labels(&diagnostic, 3, false).len(), 1);
        assert_eq!(frame_labels(&diagnostic, 7, false).len(), 1);
    }

    #[test]
    fn advice_severity_renders_as_info() {
        assert_eq!(severity_word(&LisetteDiagnostic::info("advisory")), "info");
    }
}
