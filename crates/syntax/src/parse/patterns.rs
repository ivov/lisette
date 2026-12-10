use ecow::EcoString;
use rustc_hash::FxHashMap;

use super::strings::normalize_line_endings;
use super::{MAX_TUPLE_ARITY, ParamMode, Parser};
use crate::ast::{
    Annotation, Binding, ConstructorPatternResolution, Literal, Pattern, RecordPatternResolution,
    RestPattern, SequencePatternResolution, Span, StructFieldPattern,
};
use crate::lex::Token;
use crate::lex::TokenKind::*;
use crate::parse_error::ParseError;
use crate::types::{CompoundKind, SELF_PARAMETER_NAME, SimpleKind, Type};
use std::string;

impl<'source> Parser<'source> {
    pub(crate) fn parse_pattern_allowing_or(&mut self) -> Pattern {
        let start = self.current_token();
        let first = self.parse_pattern();

        if self.is_not(Pipe) {
            return first;
        }

        let mut patterns = vec![first];
        while self.advance_if(Pipe) {
            patterns.push(self.parse_pattern());
        }

        Pattern::Or {
            patterns,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_pattern(&mut self) -> Pattern {
        if let Some(result) = self.with_recursion(|parser| {
            let start = parser.current_token();
            let mut result = parser.parse_pattern_inner();
            if parser.advance_if(As)
                && let Some((name, name_span)) = parser.parse_as_name("Use `as <name>`")
            {
                result = Pattern::AsBinding {
                    pattern: Box::new(result),
                    name,
                    name_span,
                    span: parser.span_from_offset(start.byte_offset),
                    binding: None,
                };
            }
            result
        }) {
            return result;
        }
        let span = self.span_from_token(self.current_token());
        self.resync_on_error();
        Pattern::WildCard {
            ty: Type::uninferred(),
            span,
        }
    }

    fn parse_as_name(&mut self, missing_name_help: &str) -> Option<(EcoString, Span)> {
        if !self.is(Identifier) {
            self.track_error("expected identifier after `as`", missing_name_help);
            return None;
        }
        if self.current_token().text == "_" {
            self.track_coded_error(
                "Invalid `as` binding",
                "invalid_as_binding",
                "`_` is not a valid `as` alias",
                "Use a named binding, or omit `as _`",
            );

            self.next();
            return None;
        }
        let name: EcoString = self.current_token().text.into();
        let name_span = self.span_from_token(self.current_token());
        self.next();
        Some((name, name_span))
    }

    fn parse_pattern_inner(&mut self) -> Pattern {
        let start = self.current_token();

        if self.current_token().kind.is_keyword() {
            let keyword = self.current_token().text.to_string();
            let span = self.span_from_token(start);
            let help = match keyword.as_str() {
                "task" => {
                    "Rename this binding. `task` is a keyword reserved for spawning concurrent work"
                        .to_string()
                }
                "type" => {
                    "Rename this binding. `type` is a keyword reserved for declaring named types"
                        .to_string()
                }
                "select" => {
                    "Rename this binding. `select` is a keyword reserved for waiting on multiple channel operations"
                        .to_string()
                }
                "match" => {
                    "Rename this binding. `match` is a keyword reserved for pattern matching"
                        .to_string()
                }
                "recover" => {
                    "Rename this binding. `recover` is a keyword reserved for catching panics"
                        .to_string()
                }
                "defer" => {
                    "Rename this binding. `defer` is a keyword reserved for scheduling cleanup"
                        .to_string()
                }
                _ => format!("Rename binding `{}`", keyword),
            };

            let error =
                ParseError::new("Reserved keyword", span, "cannot be used as a binding name")
                    .parse_code("keyword_as_binding")
                    .help(help);
            self.errors.push(error);
            self.next();
            return Pattern::Identifier {
                identifier: keyword.into(),
                span,
                binding: None,
            };
        }

        match self.current_token().kind {
            Integer => self.parse_integer_pattern(),
            Float => self.parse_float_pattern(),
            Boolean => self.parse_boolean_pattern(),
            String | RawString => self.parse_string_pattern(),
            Char => self.parse_char_pattern(),

            Imaginary => {
                self.track_coded_error(
                    "Unsupported literal pattern",
                    "unsupported_literal_pattern",
                    "not allowed in a pattern",
                    "Imaginary literals are not supported in patterns",
                );

                self.next();
                Pattern::WildCard {
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }

            LeftParen => self.parse_tuple_or_unit_pattern(),

            LeftSquareBracket => self.parse_slice_pattern(),

            Identifier => self.parse_identifier_based_pattern(),

            Minus => self.parse_negative_pattern(),

            _ => {
                self.unexpected_token("pattern");
                Pattern::WildCard {
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }
        }
    }

    fn parse_negative_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        self.next();

        match self.current_token().kind {
            Integer => {
                let int_pattern = self.parse_integer_pattern();
                let Pattern::Literal {
                    literal: Literal::Integer { value, text },
                    ..
                } = int_pattern
                else {
                    return int_pattern;
                };

                let span = self.span_from_offset(start.byte_offset);
                if value > i64::MIN.unsigned_abs() {
                    self.track_coded_error_at(
                        span,
                        "Literal out of range",
                        "literal_out_of_range",
                        "negative integer out of range",
                        "Negative integer must be ≥ -9223372036854775808 (the `int64` minimum).",
                    );

                    return Pattern::WildCard {
                        ty: Type::uninferred(),
                        span,
                    };
                }
                let neg_text = match text {
                    Some(t) => format!("-{t}"),
                    None => format!("-{value}"),
                };

                Pattern::Literal {
                    literal: Literal::Integer {
                        value: value.wrapping_neg(),
                        text: Some(neg_text),
                    },
                    ty: Type::uninferred(),
                    span,
                }
            }
            Float => {
                let span = self.span_from_offset(start.byte_offset);
                self.track_coded_error_at(
                    span,
                    "Unsupported literal pattern",
                    "unsupported_literal_pattern",
                    "not allowed in a pattern",
                    "Float literals are not supported in patterns",
                );

                self.next();
                Pattern::WildCard {
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }
            _ => {
                self.track_error(
                    "expected number after `-`",
                    "Negative patterns require a number, e.g. `-5`",
                );

                Pattern::WildCard {
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }
        }
    }

    fn parse_integer_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        let text = start.text;
        let literal = self.parse_integer_text(text);
        self.next();

        Pattern::Literal {
            literal,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_float_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        let float_text = start.text.to_string();
        self.next();

        let span = self.span_from_offset(start.byte_offset);
        self.error_float_pattern_not_allowed(span, &float_text);

        Pattern::WildCard {
            ty: Type::uninferred(),
            span,
        }
    }

    fn parse_boolean_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        let value = start.text == "true";
        self.next();

        Pattern::Literal {
            literal: Literal::Boolean(value),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_string_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        let text = start.text;
        let kind = start.kind;
        self.next();
        let (value, raw) = if kind == RawString {
            let stripped = if text.len() >= 3 && text.starts_with("r\"") && text.ends_with('"') {
                &text[2..text.len() - 1]
            } else if text.len() >= 2 && text.starts_with("r\"") {
                &text[2..]
            } else {
                text
            };

            (normalize_line_endings(stripped), true)
        } else {
            let stripped = if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
                &text[1..text.len() - 1]
            } else {
                text
            };

            (normalize_line_endings(stripped), false)
        };

        Pattern::Literal {
            literal: Literal::String { value, raw },
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_char_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        let text = start.text;
        self.next();
        let character_text = if text.len() >= 2 && text.starts_with('\'') && text.ends_with('\'') {
            text[1..text.len() - 1].to_string()
        } else {
            text.to_string()
        };

        Pattern::Literal {
            literal: Literal::Char(character_text),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_tuple_or_unit_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        self.ensure(LeftParen);

        if self.advance_if(RightParen) {
            return Pattern::Unit {
                ty: Type::uninferred(),
                span: self.span_from_offset(start.byte_offset),
            };
        }

        let first = self.parse_pattern_allowing_or();

        if self.advance_if(RightParen) {
            return first;
        }

        let mut elements = vec![first];
        self.expect_comma_or(RightParen);

        while self.is_not(RightParen) {
            elements.push(self.parse_pattern_allowing_or());
            self.expect_comma_or(RightParen);
        }

        self.ensure(RightParen);

        let span = self.span_from_offset(start.byte_offset);

        if elements.len() > MAX_TUPLE_ARITY {
            self.error_tuple_arity(elements.len(), span);
        }

        Pattern::Tuple { elements, span }
    }

    fn parse_slice_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        self.ensure(LeftSquareBracket);

        let mut elements = Vec::new();
        let mut rest = RestPattern::Absent;

        while self.is_not(RightSquareBracket) {
            if let Some(parsed_rest) = self.try_parse_rest() {
                self.record_slice_rest(&mut rest, parsed_rest);
                self.expect_comma_or(RightSquareBracket);
                continue;
            }

            if rest.is_present() {
                let suffix_start = self.current_token();
                self.parse_pattern_allowing_or();
                let suffix_span = self.span_from_offset(suffix_start.byte_offset);
                self.track_coded_error_at(
                    suffix_span,
                    "Misplaced rest pattern",
                    "suffix_slice_pattern",
                    "element after the rest pattern",
                    "The rest pattern must come last in a slice pattern",
                );

                self.expect_comma_or(RightSquareBracket);
                continue;
            }

            elements.push(self.parse_pattern_allowing_or());
            self.expect_comma_or(RightSquareBracket);
        }

        self.ensure(RightSquareBracket);
        let span = self.span_from_offset(start.byte_offset);

        Pattern::Slice {
            prefix: elements,
            rest,
            resolution: SequencePatternResolution::Unresolved,
            span,
        }
    }

    fn parse_identifier_based_pattern(&mut self) -> Pattern {
        let start = self.current_token();
        let name = self.current_token().text.to_string();
        self.next();

        let full_name = if self.is(Dot) {
            self.parse_qualified_pattern_name(name)
        } else if self.is(Colon) && self.stream.peek_ahead(1).kind == Colon {
            let colon_token = self.current_token();
            let span = Span::new(self.file_id, colon_token.byte_offset, 2);
            let after = self.stream.peek_ahead(2);
            let example = if after.kind == Identifier {
                format!("{}.{}", name, after.text)
            } else {
                format!("{}.<variant>", name)
            };

            self.track_coded_error_at(
                span,
                "`::` in a path",
                "double_colon_path",
                "Rust-style path",
                format!(
                    "Use `.` instead of `::` for enum variant access, e.g. `{}`",
                    example
                ),
            );

            self.next();
            self.next();
            let mut full_name = name;
            if self.is(Identifier) {
                full_name.push('.');
                full_name.push_str(self.current_token().text);
                self.next();
            }
            self.parse_qualified_pattern_name(full_name)
        } else {
            name
        };

        match self.current_token().kind {
            LeftCurlyBrace => self.parse_struct_pattern(full_name, start),
            LeftParen => self.parse_enum_variant_pattern(full_name, start),
            _ => {
                let span = self.span_from_offset(start.byte_offset);
                if full_name == "_" {
                    Pattern::WildCard {
                        ty: Type::uninferred(),
                        span,
                    }
                } else if full_name.contains('.') || starts_uppercase(&full_name) {
                    Pattern::EnumVariant {
                        identifier: full_name.into(),
                        fields: vec![],
                        rest: false,
                        resolution: ConstructorPatternResolution::Unresolved,
                        ty: Type::uninferred(),
                        span,
                    }
                } else {
                    Pattern::Identifier {
                        identifier: full_name.into(),
                        span,
                        binding: None,
                    }
                }
            }
        }
    }

    fn parse_qualified_pattern_name(&mut self, initial: string::String) -> string::String {
        let mut name = initial;

        while self.advance_if(Dot) {
            if self.is_not(Identifier) {
                break;
            }
            name.push('.');
            name.push_str(self.current_token().text);
            self.next();
        }

        name
    }

    fn reject_fields_after_struct_rest(&mut self) {
        if self.advance_if(Comma) && self.is_not(RightCurlyBrace) {
            self.track_coded_error(
                "Misplaced rest pattern",
                "misplaced_rest_pattern",
                "field after the rest pattern",
                "Move `..` to the end of the struct pattern",
            );
        }
    }

    fn record_slice_rest(&mut self, rest: &mut RestPattern, parsed_rest: RestPattern) {
        if rest.is_present() {
            self.track_coded_error(
                "Multiple rest patterns",
                "multiple_rest_patterns",
                "second rest pattern",
                "Only one `..` or `.. as rest` is allowed.",
            );
            return;
        }

        *rest = parsed_rest;
    }

    fn parse_struct_pattern(&mut self, name: string::String, start: Token<'source>) -> Pattern {
        self.ensure(LeftCurlyBrace);

        let mut fields = Vec::new();
        let mut seen_fields: FxHashMap<EcoString, Span> = FxHashMap::default();
        let mut rest = false;

        while self.is_not(RightCurlyBrace) {
            if self.parse_record_rest("struct") {
                rest = true;
                self.reject_fields_after_struct_rest();
                break;
            }

            let field_start = self.current_token();
            let field_name = self.read_identifier();
            let field_name_span = self.span_from_offset(field_start.byte_offset);

            if let Some(first_span) = seen_fields.get(&field_name) {
                self.error_duplicate_field_in_pattern(&field_name, *first_span, field_name_span);
            }

            let field_pattern = if self.advance_if(Colon) {
                self.parse_pattern_allowing_or()
            } else if field_name == "_" {
                Pattern::WildCard {
                    ty: Type::uninferred(),
                    span: field_name_span,
                }
            } else {
                Pattern::Identifier {
                    identifier: field_name.clone(),
                    span: field_name_span,
                    binding: None,
                }
            };

            seen_fields
                .entry(field_name.clone())
                .or_insert(field_name_span);
            fields.push(StructFieldPattern {
                name: field_name,
                name_span: field_name_span,
                value: field_pattern,
            });

            self.expect_comma_or(RightCurlyBrace);
        }

        self.ensure(RightCurlyBrace);

        Pattern::Struct {
            identifier: name.into(),
            fields,
            rest,
            resolution: RecordPatternResolution::Unresolved,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_enum_variant_pattern(
        &mut self,
        name: string::String,
        start: Token<'source>,
    ) -> Pattern {
        self.ensure(LeftParen);

        let mut fields = Vec::new();
        let mut rest = false;

        while self.is_not(RightParen) {
            if self.parse_record_rest("variant") {
                rest = true;
                self.advance_if(Comma);
                break;
            }
            fields.push(self.parse_pattern_allowing_or());
            self.expect_comma_or(RightParen);
        }

        self.ensure(RightParen);

        Pattern::EnumVariant {
            identifier: name.into(),
            fields,
            rest,
            resolution: ConstructorPatternResolution::Unresolved,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_binding(&mut self) -> Binding {
        Binding {
            pattern: self.parse_pattern(),
            annotation: self.parse_optional_type_annotation(),
            ty: Type::uninferred(),
            mut_span: None,
        }
    }

    pub(crate) fn parse_binding_allowing_or(&mut self) -> Binding {
        Binding {
            pattern: self.parse_pattern_allowing_or(),
            annotation: self.parse_optional_type_annotation(),
            ty: Type::uninferred(),
            mut_span: None,
        }
    }

    fn recover_rust_style_receiver(&mut self) {
        if self.is_not(Ampersand) {
            return;
        }

        let ampersand_token = self.current_token();
        let next = self.stream.peek_ahead(1);
        let is_mut_self = next.kind == Mut && self.stream.peek_ahead(2).text == SELF_PARAMETER_NAME;
        let is_ref_self = next.kind == Identifier && next.text == SELF_PARAMETER_NAME;
        if !is_ref_self && !is_mut_self {
            return;
        }

        let receiver_end = if is_mut_self {
            self.stream.peek_ahead(2)
        } else {
            next
        };

        let span_length =
            receiver_end.byte_offset + receiver_end.byte_length - ampersand_token.byte_offset;
        let span = Span::new(self.file_id, ampersand_token.byte_offset, span_length);
        let help = if is_mut_self {
            "A writable receiver is `self: mut Ref<T>`, where `T` is the type \
             this `impl` targets."
        } else {
            "A read-only receiver is `self: Ref<T>`, where `T` is the type \
             this `impl` targets. For a copy, use `self`."
        };

        self.track_coded_error_at(
            span,
            "Rust-style receiver",
            "rust_style_receiver",
            "not a receiver form",
            help,
        );

        self.next();
        if is_mut_self {
            self.next();
        }
    }

    fn parse_optional_type_annotation(&mut self) -> Option<Annotation> {
        if self.advance_if(Colon) {
            if self.can_start_annotation() {
                Some(self.parse_annotation())
            } else {
                self.track_error(
                    "expected type after `:`",
                    "Annotate the type, e.g. `x: int`.",
                );

                None
            }
        } else {
            None
        }
    }

    pub(crate) fn parse_binding_with_type(&mut self, mode: ParamMode, is_first: bool) -> Binding {
        if self.is_current_uppercase() && self.stream.peek_ahead(1).kind == Colon {
            let start = self.current_token();
            let name = start.text.to_string();
            self.next();

            let span = self.span_from_offset(start.byte_offset);
            self.error_uppercase_binding(span);

            return Binding {
                pattern: Pattern::Identifier {
                    identifier: name.into(),
                    span,
                    binding: None,
                },
                annotation: self.parse_optional_type_annotation(),
                ty: Type::uninferred(),
                mut_span: None,
            };
        }

        self.recover_rust_style_receiver();

        let marker_span = self.parse_mut_span();
        let mut_span = None;

        let pattern = self.parse_pattern();

        if is_first
            && let Pattern::Identifier { identifier, .. } = &pattern
            && identifier == SELF_PARAMETER_NAME
            && self.is_not(Colon)
        {
            self.reject_self_marker(marker_span);
            return Binding {
                pattern,
                annotation: None,
                ty: Type::uninferred(),
                mut_span: None,
            };
        }

        if mode == ParamMode::TestFunction && self.is_not(Colon) {
            self.reject_parameter_marker(marker_span, None);
            return Binding {
                pattern,
                annotation: None,
                ty: Type::uninferred(),
                mut_span,
            };
        }

        if !self.ensure_in_place(Colon) && !self.can_recover_annotation() {
            self.reject_parameter_marker(marker_span, None);
            return Binding {
                pattern,
                annotation: None,
                ty: Type::uninferred(),
                mut_span,
            };
        }

        let annotation = self.parse_annotation();
        self.reject_parameter_marker(marker_span, Some(&annotation));

        Binding {
            pattern,
            annotation: Some(annotation),
            ty: Type::uninferred(),
            mut_span,
        }
    }

    fn reject_parameter_marker(
        &mut self,
        marker_span: Option<Span>,
        annotation: Option<&Annotation>,
    ) {
        let Some(span) = marker_span else { return };
        let refuses_permission = match annotation {
            Some(Annotation::Constructor { name, .. }) => match CompoundKind::from_name(name) {
                Some(kind) => !kind.accepts_write_qualifier(),
                None => SimpleKind::from_name(name).is_some() || name == "Array",
            },
            Some(Annotation::Tuple { .. } | Annotation::Function { .. }) => true,
            _ => false,
        };

        let error = if refuses_permission {
            ParseError::new("Misplaced `mut`", span, "parameters are immutable")
                .parse_code("misplaced_mut")
                .help("Rebind with `let mut` inside the body to mutate a local copy.")
        } else {
            ParseError::new(
                "Misplaced `mut`",
                span,
                "`mut` goes on the parameter's type",
            )
            .parse_code("misplaced_mut")
            .help(
                "Place the permission right before the type, e.g. `items: mut Slice<int>`, \
                     or rebind with `let mut` inside the body for a local copy.",
            )
        };

        if !self.too_many_errors() {
            self.errors.push(error);
        }
    }

    fn reject_self_marker(&mut self, marker_span: Option<Span>) {
        let Some(span) = marker_span else { return };
        let error = ParseError::new("Misplaced `mut`", span, "`mut` goes on the receiver's type")
            .parse_code("misplaced_mut")
            .help(
                "A writable receiver is `self: mut Ref<T>`, where `T` is the type \
                 this `impl` targets.",
            );
        if !self.too_many_errors() {
            self.errors.push(error);
        }
    }

    pub(crate) fn parse_mut_span(&mut self) -> Option<Span> {
        if self.is_not(Mut) {
            return None;
        }
        let token = self.current_token();
        self.next();
        Some(Span::new(
            self.file_id,
            token.byte_offset,
            token.byte_length,
        ))
    }

    fn try_parse_rest(&mut self) -> Option<RestPattern> {
        if self.is_not(DotDot) {
            return None;
        }
        let rest_start = self.current_token();
        self.next();

        if self.advance_if(As) {
            return Some(
                match self.parse_as_name("Bind the rest with `.. as rest`") {
                    Some((name, span)) => RestPattern::Bind {
                        name,
                        span,
                        binding: None,
                    },
                    None => RestPattern::Discard(self.span_from_token(rest_start)),
                },
            );
        }

        if self.is(Identifier) {
            let name_token = self.current_token();
            let name: EcoString = name_token.text.into();
            self.next();
            let old_span = self.span_from_offset(rest_start.byte_offset);
            if name == "_" {
                let error =
                    ParseError::new("Named rest pattern", old_span, "`..` cannot have a name")
                        .parse_code("named_rest_pattern")
                        .help("`..` ignores the remaining elements. Remove `_`");
                self.push_fixable_error(error, old_span, "..");
                return Some(RestPattern::Discard(old_span));
            }
            let replacement = format!(".. as {name}");
            let error = ParseError::new(
                "Rest pattern capture without `as`",
                old_span,
                "missing `as`",
            )
            .parse_code("rest_capture_without_as")
            .help(format!("Bind the rest with `{replacement}`"));
            self.push_fixable_error(error, old_span, replacement);
            return Some(RestPattern::Bind {
                name,
                span: self.span_from_token(name_token),
                binding: None,
            });
        }

        Some(RestPattern::Discard(self.span_from_token(rest_start)))
    }

    fn parse_record_rest(&mut self, pattern_kind: &str) -> bool {
        let rest_start = self.current_token();
        if !self.advance_if(DotDot) {
            return false;
        }
        let name_start = self.current_token();
        let label = if self.advance_if(As) {
            if self.parse_as_name("Use `as <name>`").is_none() {
                return true;
            }
            "`..` cannot have an `as` binding"
        } else if self.is(Identifier) {
            self.next();
            "`..` cannot have a name"
        } else {
            return true;
        };

        let span = self.span_from_offset(name_start.byte_offset);
        let written = &self.source[span.byte_offset as usize..span.end() as usize];
        let error = ParseError::new("Named rest pattern", span, label)
            .parse_code("named_rest_pattern")
            .help(format!(
                "A {pattern_kind} pattern cannot name the remaining fields. Remove `{written}`"
            ));
        let rest_span = self.span_from_offset(rest_start.byte_offset);
        self.push_fixable_error(error, rest_span, "..");
        true
    }

    fn is_current_uppercase(&self) -> bool {
        self.is(Identifier) && starts_uppercase(self.current_token().text)
    }

    pub(crate) fn can_start_pattern(&self) -> bool {
        matches!(
            self.current_token().kind,
            Integer
                | Float
                | Boolean
                | String
                | RawString
                | Char
                | LeftParen
                | LeftSquareBracket
                | Identifier
                | Minus
        )
    }
}

fn starts_uppercase(identifier: &str) -> bool {
    identifier.chars().next().is_some_and(char::is_uppercase)
}
