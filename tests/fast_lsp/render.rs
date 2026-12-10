use diagnostics::LisetteDiagnostic;
use diagnostics::render::render_to_string;
use lisette_lsp::protocol::{Position, Range};
use syntax::ast::Span;

use crate::lsp_harness::offset_of;

pub struct Mark<'a> {
    pub range: Range,
    pub text: &'a str,
}

fn span_of(source: &str, range: Range) -> Span {
    let start = offset_of(source, range.start);
    let end = offset_of(source, range.end).max(start);
    Span::new(0, start as u32, (end - start) as u32)
}

pub fn frame(title: &str, source: &str, marks: &[Mark<'_>]) -> String {
    let diagnostic = marks
        .iter()
        .fold(LisetteDiagnostic::info(title), |diagnostic, mark| {
            diagnostic.label(&span_of(source, mark.range), mark.text)
        });
    render_to_string(&diagnostic, source, "test.lis", false, usize::MAX / 2)
}

pub fn at(position: Position) -> String {
    format!("{}:{}", position.line + 1, position.character + 1)
}

pub fn cursor_mark(position: Position) -> Mark<'static> {
    Mark {
        range: Range {
            start: position,
            end: position,
        },
        text: "cursor",
    }
}

pub fn assert_rendered(name: &str, rendered: &str) {
    insta::with_settings!({
        prepend_module_to_snapshot => false,
        omit_expression => true,
    }, {
        insta::assert_snapshot!(name, rendered);
    });
}
