use super::Formatter;
use super::INDENT_WIDTH;
use crate::comments::{SplitComments, prepend_comments};
use crate::document::{Document, strict_break};
use syntax::ast::{Binding, Expression};

pub(super) fn binding_end(binding: &Binding) -> u32 {
    let pattern_end = binding.pattern.get_span().end();
    binding
        .annotation
        .as_ref()
        .map_or(pattern_end, |annotation| {
            annotation.get_span().end().max(pattern_end)
        })
}

pub(super) struct SiblingEntry<'a> {
    pub(super) leading: Option<Document<'a>>,
    pub(super) document: Document<'a>,
    pub(super) trailing: Option<Document<'a>>,
    pub(super) has_blank_above: bool,
}

pub(super) struct PatternEntry<'a> {
    leading: Option<Document<'a>>,
    document: Document<'a>,
    trailing: Option<Document<'a>>,
}

pub(super) struct JoinedPattern<'a> {
    pub(super) body: Document<'a>,
    pub(super) close_separator: Document<'a>,
}

impl<'a> Formatter<'a> {
    pub(super) fn expression_entries(
        &mut self,
        expressions: &'a [Expression],
    ) -> Vec<PatternEntry<'a>> {
        let mut entries = Vec::with_capacity(expressions.len());
        for expression in expressions {
            self.push_pattern_entry(&mut entries, expression.get_span().byte_offset, |s| {
                s.expression(expression)
            });
        }
        entries
    }

    pub(super) fn parameter_entries(&mut self, params: &'a [Binding]) -> Vec<PatternEntry<'a>> {
        let mut entries = Vec::with_capacity(params.len());
        for param in params {
            self.push_pattern_entry(&mut entries, param.pattern.get_span().byte_offset, |s| {
                s.binding(param)
            });
        }
        entries
    }

    fn sibling_lead_split<T>(&mut self, previous: &[T], next_start: u32) -> SplitComments<'a> {
        if previous.is_empty() {
            SplitComments::leading(self.comments.take_comments_before(next_start))
        } else {
            self.comments.take_split_at_line_start(next_start)
        }
    }

    pub(super) fn join_pattern_entries(
        &mut self,
        mut entries: Vec<PatternEntry<'a>>,
        trailing_unbroken: &'static str,
        end: u32,
    ) -> JoinedPattern<'a> {
        let closing_comments = self.take_closing_comments(&mut entries, end);
        let mut body = Document::Sequence(vec![]);
        let mut previous_had_trailing = false;
        let separator = |previous_had_trailing: bool| {
            if previous_had_trailing {
                Document::Newline
            } else {
                strict_break(",", ", ")
            }
        };

        for (index, entry) in entries.into_iter().enumerate() {
            if index > 0 {
                body = body.append(separator(previous_had_trailing));
            }
            let mut element = entry.document;
            if let Some(comment) = entry.leading {
                element = comment
                    .append(Document::Newline)
                    .force_break()
                    .append(element);
            }
            body = body.append(element);
            if let Some(trailing) = entry.trailing {
                body = body
                    .append(Document::str(","))
                    .append(Document::str(" "))
                    .append(trailing.force_break());
                previous_had_trailing = true;
            } else {
                previous_had_trailing = false;
            }
        }
        if let Some(comments) = closing_comments {
            if !previous_had_trailing {
                body = body.append(Document::str(","));
            }
            return JoinedPattern {
                body: body
                    .append(Document::Newline)
                    .append(comments)
                    .force_break(),
                close_separator: Document::Newline,
            };
        }
        let close_separator = if previous_had_trailing {
            Document::Newline
        } else {
            strict_break(",", trailing_unbroken)
        };
        JoinedPattern {
            body,
            close_separator,
        }
    }

    pub(super) fn delimited(
        &mut self,
        open: Document<'a>,
        padding: &'static str,
        close: &'static str,
        entries: Vec<PatternEntry<'a>>,
        end: u32,
    ) -> Document<'a> {
        let joined = self.join_pattern_entries(entries, padding, end);
        open.append(strict_break("", padding))
            .append(joined.body)
            .nest(INDENT_WIDTH)
            .append(joined.close_separator)
            .append(close)
            .group()
    }

    pub(super) fn unit(&mut self, end: u32) -> Document<'a> {
        self.empty_delimited(Document::Sequence(vec![]), "(", ")", "()", end)
    }

    pub(super) fn empty_delimited(
        &mut self,
        head: Document<'a>,
        open: &'static str,
        close: &'static str,
        empty: &'static str,
        end: u32,
    ) -> Document<'a> {
        match self.comments.take_comments_before(end) {
            Some(comments) => head
                .append(open)
                .append(Document::Newline.append(comments).nest(INDENT_WIDTH))
                .append(Document::Newline)
                .append(close)
                .force_break(),
            None => head.append(empty),
        }
    }

    pub(super) fn closing_position(&self, needle: u8, after: u32, before: u32) -> u32 {
        self.comments
            .next_byte_at(needle, after, before)
            .unwrap_or(after)
    }

    pub(super) fn push_pattern_entry(
        &mut self,
        entries: &mut Vec<PatternEntry<'a>>,
        start: u32,
        build: impl FnOnce(&mut Self) -> Document<'a>,
    ) {
        let split = self.sibling_lead_split(entries, start);
        if let Some(trailing) = split.trailing
            && let Some(last) = entries.last_mut()
        {
            last.trailing = Some(trailing);
        }
        let document = build(self);
        entries.push(PatternEntry {
            leading: split.leading,
            document,
            trailing: None,
        });
    }

    fn take_closing_comments(
        &mut self,
        entries: &mut [PatternEntry<'a>],
        end: u32,
    ) -> Option<Document<'a>> {
        let last = entries.last_mut()?;
        let split = self.comments.take_split_at_line_start(end);
        last.trailing = split.trailing;
        split.leading
    }

    pub(super) fn push_sibling_entry(
        &mut self,
        entries: &mut Vec<SiblingEntry<'a>>,
        start: u32,
        build: impl FnOnce(&mut Self) -> Document<'a>,
    ) {
        let split = self.sibling_lead_split(entries, start);
        if let Some(trailing) = split.trailing
            && let Some(last) = entries.last_mut()
        {
            last.trailing = Some(trailing);
        }
        let document = build(self);
        entries.push(SiblingEntry {
            leading: split.leading,
            document,
            trailing: None,
            has_blank_above: split.has_blank_before_leading,
        });
    }

    pub(super) fn sibling_body(
        &mut self,
        header: Document<'a>,
        mut entries: Vec<SiblingEntry<'a>>,
        body_end: u32,
    ) -> Document<'a> {
        let Some(last) = entries.last_mut() else {
            return self.empty_delimited(header, " {", "}", " {}", body_end);
        };
        let split = self.comments.take_split_at_line_start(body_end);
        last.trailing = split.trailing;
        let standalone = split.leading;

        let mut body = Document::Sequence(vec![]);
        for (index, entry) in entries.into_iter().enumerate() {
            if index > 0 {
                body = body.append(Document::Newline);
            }
            if index > 0 && entry.has_blank_above {
                body = body.append(Document::Newline);
            }
            if let Some(comment) = entry.leading {
                body = body.append(comment.force_break()).append(Document::Newline);
            }
            body = body.append(entry.document);
            if let Some(trailing) = entry.trailing {
                body = body.append(Document::str(" ")).append(trailing);
            }
        }
        if let Some(standalone_comment) = standalone {
            body = body
                .append(Document::Newline)
                .append(Document::Newline)
                .append(standalone_comment.force_break());
        }
        Self::braced_body(header, body)
    }

    pub(super) fn with_leading_comments(
        &mut self,
        start: u32,
        build: impl FnOnce(&mut Self) -> Document<'a>,
    ) -> Document<'a> {
        let comments = self.comments.take_comments_before(start);
        let document = build(self);
        prepend_comments(document, comments)
    }
}
