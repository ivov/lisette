use crate::ast::Span;
use crate::lex;
use std::ops::Range;

pub const HEADER: &str = "[dependencies.go]";

#[derive(Debug, Clone)]
pub struct DependencyBlock {
    pub text: String,
    line_starts: Vec<u32>,
    pub span: Span,
}

impl DependencyBlock {
    pub fn map_span(&self, range: Range<usize>, file_id: u32) -> Span {
        let Some(line) = self.line_of(range.start) else {
            return self.span;
        };

        let column = (range.start - self.line_offset(line)) as u32;
        let line_end = self.text[range.start..]
            .find('\n')
            .map_or(self.text.len(), |offset| range.start + offset);
        let length = (range.end.min(line_end).saturating_sub(range.start)).max(1) as u32;
        Span::new(file_id, self.line_starts[line] + column, length)
    }

    fn line_of(&self, byte: usize) -> Option<usize> {
        if byte > self.text.len() {
            return None;
        }
        let count = self.text[..byte].bytes().filter(|&b| b == b'\n').count();
        (count < self.line_starts.len()).then_some(count)
    }

    fn line_offset(&self, line: usize) -> usize {
        self.text
            .split_inclusive('\n')
            .take(line)
            .map(str::len)
            .sum()
    }
}

pub fn scan_dependency_blocks(source: &str, file_id: u32) -> Vec<DependencyBlock> {
    let mut blocks = Vec::new();
    let mut offset = prologue_start(source);

    while offset < source.len() {
        let line = line_at(source, offset);
        let trimmed = line.trim_end_matches(['\r', '\n']);

        if trimmed.trim().is_empty() {
            offset += line.len();
            continue;
        }
        if trimmed.starts_with("//!") {
            offset += line.len();
            continue;
        }
        if !trimmed.starts_with("//") {
            break;
        }
        match comment_content(trimmed).map(str::trim) {
            Some(HEADER) => {
                let block = take_block(source, offset, file_id);
                offset = block.span.byte_offset as usize + block.span.byte_length as usize;
                blocks.push(block);
            }
            _ => offset += line.len(),
        }
    }
    blocks
}

fn comment_content(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("//")?;
    if rest.starts_with("!") {
        return None;
    }
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

fn take_block(source: &str, start: usize, file_id: u32) -> DependencyBlock {
    let mut text = String::new();
    let mut line_starts = Vec::new();
    let mut offset = start;

    while offset < source.len() {
        let line = line_at(source, offset);
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let Some(content) = comment_content(trimmed) else {
            break;
        };

        let prefix = trimmed.len() - content.len();
        line_starts.push((offset + prefix) as u32);
        text.push_str(content);
        text.push('\n');
        offset += line.len();
    }

    DependencyBlock {
        text,
        line_starts,
        span: Span::new(file_id, start as u32, (offset - start) as u32),
    }
}

fn line_at(source: &str, offset: usize) -> &str {
    let rest = &source[offset..];
    match rest.find('\n') {
        Some(end) => &rest[..end + 1],
        None => rest,
    }
}

pub fn insertion_point(source: &str) -> usize {
    let mut offset = prologue_start(source);
    offset += line_break_len(&source[offset..]);
    if offset > 0 {
        offset += line_break_len(&source[offset..]);
    }
    while source[offset..].starts_with("//!") {
        offset += line_at(source, offset).len();
    }
    offset
}

fn line_break_len(rest: &str) -> usize {
    if rest.starts_with("\r\n") {
        2
    } else {
        usize::from(rest.starts_with('\n'))
    }
}

fn prologue_start(source: &str) -> usize {
    let bom = lex::bom_len(source);
    bom + lex::shebang_len(&source[bom..]).unwrap_or(0)
}
