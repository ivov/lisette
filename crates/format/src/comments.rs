use crate::document::{Document, concat, join};
use syntax::ast::Span;
use syntax::lex::{Token, TokenKind};

#[derive(Debug, Clone)]
struct Comment<'a> {
    start: u32,
    content: &'a str,
}

#[derive(Debug, Clone)]
enum LineTrivia<'a> {
    Comment(Comment<'a>),
    BlankLine(u32),
}

impl LineTrivia<'_> {
    fn start(&self) -> u32 {
        match self {
            Self::Comment(comment) => comment.start,
            Self::BlankLine(start) => *start,
        }
    }
}

pub(crate) struct Comments<'a> {
    line_trivia: Vec<LineTrivia<'a>>,
    line_cursor: usize,
    doc_comments: Vec<Comment<'a>>,
    doc_comments_cursor: usize,
    file_comments: Vec<Comment<'a>>,
    shebang: Option<&'a str>,
    source: &'a str,
}

pub(crate) struct TakenComments<'a> {
    pub(crate) document: Option<Document<'a>>,
    pub(crate) has_blank_line: bool,
}

pub(crate) struct SplitComments<'a> {
    pub(crate) trailing: Option<Document<'a>>,
    pub(crate) leading: Option<Document<'a>>,
    pub(crate) has_blank_before_leading: bool,
}

pub(crate) struct LeadingComments<'a> {
    pub(crate) header: Option<Document<'a>>,
    pub(crate) attached: Option<Document<'a>>,
}

impl<'a> SplitComments<'a> {
    pub(crate) fn leading(document: Option<Document<'a>>) -> Self {
        Self {
            trailing: None,
            leading: document,
            has_blank_before_leading: false,
        }
    }
}

impl<'a> Comments<'a> {
    pub(crate) fn from_lexed(tokens: &[Token<'_>], blank_lines: Vec<u32>, source: &'a str) -> Self {
        let mut line_trivia = blank_lines
            .into_iter()
            .map(LineTrivia::BlankLine)
            .collect::<Vec<_>>();
        let mut doc_comments = Vec::new();
        let mut file_comments = Vec::new();
        let mut shebang = None;
        for token in tokens {
            if token.kind == TokenKind::Shebang {
                shebang = source.get(token.byte_offset as usize..token.end_offset() as usize);
                continue;
            }
            let prefix = match token.kind {
                TokenKind::Comment => "//",
                TokenKind::DocComment => "///",
                TokenKind::FileComment => "//!",
                _ => continue,
            };

            let start = token.byte_offset;
            let end = token.end_offset();
            let content = source
                .get(start as usize..end as usize)
                .expect("comment token must be a valid source range")
                .strip_prefix(prefix)
                .expect("comment token text must match its kind");
            let comment = Comment { start, content };
            match token.kind {
                TokenKind::Comment => line_trivia.push(LineTrivia::Comment(comment)),
                TokenKind::DocComment => doc_comments.push(comment),
                TokenKind::FileComment => file_comments.push(comment),
                _ => unreachable!(),
            }
        }
        line_trivia.sort_by_key(LineTrivia::start);

        Self {
            line_trivia,
            line_cursor: 0,
            doc_comments,
            doc_comments_cursor: 0,
            file_comments,
            shebang,
            source,
        }
    }

    fn newline_between(source: &str, start: u32, end: u32) -> bool {
        if start >= end {
            return false;
        }
        let start_index = start as usize;
        let end_index = (end as usize).min(source.len());
        source.as_bytes()[start_index..end_index].contains(&b'\n')
    }

    fn at_line_start(source: &str, at: u32) -> bool {
        let mut index = (at as usize).min(source.len());
        let bytes = source.as_bytes();
        while index > 0 {
            let byte = bytes[index - 1];
            if byte == b'\n' {
                return true;
            }
            if byte != b' ' && byte != b'\t' {
                return false;
            }
            index -= 1;
        }
        true
    }

    fn take_line_trivia_before(&mut self, before: u32) -> &[LineTrivia<'a>] {
        let start = self.line_cursor;
        let count = self.line_trivia[start..].partition_point(|event| event.start() < before);
        self.line_cursor += count;
        &self.line_trivia[start..self.line_cursor]
    }

    fn take_split_before(
        &mut self,
        before: u32,
        mut is_split_point: impl FnMut(u32) -> bool,
    ) -> SplitComments<'a> {
        let events = self.take_line_trivia_before(before);
        let split_at = events
            .iter()
            .position(|event| match event {
                LineTrivia::Comment(comment) => is_split_point(comment.start),
                LineTrivia::BlankLine(_) => true,
            })
            .unwrap_or(events.len());
        let (trailing, leading) = events.split_at(split_at);

        SplitComments {
            trailing: line_trivia_to_document(trailing),
            leading: line_trivia_to_document(leading),
            has_blank_before_leading: matches!(leading.first(), Some(LineTrivia::BlankLine(_))),
        }
    }

    pub(crate) fn take_split_at_line_start(&mut self, before: u32) -> SplitComments<'a> {
        let source = self.source;
        self.take_split_before(before, |start| Self::at_line_start(source, start))
    }

    pub(crate) fn take_split_by_newline_after(
        &mut self,
        anchor: Option<u32>,
        before: u32,
    ) -> SplitComments<'a> {
        let Some(anchor) = anchor else {
            return SplitComments::leading(self.take_comments_before(before));
        };
        let source = self.source;
        self.take_split_before(before, |start| Self::newline_between(source, anchor, start))
    }

    pub(crate) fn take_leading_comments_before(&mut self, position: u32) -> LeadingComments<'a> {
        let events = self.take_line_trivia_before(position);
        let split = events
            .iter()
            .rposition(|event| matches!(event, LineTrivia::BlankLine(_)))
            .map_or(0, |index| index + 1);
        let (header, attached) = events.split_at(split);
        let header_end = header
            .iter()
            .rposition(|event| matches!(event, LineTrivia::Comment(_)))
            .map_or(0, |index| index + 1);

        LeadingComments {
            header: line_trivia_to_document(&header[..header_end]),
            attached: line_trivia_to_document(attached),
        }
    }

    pub(crate) fn take_trailing_comments_after(
        &mut self,
        from: u32,
        bound: u32,
    ) -> Option<Document<'a>> {
        let limit = bound.min(self.line_end(from));
        let pending = &self.line_trivia[self.line_cursor..];
        let start = self.line_cursor + pending.partition_point(|event| event.start() < from);
        let end = start + self.line_trivia[start..].partition_point(|event| event.start() < limit);

        let taken: Vec<LineTrivia<'a>> = self.line_trivia.drain(start..end).collect();
        line_trivia_to_document(&taken)
    }

    fn line_end(&self, from: u32) -> u32 {
        let start = (from as usize).min(self.source.len());
        match self.source[start..].find('\n') {
            Some(offset) => (start + offset) as u32,
            None => self.source.len() as u32,
        }
    }

    pub(crate) fn take_comments_before(&mut self, position: u32) -> Option<Document<'a>> {
        let events = self.take_line_trivia_before(position);
        line_trivia_to_document(events)
    }

    pub(crate) fn take_comments_and_blank_lines_before(
        &mut self,
        position: u32,
    ) -> TakenComments<'a> {
        let events = self.take_line_trivia_before(position);
        let has_blank_line = events
            .iter()
            .any(|event| matches!(event, LineTrivia::BlankLine(_)));
        let end = events
            .iter()
            .rposition(|event| matches!(event, LineTrivia::Comment(_)))
            .map_or(0, |index| index + 1);

        TakenComments {
            document: line_trivia_to_document(&events[..end]),
            has_blank_line,
        }
    }

    pub(crate) fn take_doc_comments_before(&mut self, position: u32) -> Option<Document<'a>> {
        let end = self.doc_comments[self.doc_comments_cursor..]
            .iter()
            .position(|c| c.start >= position)
            .map(|i| self.doc_comments_cursor + i)
            .unwrap_or(self.doc_comments.len());

        let popped = &self.doc_comments[self.doc_comments_cursor..end];
        self.doc_comments_cursor = end;

        doc_comment_to_document(popped.iter().map(|c| c.content))
    }

    pub(crate) fn take_shebang(&mut self) -> Option<Document<'a>> {
        self.shebang.take().map(Document::str)
    }

    pub(crate) fn take_file_comments(&mut self) -> Option<Document<'a>> {
        if self.file_comments.is_empty() {
            return None;
        }

        Some(join(
            self.file_comments
                .drain(..)
                .map(|c| Document::string(format!("//!{}", c.content))),
            Document::Newline,
        ))
    }

    pub(crate) fn has_comment_immediately_before(&self, position: u32) -> bool {
        let events = &self.line_trivia[self.line_cursor..];
        let before = events.partition_point(|event| event.start() < position);
        let comment = events[..before].iter().rev().find_map(|event| match event {
            LineTrivia::Comment(comment) => Some(comment),
            _ => None,
        });

        let Some(comment) = comment else {
            return false;
        };

        self.source
            .get(comment.start as usize + 2 + comment.content.len()..position as usize)
            .is_some_and(|between| between.chars().all(char::is_whitespace))
    }

    pub(crate) fn source_slice(&self, offset: u32, length: u32) -> &'a str {
        let start = (offset as usize).min(self.source.len());
        let end = (start + length as usize).min(self.source.len());
        &self.source[start..end]
    }

    pub(crate) fn next_pair_at(&self, needle: u8, start: u32, before: u32) -> Option<u32> {
        let bytes = self.source.as_bytes();
        let mut cursor = (start as usize).min(self.source.len());
        let end = (before as usize).min(self.source.len());
        let mut comment_index = self.first_comment_overlapping(cursor);
        while let Some(position) =
            self.scan_byte(bytes, &mut cursor, end, &mut comment_index, needle)
        {
            let offset = position as usize;
            if offset + 1 < end && bytes[offset + 1] == needle {
                return Some(position);
            }
            cursor = offset + 1;
        }
        None
    }

    pub(crate) fn next_byte_at(&self, needle: u8, start: u32, before: u32) -> Option<u32> {
        let bytes = self.source.as_bytes();
        let mut cursor = (start as usize).min(self.source.len());
        let end = (before as usize).min(self.source.len());
        let mut comment_index = self.first_comment_overlapping(cursor);
        self.scan_byte(bytes, &mut cursor, end, &mut comment_index, needle)
    }

    fn first_comment_overlapping(&self, position: usize) -> usize {
        self.line_trivia.partition_point(|event| match event {
            LineTrivia::Comment(comment) => {
                comment.start as usize + 2 + comment.content.len() <= position
            }
            LineTrivia::BlankLine(start) => *start as usize <= position,
        })
    }

    fn skip_comments(&self, cursor: &mut usize, end: usize, comment_index: &mut usize) {
        while *comment_index < self.line_trivia.len() {
            match &self.line_trivia[*comment_index] {
                LineTrivia::BlankLine(start) if *start as usize <= *cursor => *comment_index += 1,
                LineTrivia::Comment(comment) if comment.start as usize <= *cursor => {
                    *cursor = (comment.start as usize + 2 + comment.content.len()).min(end);
                    *comment_index += 1;
                }
                _ => break,
            }
        }
    }

    fn scan_byte(
        &self,
        bytes: &[u8],
        cursor: &mut usize,
        end: usize,
        comment_index: &mut usize,
        needle: u8,
    ) -> Option<u32> {
        while *cursor < end {
            self.skip_comments(cursor, end, comment_index);
            if bytes[*cursor] == needle {
                return Some(*cursor as u32);
            }
            *cursor += 1;
        }
        None
    }

    pub(crate) fn has_comments_before(&self, position: u32) -> bool {
        self.line_trivia[self.line_cursor..]
            .iter()
            .find_map(|event| match event {
                LineTrivia::Comment(comment) => Some(comment.start),
                LineTrivia::BlankLine(_) => None,
            })
            .is_some_and(|start| start < position)
    }

    pub(crate) fn has_comments_in_range(&self, span: Span) -> bool {
        let start = span.byte_offset;
        let end = span.end();
        let pending = &self.line_trivia[self.line_cursor..];
        let first = pending.partition_point(|event| event.start() < start);
        pending[first..]
            .iter()
            .take_while(|event| event.start() < end)
            .any(|event| matches!(event, LineTrivia::Comment(_)))
    }
}

fn line_trivia_to_document<'a>(events: &[LineTrivia<'a>]) -> Option<Document<'a>> {
    let mut documents: Vec<Document<'a>> = Vec::new();
    let mut events = events
        .iter()
        .skip_while(|event| matches!(event, LineTrivia::BlankLine(_)))
        .peekable();

    while let Some(event) = events.next() {
        let LineTrivia::Comment(comment) = event else {
            continue;
        };

        documents.push(Document::string(format!("//{}", comment.content)));

        let mut has_blank_line = false;
        while matches!(events.peek(), Some(LineTrivia::BlankLine(_))) {
            has_blank_line = true;
            events.next();
        }
        if has_blank_line {
            documents.push(Document::Newline);
            if events.peek().is_some() {
                documents.push(Document::Newline);
            }
        } else if events.peek().is_some() {
            documents.push(Document::Newline);
        }
    }

    if documents.is_empty() {
        return None;
    }
    Some(concat(documents))
}

fn doc_comment_to_document<'a>(
    doc_comments: impl Iterator<Item = &'a str>,
) -> Option<Document<'a>> {
    let documents: Vec<_> = doc_comments
        .map(|c| Document::string(format!("///{c}")))
        .collect();

    if documents.is_empty() {
        return None;
    }

    Some(join(documents, Document::Newline))
}

pub(crate) fn prepend_comments<'a>(
    document: Document<'a>,
    comments: Option<Document<'a>>,
) -> Document<'a> {
    match comments {
        Some(comment) => comment
            .append(Document::Newline)
            .force_break()
            .append(document.group()),
        None => document,
    }
}
