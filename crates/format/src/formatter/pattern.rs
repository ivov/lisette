use super::Formatter;
use super::sequence::PatternEntry;
use crate::comments::prepend_comments;
use crate::document::{Document, join, strict_break};
use syntax::ast::{Pattern, RestPattern, Span, StructFieldPattern};

impl<'a> Formatter<'a> {
    pub(super) fn pattern(&mut self, pattern: &'a Pattern) -> Document<'a> {
        let start = pattern.get_span().byte_offset;
        let comments = self.comments.take_comments_before(start);
        let document = match pattern {
            Pattern::Literal { literal, span, .. } => self.literal(literal, span.end()),
            Pattern::Unit { span, .. } => self.unit(span.end()),
            Pattern::WildCard { .. } => Document::str("_"),
            Pattern::Identifier { identifier, .. } => Document::string(identifier.to_string()),

            Pattern::EnumVariant {
                identifier,
                fields,
                rest: false,
                span,
                ..
            } if fields.is_empty() => {
                let name = Document::string(identifier.to_string());
                self.empty_delimited(name, "(", ")", "", span.end())
            }

            Pattern::EnumVariant {
                identifier,
                fields,
                rest,
                span,
                ..
            } => {
                let mut entries = self.pattern_entries(fields);
                if *rest {
                    self.push_rest_entry(&mut entries, span);
                }
                self.delimited(
                    Document::string(identifier.to_string()).append("("),
                    "",
                    ")",
                    entries,
                    span.end(),
                )
            }

            Pattern::Struct {
                identifier,
                fields,
                rest: false,
                span,
                ..
            } if fields.is_empty() => {
                let name = Document::string(identifier.to_string());
                self.empty_delimited(name, " {", "}", " {}", span.end())
            }

            Pattern::Struct {
                identifier,
                fields,
                rest,
                span,
                ..
            } => {
                let mut entries = self.struct_field_entries(fields);
                if *rest {
                    self.push_rest_entry(&mut entries, span);
                }
                self.delimited(
                    Document::string(identifier.to_string()).append(" {"),
                    " ",
                    "}",
                    entries,
                    span.end(),
                )
            }

            Pattern::Tuple { elements, span, .. } => {
                let entries = self.pattern_entries(elements);
                self.delimited(Document::str("("), "", ")", entries, span.end())
            }

            Pattern::Slice {
                prefix, rest, span, ..
            } => self.slice_pattern(prefix, rest, span.end()),

            Pattern::Or { patterns, .. } => {
                let pattern_documents: Vec<_> = patterns.iter().map(|p| self.pattern(p)).collect();
                join(pattern_documents, strict_break(" |", " | ")).group()
            }

            Pattern::AsBinding { pattern, name, .. } => {
                let inner = self.pattern(pattern);
                let inner = if matches!(pattern.as_ref(), Pattern::Or { .. }) {
                    Document::str("(").append(inner).append(")")
                } else {
                    inner
                };

                inner
                    .append(" as ")
                    .append(Document::string(name.to_string()))
            }
        };

        prepend_comments(document, comments)
    }

    fn slice_pattern(
        &mut self,
        prefix: &'a [Pattern],
        rest: &'a RestPattern,
        end: u32,
    ) -> Document<'a> {
        let mut entries = self.pattern_entries(prefix);
        self.push_slice_rest_entry(&mut entries, rest);
        if entries.is_empty() {
            return self.empty_delimited(Document::Sequence(vec![]), "[", "]", "[]", end);
        }
        self.delimited(Document::str("["), "", "]", entries, end)
    }

    fn pattern_entries(&mut self, patterns: &'a [Pattern]) -> Vec<PatternEntry<'a>> {
        let mut entries: Vec<PatternEntry<'a>> = Vec::with_capacity(patterns.len());
        for pattern in patterns {
            self.push_pattern_entry(&mut entries, pattern.get_span().byte_offset, |s| {
                s.pattern(pattern)
            });
        }
        entries
    }

    fn struct_field_entries(&mut self, fields: &'a [StructFieldPattern]) -> Vec<PatternEntry<'a>> {
        let mut entries: Vec<PatternEntry<'a>> = Vec::with_capacity(fields.len());
        for field in fields {
            self.push_pattern_entry(&mut entries, field.value.get_span().byte_offset, |s| {
                s.struct_field_pattern(field)
            });
        }
        entries
    }

    fn push_slice_rest_entry(
        &mut self,
        entries: &mut Vec<PatternEntry<'a>>,
        rest: &'a RestPattern,
    ) {
        let (start, document) = match rest {
            RestPattern::Absent => return,
            RestPattern::Discard(rest_span) => (rest_span.byte_offset, Document::str("..")),
            RestPattern::Bind {
                name,
                span: rest_span,
                ..
            } => (
                rest_span.byte_offset,
                Document::string(format!(".. as {name}")),
            ),
        };
        self.push_pattern_entry(entries, start, |_| document);
    }

    fn push_rest_entry(&mut self, entries: &mut Vec<PatternEntry<'a>>, span: &Span) {
        let rest_position = self
            .comments
            .next_pair_at(b'.', span.byte_offset, span.end())
            .unwrap_or(span.end());
        self.push_pattern_entry(entries, rest_position, |_| Document::str(".."));
    }

    fn struct_field_pattern(&mut self, field: &'a StructFieldPattern) -> Document<'a> {
        if let Pattern::Identifier { identifier, .. } = &field.value
            && identifier == &field.name
        {
            return Document::string(field.name.to_string());
        }

        Document::string(field.name.to_string())
            .append(": ")
            .append(self.pattern(&field.value))
    }
}
