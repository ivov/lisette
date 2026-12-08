use crate::ast::{self, Span};
use crate::attributes::has_test_attribute;
use crate::constant;
use crate::lex;
use crate::lex::TokenKind::*;
use crate::lex::{Token, TokenKind};
use crate::types::{ErrorReported, Type};
use std::borrow::Cow;
use std::ops::{Deref, DerefMut};
use std::string;

pub(crate) const MAX_TUPLE_ARITY: usize = 5;
pub const TUPLE_FIELDS: &[&str] = &["First", "Second", "Third", "Fourth", "Fifth"];
pub const IMPORT_AFTER_ITEM_CODE: &str = "parse.import_after_item";
const MAX_DEPTH: u32 = 64;
const MAX_ERRORS: usize = 50;
const MAX_LOOKAHEAD: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamMode {
    Strict,
    TestFunction,
}

struct TypeArgsScan {
    end: usize,
    crossed_newline: bool,
}

mod annotations;
mod control_flow;
mod definitions;
mod directives;
mod error;
mod expressions;
mod identifiers;
mod patterns;
mod pratt;
mod strings;

#[cfg(test)]
mod recovery_tests;

pub use error::ParseError;

pub struct ParseResult {
    pub ast: Vec<ast::Expression>,
    pub errors: Vec<ParseError>,
    pub file_comment: Option<string::String>,
    pub truncated: bool,
    pub status: FileParseStatus,
}

/// How much of a file survived parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileParseStatus {
    #[default]
    Clean,
    Recovered,
    Failed,
}

impl ParseResult {
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }
}

pub struct Parser<'source> {
    stream: TokenStream<'source>,
    errors: Vec<ParseError>,
    fixable_errors: usize,
    file_id: u32,
    source: &'source str,
    depth: u32,
    expressions: u32,
}

/// A recursion frame owns the parser depth it opened and restores the previous
/// depth even when parsing exits early or panics.
struct RecursionScope<'parser, 'source> {
    parser: &'parser mut Parser<'source>,
    previous_depth: u32,
}

impl<'parser, 'source> Deref for RecursionScope<'parser, 'source> {
    type Target = Parser<'source>;

    fn deref(&self) -> &Self::Target {
        self.parser
    }
}

impl<'parser, 'source> DerefMut for RecursionScope<'parser, 'source> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.parser
    }
}

impl Drop for RecursionScope<'_, '_> {
    fn drop(&mut self) {
        self.parser.depth = self.previous_depth;
    }
}

impl<'source> Parser<'source> {
    pub fn new(tokens: Vec<Token<'source>>, source: &'source str) -> Parser<'source> {
        Self::with_file_id(tokens, source, 0)
    }

    pub fn lex_and_parse_file(source: &str, file_id: u32) -> ParseResult {
        let lex_result = lex::Lexer::new(source, file_id).lex();

        if lex_result.failed() {
            return ParseResult {
                ast: vec![],
                errors: lex_result.errors,
                file_comment: None,
                truncated: true,
                status: FileParseStatus::Failed,
            };
        }

        Parser::with_file_id(lex_result.tokens, source, file_id).parse()
    }

    pub fn lex_and_parse_imports(source: &str, file_id: u32) -> ParseResult {
        let lex_result = lex::Lexer::new(source, file_id).lex();

        if lex_result.failed() {
            return ParseResult {
                ast: vec![],
                errors: lex_result.errors,
                file_comment: None,
                truncated: true,
                status: FileParseStatus::Failed,
            };
        }

        Parser::with_file_id(lex_result.tokens, source, file_id).parse_imports()
    }

    fn with_file_id(
        tokens: Vec<Token<'source>>,
        source: &'source str,
        file_id: u32,
    ) -> Parser<'source> {
        let stream = TokenStream::new(tokens);

        Parser {
            stream,
            errors: Default::default(),
            fixable_errors: 0,
            file_id,
            source,
            depth: 0,
            expressions: 0,
        }
    }

    fn next_expression_id(&mut self) -> ast::ExpressionId {
        self.expressions += 1;
        ast::ExpressionId::parsed(self.file_id, self.expressions - 1)
    }

    pub fn parse(mut self) -> ParseResult {
        let mut top_items = vec![];
        let mut seen_non_import = false;

        let shebang_end = self.consume_shebang();
        let file_comment = self.collect_file_comments(shebang_end);
        self.skip_comments();

        while !self.at_eof() && !self.too_many_errors() {
            let position = self.position();
            let item = self.parse_top_item();
            if !matches!(item, ast::Expression::Unit { .. }) {
                if let ast::Expression::PackageImport {
                    span, name_span, ..
                } = &item
                {
                    if seen_non_import {
                        self.error_import_after_item(*span, *name_span);
                    }
                } else {
                    seen_non_import = true;
                }
                top_items.push(item);
            }
            self.advance_if(Semicolon);
            if self.position() == position {
                self.next();
            }
        }

        let truncated = !self.at_eof();
        let status = if self.errors.is_empty() {
            FileParseStatus::Clean
        } else {
            FileParseStatus::Recovered
        };

        ParseResult {
            ast: top_items,
            errors: self.errors,
            file_comment,
            truncated,
            status,
        }
    }

    fn parse_imports(mut self) -> ParseResult {
        let mut imports = vec![];

        let shebang_end = self.consume_shebang();
        let file_comment = self.collect_file_comments(shebang_end);
        self.skip_comments();

        while self.is(Import) && !self.too_many_errors() {
            imports.push(self.parse_top_item());
            self.advance_if(Semicolon);
            self.skip_comments();
        }

        let status = if self.errors.is_empty() {
            FileParseStatus::Clean
        } else {
            FileParseStatus::Recovered
        };

        ParseResult {
            ast: imports,
            errors: self.errors,
            file_comment,
            truncated: false,
            status,
        }
    }

    fn parse_top_item(&mut self) -> ast::Expression {
        let doc_with_span = self.collect_doc_comments();

        let attributes = self.parse_attributes();

        let pub_token = if self.is(Pub) {
            Some(self.current_token())
        } else {
            None
        };
        let is_public = pub_token.is_some();
        if is_public {
            self.next();
        }

        if let Some(token) = pub_token {
            let span = Span::new(self.file_id, token.byte_offset, token.byte_length);
            match self.current_token().kind {
                Impl => self.error_misplaced_pub(
                    span,
                    "pub_impl",
                    "Place `pub` on individual methods inside the `impl` block instead",
                ),
                Import => self.error_misplaced_pub(
                    span,
                    "pub_import",
                    "Remove `pub`. An import is always private to the file that declares it",
                ),
                _ => {}
            }
        }

        let is_documentable = matches!(
            self.current_token().kind,
            Enum | Struct | Interface | Function | Const | Var | Type
        );

        if let Some((_, ref span)) = doc_with_span
            && !is_documentable
        {
            self.error_detached_doc_comment(*span);
        }

        let doc = doc_with_span.map(|(text, _)| text);

        let misplaced = match self.current_token().kind {
            Enum | Struct | Function | Type => None,
            Interface | Var => attributes.iter().find(|attribute| attribute.name != "go"),
            _ => attributes.first(),
        };
        if let Some(attribute) = misplaced {
            self.error_misplaced_attribute(attribute.span);
        }

        let expression = match self.current_token().kind {
            Enum => self.parse_enum_definition(doc, attributes),
            Struct => self.parse_struct_definition(doc, attributes),
            Interface => self.parse_interface_definition(doc, attributes),
            Function => {
                // Only a top-level `#[test]` declaration may write a bare handle parameter.
                let mode = if has_test_attribute(&attributes) {
                    ParamMode::TestFunction
                } else {
                    ParamMode::Strict
                };
                self.parse_function(doc, attributes, mode)
            }
            Impl => self.parse_impl_block(),
            Const => self.parse_const_definition(doc),
            Var => self.parse_var_declaration(doc, attributes),
            Import => self.parse_import(),
            Type => self.parse_type_alias_with_doc(doc, attributes),
            Comment => {
                let start = self.current_token();
                self.skip_comments();
                ast::Expression::Unit {
                    id: self.next_expression_id(),
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }
            Let => {
                let error = self.unexpected_token("top_item");
                self.parse_let();
                error
            }
            _ => self.unexpected_token("top_item"),
        };

        if is_public {
            return expression.set_public();
        }

        expression
    }

    fn parse_block_item(&mut self) -> ast::Expression {
        match self.current_token().kind {
            Enum => {
                self.track_coded_error(
                    "Nested definition",
                    "nested_definition",
                    "must be at the top level",
                    "Move this enum definition to the top level of the file.",
                );
                self.parse_enum_definition(None, vec![])
            }
            Struct => {
                self.track_coded_error(
                    "Nested definition",
                    "nested_definition",
                    "must be at the top level",
                    "Move this struct definition to the top level of the file.",
                );
                self.parse_struct_definition(None, vec![])
            }
            Type => {
                self.track_coded_error(
                    "Nested definition",
                    "nested_definition",
                    "must be at the top level",
                    "Move this type alias to the top level of the file.",
                );
                self.parse_type_alias_with_doc(None, vec![])
            }
            Import => {
                self.track_coded_error(
                    "Nested definition",
                    "nested_definition",
                    "must be at the top level",
                    "Move this import to the top level of the file.",
                );
                self.parse_import()
            }
            Impl => {
                self.track_coded_error(
                    "Nested definition",
                    "nested_definition",
                    "must be at the top level",
                    "Move this `impl` block to the top level of the file.",
                );
                self.parse_impl_block()
            }
            Interface => {
                self.track_coded_error(
                    "Nested definition",
                    "nested_definition",
                    "must be at the top level",
                    "Move this interface definition to the top level of the file.",
                );
                self.parse_interface_definition(None, vec![])
            }
            Function => self.parse_function(None, vec![], ParamMode::Strict),
            Const => self.parse_const_definition(None),

            Hash => {
                let attributes = self.parse_attributes();
                if let Some(attribute) = attributes.first() {
                    self.error_misplaced_attribute(attribute.span);
                }
                if self.is(RightCurlyBrace) || self.at_eof() {
                    self.error_expression(self.span_from_token(self.current_token()))
                } else {
                    self.parse_block_item()
                }
            }

            Let => self.parse_let(),
            Return => self.parse_return(true),
            For => self.parse_for(),
            While => self.parse_while(),
            Loop => self.parse_loop(),
            Break => self.parse_break(),
            Continue => self.parse_continue(),
            Defer => self.parse_defer(),
            Assert => self.parse_assert(),
            Directive => self.parse_directive(),
            _ => self.parse_assignment(),
        }
    }

    fn current_token(&self) -> Token<'source> {
        self.stream.peek()
    }

    fn newline_before_current(&self) -> bool {
        let previous = self.stream.previous();
        let prev_end = (previous.byte_offset + previous.byte_length) as usize;
        let curr_start = self.current_token().byte_offset as usize;
        if prev_end <= curr_start && curr_start <= self.source.len() {
            return self.source[prev_end..curr_start].contains('\n');
        }
        false
    }

    fn next(&mut self) {
        self.stream.consume();
        self.skip_comments();
    }

    fn skip_comments(&mut self) {
        while self.is(Comment) {
            self.stream.consume();
        }
        if self.is(FileComment) {
            self.error_misplaced_file_comment();
        }
    }

    fn consume_shebang(&mut self) -> Option<u32> {
        if !self.is(Shebang) {
            return None;
        }

        let token = self.current_token();
        self.stream.consume();
        Some(token.end_offset())
    }

    fn opens_file_header(&self, offset: u32, shebang_end: Option<u32>) -> bool {
        match shebang_end {
            None => offset == 0,
            Some(end) => self
                .source
                .get(end as usize..offset as usize)
                .is_some_and(|between| {
                    between.chars().all(char::is_whitespace)
                        && between.bytes().filter(|&byte| byte == b'\n').count() <= 2
                }),
        }
    }

    fn collect_file_comments(&mut self, shebang_end: Option<u32>) -> Option<string::String> {
        let mut docs = Vec::new();
        let mut previous_end: Option<u32> = None;

        while self.is(FileComment) {
            let token = self.current_token();
            match previous_end {
                None if !self.opens_file_header(token.byte_offset, shebang_end) => {
                    self.error_misplaced_file_comment_at(self.span_from_token(token));
                }
                Some(end)
                    if self.source[end as usize..token.byte_offset as usize]
                        .bytes()
                        .filter(|&byte| byte == b'\n')
                        .count()
                        > 1 =>
                {
                    self.error_split_file_comment(self.span_from_token(token));
                }
                _ => {}
            }
            if is_go_build_constraint(token.text) {
                self.error_file_comment_build_constraint(self.span_from_token(token));
            }
            docs.push(token.text.to_string());
            previous_end = Some(token.byte_offset + token.byte_length);
            self.stream.consume();
        }

        if docs.is_empty() {
            None
        } else {
            Some(docs.join("\n"))
        }
    }

    fn collect_doc_comments(&mut self) -> Option<(string::String, Span)> {
        let mut docs = Vec::new();
        let mut first_span: Option<Span> = None;

        while self.is(DocComment) {
            let token = self.current_token();
            if first_span.is_none() {
                first_span = Some(self.span_from_token(token));
            }
            docs.push(token.text.to_string());
            self.stream.consume();
            self.skip_comments();
        }

        if docs.is_empty() {
            None
        } else {
            Some((docs.join("\n"), first_span.unwrap()))
        }
    }

    fn expect_comma_or(&mut self, closing: TokenKind) {
        if self.is(Comma) || self.is(closing) || self.at_item_boundary() {
            self.advance_if(Comma);
            return;
        }

        self.track_error(
            format!("expected `,` or {}", closing),
            "Add a comma between elements.",
        );

        self.recover_to_comma_or(closing);
    }

    fn recover_to_comma_or(&mut self, closing: TokenKind) {
        while !self.at_eof() && !self.is(Comma) && !self.is(closing) && !self.at_recovery_boundary()
        {
            self.next();
        }

        self.advance_if(Comma);
    }

    fn at_eof(&self) -> bool {
        self.is(EOF)
    }

    fn at_range(&self) -> bool {
        matches!(self.current_token().kind, DotDot | DotDotEqual)
    }

    fn advance_if(&mut self, token_kind: TokenKind) -> bool {
        if self.is(token_kind) {
            self.next();
            return true;
        }

        false
    }

    fn is(&self, token_kind: TokenKind) -> bool {
        self.current_token().kind == token_kind
    }

    fn is_not(&self, token_kind: TokenKind) -> bool {
        if self.at_eof() {
            return false;
        }

        self.current_token().kind != token_kind
    }

    fn ensure(&mut self, token_kind: TokenKind) {
        if self.current_token().kind != token_kind {
            self.track_ensure_error(token_kind);
        }

        if self.at_eof() {
            return;
        }

        self.next();
    }

    fn ensure_in_place(&mut self, token_kind: TokenKind) -> bool {
        if self.is(token_kind) {
            self.next();
            return true;
        }

        self.track_ensure_error(token_kind);
        false
    }

    fn ensure_progress(&mut self, start_position: usize, closing: TokenKind) {
        if self.stream.position == start_position && self.is_not(closing) && !self.at_eof() {
            self.next();
        }
    }

    fn is_right_angle_like(&self) -> bool {
        matches!(self.current_token().kind, RightAngleBracket | ShiftRight)
    }

    fn advance_if_right_angle(&mut self) -> bool {
        if self.stream.consume_right_angle().is_some() {
            self.skip_comments();
            true
        } else {
            false
        }
    }

    fn span_from_token(&self, token: Token<'source>) -> Span {
        Span::new(self.file_id, token.byte_offset, token.byte_length)
    }

    fn span_from_offset(&self, start_byte_offset: u32) -> Span {
        let previous = self.stream.previous_code();
        let end_byte_offset = previous.byte_offset + previous.byte_length;
        let byte_length = end_byte_offset.saturating_sub(start_byte_offset);

        Span::new(self.file_id, start_byte_offset, byte_length)
    }

    fn scan_type_args(&self) -> Option<TypeArgsScan> {
        let mut position = 1; // 0 is <
        let mut depth = 1;
        let mut crossed_newline = false;

        loop {
            if position > MAX_LOOKAHEAD {
                return None;
            }
            crossed_newline |= self.newline_before_peek(position);
            match self.stream.peek_ahead(position).kind {
                LeftAngleBracket => depth += 1,
                RightAngleBracket if depth == 1 => {
                    return Some(TypeArgsScan {
                        end: position + 1,
                        crossed_newline,
                    });
                }
                RightAngleBracket => depth -= 1,
                ShiftRight if depth <= 2 => {
                    return Some(TypeArgsScan {
                        end: position + 1,
                        crossed_newline,
                    });
                }
                ShiftRight => depth -= 2,
                LeftParen => {
                    let mut paren_depth = 1;
                    position += 1;
                    while paren_depth > 0 {
                        if position > MAX_LOOKAHEAD {
                            return None;
                        }
                        crossed_newline |= self.newline_before_peek(position);
                        match self.stream.peek_ahead(position).kind {
                            LeftParen => paren_depth += 1,
                            RightParen => paren_depth -= 1,
                            EOF => return None,
                            _ => {}
                        }
                        position += 1;
                    }
                    continue;
                }
                EOF | Plus | Minus | Star | Slash | Percent | EqualDouble | NotEqual
                | AmpersandDouble | PipeDouble | Semicolon | LeftCurlyBrace | RightCurlyBrace
                | LeftSquareBracket | RightSquareBracket => return None,
                _ => {}
            }
            position += 1;
        }
    }

    fn opens_type_args(&self) -> bool {
        let Some(scan) = self.scan_type_args() else {
            return false;
        };

        let next = self.stream.peek_ahead(scan.end).kind;

        let call = next == LeftParen
            || (next == Dot
                && self.stream.peek_ahead(scan.end + 1).kind == Identifier
                && self.stream.peek_ahead(scan.end + 2).kind == LeftParen);

        call || (!scan.crossed_newline && self.ends_expression_at(scan.end))
    }

    fn ends_expression_at(&self, position: usize) -> bool {
        let mut position = position;
        while matches!(
            self.stream.peek_ahead(position).kind,
            Comment | DocComment | FileComment
        ) {
            position += 1;
        }

        self.newline_before_peek(position)
            || matches!(
                self.stream.peek_ahead(position).kind,
                EOF | Semicolon | RightCurlyBrace | RightParen | RightSquareBracket | Comma
            )
    }

    fn newline_before_peek(&self, position: usize) -> bool {
        let previous = self.stream.peek_ahead(position.saturating_sub(1));
        let from = (previous.byte_offset + previous.byte_length) as usize;
        let to = self.stream.peek_ahead(position).byte_offset as usize;

        from <= to && to <= self.source.len() && self.source[from..to].contains('\n')
    }

    fn has_block_after_struct(&self) -> bool {
        let mut depth = 1;
        let mut i = 0;
        while depth > 0 {
            i += 1;
            if i > MAX_LOOKAHEAD {
                return false;
            }
            let token = self.stream.peek_ahead(i);
            match token.kind {
                LeftCurlyBrace => depth += 1,
                RightCurlyBrace => depth -= 1,
                EOF => return false,
                _ => {}
            }
        }
        let after = self.stream.peek_ahead(i + 1);
        matches!(
            after.kind,
            LeftCurlyBrace
                | RightParen
                | EqualDouble
                | NotEqual
                | LeftAngleBracket
                | RightAngleBracket
                | LessThanOrEqual
                | GreaterThanOrEqual
                | AmpersandDouble
                | PipeDouble
                | Plus
                | Minus
                | Star
                | Slash
                | Percent
        )
    }

    fn is_struct_instantiation(&self, context: pratt::ExpressionContext) -> bool {
        let previous = self.stream.previous();
        if previous.kind != Identifier {
            return false;
        }

        let is_uppercase = previous.text.starts_with(|c: char| c.is_uppercase());
        let first_ahead = self.stream.peek_ahead(1);

        if first_ahead.kind == DotDot {
            return true;
        }

        if first_ahead.kind == RightCurlyBrace {
            if context.is_control_flow_header() {
                return is_uppercase && self.has_block_after_struct();
            }
            return is_uppercase;
        }

        if first_ahead.kind == Identifier {
            let second_ahead = self.stream.peek_ahead(2);
            return match second_ahead.kind {
                Colon => self.stream.peek_ahead(3).kind != Colon,
                Comma | RightCurlyBrace => {
                    if context.is_control_flow_header() {
                        is_uppercase && self.has_block_after_struct()
                    } else {
                        is_uppercase
                    }
                }
                _ => false,
            };
        }

        false
    }

    fn with_recursion<T>(&mut self, parse: impl FnOnce(&mut Self) -> T) -> Option<T> {
        let mut scope = self.enter_recursion()?;
        Some(parse(&mut scope))
    }

    fn enter_recursion(&mut self) -> Option<RecursionScope<'_, 'source>> {
        let previous_depth = self.depth;
        if self.depth >= MAX_DEPTH {
            let span = self.span_from_token(self.current_token());
            self.track_coded_error_at(
                span,
                "Nesting too deep",
                "nesting_too_deep",
                "too deeply nested",
                "Reduce nesting depth",
            );
            self.next();
            return None;
        }
        self.depth += 1;
        Some(RecursionScope {
            parser: self,
            previous_depth,
        })
    }

    fn deepen(&mut self) -> bool {
        if self.depth >= MAX_DEPTH {
            let span = self.span_from_token(self.current_token());
            self.track_coded_error_at(
                span,
                "Nesting too deep",
                "nesting_too_deep",
                "too deeply nested",
                "Reduce nesting depth",
            );
            return false;
        }
        self.depth += 1;
        true
    }

    fn too_many_errors(&self) -> bool {
        self.errors.len() - self.fixable_errors >= MAX_ERRORS
    }

    fn push_fixable_error(
        &mut self,
        mut error: ParseError,
        span: Span,
        content: impl Into<string::String>,
    ) {
        error.replacement = Some((span, content.into()));
        self.fixable_errors += 1;
        self.errors.push(error);
    }

    fn position(&self) -> u32 {
        self.current_token().byte_offset
    }

    fn at_sync_point(&self) -> bool {
        matches!(
            self.current_token().kind,
            Semicolon
                | RightCurlyBrace
                | RightParen
                | RightSquareBracket
                | Comma
                | Let
                | For
                | While
                | Loop
                | If
                | Match
                | Return
                | Break
                | Continue
                | Defer
                | Assert
                | Task
                | Try
                | Recover
                | Select
                | Function
                | Struct
                | Enum
                | Const
                | Impl
                | Interface
                | Type
                | Import
        )
    }

    fn can_start_annotation(&self) -> bool {
        matches!(
            self.current_token().kind,
            Identifier | Function | LeftParen | Integer | Mut
        )
    }

    fn can_recover_annotation(&self) -> bool {
        !self.at_recovery_boundary() && self.can_start_annotation()
    }

    fn at_recovery_boundary(&self) -> bool {
        if self.is(Function) {
            return self.at_function_declaration();
        }
        matches!(self.current_token().kind, DocComment | Hash | Pub) || self.at_item_boundary()
    }

    fn at_parameter_recovery_boundary(&self) -> bool {
        self.at_recovery_boundary() && self.stream.peek_ahead(1).kind != Colon
    }

    fn at_function_declaration(&self) -> bool {
        self.is(Function)
            && self.stream.peek_ahead(1).kind == Identifier
            && matches!(
                self.stream.peek_ahead(2).kind,
                LeftParen | LeftAngleBracket | Dot
            )
    }

    fn at_item_boundary(&self) -> bool {
        matches!(
            self.current_token().kind,
            Let | Function | Struct | Enum | Impl | Interface | Type | Const | Import
        )
    }

    fn at_match_arm_terminator(&self) -> bool {
        self.at_eof() || self.is(Comma) || self.is(RightCurlyBrace) || self.at_item_boundary()
    }

    fn resync_on_error(&mut self) {
        while !self.at_sync_point() && !self.at_eof() {
            self.next();
        }
    }

    fn track_error(&mut self, label: impl Into<string::String>, help: impl Into<string::String>) {
        let current = self.current_token();
        let span = Span::new(self.file_id, current.byte_offset, current.byte_length);
        self.track_error_at(span, label, help);
    }

    fn track_error_at(
        &mut self,
        span: Span,
        label: impl Into<string::String>,
        help: impl Into<string::String>,
    ) {
        self.track_coded_error_at(span, "Syntax error", "syntax_error", label, help);
    }

    fn track_coded_error(
        &mut self,
        title: impl Into<string::String>,
        code: &str,
        label: impl Into<string::String>,
        help: impl Into<string::String>,
    ) {
        let current = self.current_token();
        let span = Span::new(self.file_id, current.byte_offset, current.byte_length);
        self.track_coded_error_at(span, title, code, label, help);
    }

    fn track_coded_error_at(
        &mut self,
        span: Span,
        title: impl Into<string::String>,
        code: &str,
        label: impl Into<string::String>,
        help: impl Into<string::String>,
    ) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new(title, span, label)
            .parse_code(code)
            .help(help.into());

        self.errors.push(error);
    }

    fn error_angle_brackets_for_generics(&mut self, span: Span, help: impl Into<string::String>) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new(
            "Wrong brackets for type arguments",
            span,
            "use `<...>` for type args",
        )
        .parse_code("angle_brackets_for_generics")
        .help(help.into());

        self.errors.push(error);
    }

    fn error_var_initializer(&mut self, span: Span) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new("Unsupported `var` declaration", span, "not allowed")
            .parse_code("var_not_allowed")
            .help(
                "Use `const` for a primitive, or a function that returns the value, e.g. `fn origin() -> Point { ... }` for a composite",
            );

        self.errors.push(error);
    }

    fn error_import_alias_after_path(&mut self, span: Span, alias: &str, path: &str) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new(
            "Misplaced import alias",
            span,
            "import alias goes before the path",
        )
        .parse_code("import_alias_position")
        .help(format!(
            "Use Go-style alias syntax: `import {alias} \"{path}\"`"
        ));

        self.errors.push(error);
    }

    fn error_bare_multi_return(&mut self, span: Span, suggestion: &str) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new(
            "Multiple return values must be a tuple",
            span,
            "wrap these values in parentheses",
        )
        .parse_code("bare_multi_value_return")
        .help(format!(
            "To return multiple values, use a tuple: `{suggestion}`"
        ));

        self.errors.push(error);
    }

    fn error_match_arm_missing_comma(&mut self, span: Span) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new("Missing comma after match arm", span, "expected `,`")
            .parse_code("match_arm_missing_comma")
            .help("Match arms must be separated by commas, even when the body is a block.");

        self.errors.push(error);
    }

    fn error_map_literal_not_supported(&mut self, span: Span) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new("Invalid `Map` initialization", span, "invalid syntax")
            .parse_code("invalid_map_initialization")
            .help("To initialize a `Map`, use `Map.new<K, V>()` then `m[key] = value`");

        self.errors.push(error);
    }

    fn error_missing_initializer(&mut self, span: Span) {
        if self.too_many_errors() {
            return;
        }
        let error = ParseError::new(
            "Missing initializer",
            span,
            "annotated binding needs a value",
        )
        .parse_code("missing_initializer")
        .help("Bindings must be initialized");

        self.errors.push(error);
    }

    fn track_ensure_error(&mut self, expected_token: TokenKind) {
        if self.too_many_errors() {
            return;
        }
        let current = self.current_token();

        let error_code = match expected_token {
            Semicolon => "missing_semicolon",
            RightCurlyBrace => "unclosed_block",
            _ => "unexpected_token",
        };

        let span = Span::new(self.file_id, current.byte_offset, current.byte_length);
        let error = ParseError::new("Syntax error", span, format!("expected {}", expected_token))
            .parse_code(error_code);

        self.errors.push(error);
    }

    fn close_brace_span(&mut self, start: Token<'source>, error_anchor: Token<'source>) -> Span {
        if self.is(RightCurlyBrace) {
            let close = self.current_token();
            self.next();
            let end = close.byte_offset + close.byte_length;
            Span::new(
                self.file_id,
                start.byte_offset,
                end.saturating_sub(start.byte_offset),
            )
        } else {
            self.error_unclosed_block(&error_anchor);
            self.span_from_offset(start.byte_offset)
        }
    }

    fn error_unclosed_block(&mut self, open_brace: &Token) {
        let span = Span::new(self.file_id, open_brace.byte_offset, open_brace.byte_length);
        let error = ParseError::new("Unclosed block", span, "opening brace here")
            .parse_code("unclosed_block")
            .help("Add a closing `}`");

        self.errors.push(error);
    }

    fn error_tuple_arity(&mut self, arity: usize, span: Span) {
        let help = if arity == 0 {
            "Use `()` for unit type".to_string()
        } else if arity == 1 {
            "Use the type directly without wrapping in a tuple".to_string()
        } else {
            "For more than 5 elements, use a struct with named fields".to_string()
        };

        let error = ParseError::new(
            "Invalid tuple",
            span,
            format!("{}-element tuple not allowed", arity),
        )
        .parse_code("tuple_element_count")
        .help(help);

        self.errors.push(error);
    }

    fn error_duplicate_field_in_pattern(
        &mut self,
        field_name: &str,
        first_span: Span,
        second_span: Span,
    ) {
        let error = ParseError::new(
            "Duplicate field",
            first_span,
            format!("first use of `{}`", field_name),
        )
        .label(second_span, "used again")
        .parse_code("duplicate_field_in_pattern")
        .help("Remove the duplicate binding");

        self.errors.push(error);
    }

    fn error_duplicate_embed_parent(&mut self, first_span: Span, second_span: Span) {
        let error = ParseError::new("Duplicate embed", first_span, "first use")
            .label(second_span, "used again")
            .parse_code("duplicate_embed_parent")
            .help("Remove the duplicate parent");

        self.errors.push(error);
    }

    fn error_impl_interface_embed(&mut self, keyword_span: Span) {
        let error = ParseError::new(
            "Interface embedding uses `embed`",
            keyword_span,
            "write `embed` here",
        )
        .parse_code("impl_interface_embed")
        .help("Replace `impl` with `embed`. Interfaces embed other interfaces with `embed`");

        self.errors.push(error);
    }

    fn error_duplicate_struct_field(&mut self, name: &str, first_span: Span, second_span: Span) {
        let error = ParseError::new("Duplicate field", first_span, "first defined")
            .label(second_span, "defined again")
            .parse_code("duplicate_struct_field")
            .help(format!("Remove the duplicate field `{}`", name));

        self.errors.push(error);
    }

    fn error_duplicate_enum_variant(&mut self, name: &str, first_span: Span, second_span: Span) {
        let error = ParseError::new("Duplicate variant", first_span, "first defined")
            .label(second_span, "defined again")
            .parse_code("duplicate_enum_variant")
            .help(format!("Remove the duplicate variant `{}`", name));

        self.errors.push(error);
    }

    fn error_duplicate_interface_method(
        &mut self,
        name: &str,
        first_span: Span,
        second_span: Span,
    ) {
        let error = ParseError::new("Duplicate method", first_span, "first defined")
            .label(second_span, "defined again")
            .parse_code("duplicate_interface_method")
            .help(format!("Remove the duplicate method `{}`", name));

        self.errors.push(error);
    }

    fn error_float_pattern_not_allowed(&mut self, span: Span, float_text: &str) {
        let error = ParseError::new("Invalid pattern", span, "float literal not allowed here")
            .parse_code("float_pattern")
            .help(format!(
                "Use a guard instead: `x if x == {} =>`",
                float_text
            ));

        self.errors.push(error);
    }

    fn error_uppercase_binding(&mut self, span: Span) {
        let error = ParseError::new("Invalid binding name", span, "uppercase not allowed here")
            .parse_code("uppercase_binding")
            .help("Lowercase the binding");

        self.errors.push(error);
    }

    fn error_detached_doc_comment(&mut self, span: Span) {
        let error = ParseError::new("Unattached doc comment", span, "is detached")
            .parse_code("detached_doc_comment")
            .help(
                "Place doc comments `///` on the line above a symbol definition and file comments `//!` at the very top of the file",
            );

        self.errors.push(error);
    }

    fn error_split_file_comment(&mut self, span: Span) {
        let error = ParseError::new("Split file comment", span, "separated from the block above")
            .parse_code("split_file_comment")
            .help(
                "Remove the blank line, or write a bare `//!` line to keep a visible gap in the emitted header",
            );

        self.errors.push(error);
    }

    fn error_file_comment_build_constraint(&mut self, span: Span) {
        let error = ParseError::new(
            "Invalid file comment",
            span,
            "would become a Go build constraint",
        )
        .parse_code("file_comment_build_constraint")
        .help(
            "Reword the line so it does not start with `+build`. Emitted as a Go comment it would act as a legacy build constraint and exclude the generated file from builds",
        );

        self.errors.push(error);
    }

    fn error_misplaced_file_comment(&mut self) {
        let first = self.current_token();
        let mut last = first;

        while self.is(FileComment) {
            last = self.current_token();
            self.stream.consume();
            while self.is(Comment) {
                self.stream.consume();
            }
        }

        let length = last.byte_offset + last.byte_length - first.byte_offset;
        self.error_misplaced_file_comment_at(Span::new(self.file_id, first.byte_offset, length));
    }

    fn error_misplaced_file_comment_at(&mut self, span: Span) {
        let error = ParseError::new("Misplaced file comment", span, "not allowed here")
            .parse_code("misplaced_file_comment")
            .help(
                "Move this file comment to the very top of the file to document it, or use `///` to document the symbol below",
            );

        self.errors.push(error);
    }

    fn error_import_after_item(&mut self, statement: Span, path: Span) {
        let span = Span::new(
            statement.file_id,
            statement.byte_offset,
            path.end() - statement.byte_offset,
        );
        let error = ParseError::new("Misplaced import", span, "not allowed here")
            .parse_code("import_after_item")
            .help(
                "Move this import to the top of the file, or run `lis format` to hoist it. Imports must come before every other top-level item",
            );

        self.errors.push(error);
    }

    fn error_misplaced_pub(&mut self, span: Span, code: &str, help: &str) {
        let error = ParseError::new("Misplaced `pub`", span, "not allowed here")
            .parse_code(code)
            .help(help);

        self.errors.push(error);
    }

    fn error_misplaced_attribute(&mut self, span: Span) {
        let error = ParseError::new(
            "Attribute not supported on target",
            span,
            "nothing here can carry an attribute",
        )
        .parse_code("misplaced_attribute")
        .help("Remove the attribute, or move it onto an enum, struct, or function");

        self.errors.push(error);
    }

    fn error_interface_method_with_type_parameters(&mut self, span: Span, count: usize) {
        let label = if count == 1 {
            "type parameter not allowed"
        } else {
            "type parameters not allowed"
        };
        let error = ParseError::new("Invalid interface method", span, label)
            .parse_code("interface_method_with_type_parameters")
            .help(
                "Interface methods cannot have type parameters, because Go interfaces do not support generic methods",
            );

        self.errors.push(error);
    }

    fn error_leading_zero(&mut self) {
        let span = self.span_from_token(self.current_token());
        let error = ParseError::new(
            "Invalid number literal",
            span,
            "leading zero in integer literal",
        )
        .parse_code("number_leading_zero")
        .help("Prefix with `0o` for octal (e.g. `0o644`) or remove the leading zero");
        self.errors.push(error);
    }

    fn parse_integer_text(&mut self, text: &str) -> ast::Literal {
        self.parse_integer_text_with(text, false)
    }

    fn parse_expression_integer_text(&mut self, text: &str) -> ast::Literal {
        let leading_zero =
            text.len() > 1 && text.starts_with('0') && text.as_bytes()[1].is_ascii_digit();
        if constant::exceeds_u64(text) && !leading_zero {
            return ast::Literal::Integer {
                value: u64::MAX,
                text: Some(text.to_string()),
            };
        }
        self.parse_integer_text(text)
    }

    fn parse_integer_text_with(&mut self, text: &str, preserve_decimal_text: bool) -> ast::Literal {
        let clean = if text.contains('_') {
            Cow::Owned(text.replace('_', ""))
        } else {
            Cow::Borrowed(text)
        };

        let (n, is_decimal) = if clean.starts_with("0x") || clean.starts_with("0X") {
            let value = u64::from_str_radix(&clean[2..], 16).unwrap_or_else(|_| {
                self.track_coded_error(
                    "Literal out of range",
                    "literal_out_of_range",
                    format!("hex literal '{text}' is too large"),
                    "Maximum value is `0xFFFFFFFFFFFFFFFF`.",
                );
                0
            });
            (value, false)
        } else if clean.starts_with("0o") || clean.starts_with("0O") {
            let value = u64::from_str_radix(&clean[2..], 8).unwrap_or_else(|_| {
                self.track_coded_error(
                    "Literal out of range",
                    "literal_out_of_range",
                    format!("octal literal '{text}' is too large"),
                    "Maximum value is `0o1777777777777777777777`.",
                );
                0
            });
            (value, false)
        } else if clean.starts_with("0b") || clean.starts_with("0B") {
            let value = u64::from_str_radix(&clean[2..], 2).unwrap_or_else(|_| {
                self.track_coded_error(
                    "Literal out of range",
                    "literal_out_of_range",
                    format!("binary literal '{text}' is too large"),
                    "Value must fit in 64 bits.",
                );
                0
            });
            (value, false)
        } else if clean.len() > 1 && clean.starts_with('0') {
            self.error_leading_zero();
            (clean.parse().unwrap_or(0), false)
        } else {
            let value = clean.parse().unwrap_or_else(|_| {
                self.track_coded_error(
                    "Literal out of range",
                    "literal_out_of_range",
                    format!("integer literal '{text}' is too large"),
                    "Maximum value is `18446744073709551615`.",
                );
                0
            });
            (value, true)
        };

        let original_text = if is_decimal && !preserve_decimal_text {
            None
        } else {
            Some(text.to_string())
        };

        ast::Literal::Integer {
            value: n,
            text: original_text,
        }
    }

    fn unexpected_token(&mut self, ctx: &str) -> ast::Expression {
        let token = self.current_token();
        let token_descriptor = match token.kind {
            _ if !token.text.is_empty() => format!("`{}`", token.text),
            Semicolon => "end of line".to_string(),
            kind => kind.to_string(),
        };

        let span = Span::new(self.file_id, token.byte_offset, token.byte_length);

        let (label, error_code, help) = match ctx {
            "expr" => (
                format!("expected expression, found {}", token_descriptor),
                "expected_expression",
                None,
            ),
            "pattern" => (
                format!("unexpected {} in pattern", token_descriptor),
                "invalid_pattern",
                Some("Patterns include literals, variables, and destructuring."),
            ),
            "literal" => (
                format!("expected literal, found {}", token_descriptor),
                "expected_literal",
                Some("Literals include numbers, strings, characters, and booleans."),
            ),
            "top_item" if token.text == "trait" => (
                format!("unexpected {}", token_descriptor),
                "trait_unsupported",
                Some(
                    "Lisette uses `interface` in place of `trait`. Types automatically satisfy interfaces if they have the required methods.",
                ),
            ),
            "top_item" if token.text == "use" => (
                "unexpected syntax for import".to_string(),
                "use_unsupported",
                Some("Use `import` instead of `use` for imports: `import \"package/path\"`"),
            ),
            "top_item" if token.kind == Let => (
                "`let` is not allowed at the top level".to_string(),
                "top_level_let",
                Some(
                    "Use `const` for a primitive value. For a composite value, use a function that returns it, e.g. `fn origin() -> Point { ... }`",
                ),
            ),
            "top_item" => (
                "expected declaration".to_string(),
                "expected_declaration",
                Some(
                    "At the top level of a file, Lisette expects `fn`, `struct`, `enum`, `interface`, `impl`, `const`, `import`, or `type`.",
                ),
            ),
            _ => (
                format!("unexpected {}", token_descriptor),
                "unexpected_token",
                None,
            ),
        };

        let mut error = ParseError::new("Syntax error", span, label).parse_code(error_code);
        if let Some(help) = help {
            error = error.help(help);
        }

        if !self.too_many_errors() {
            self.errors.push(error);
        }

        self.resync_on_error();

        self.error_expression(span)
    }

    fn error_expression(&mut self, span: Span) -> ast::Expression {
        ast::Expression::Unit {
            id: self.next_expression_id(),
            ty: Type::error(ErrorReported::unchecked()),
            span,
        }
    }
}

fn is_go_build_constraint(text: &str) -> bool {
    text.split_whitespace().next() == Some("+build")
}

struct TokenStream<'source> {
    tokens: Vec<Token<'source>>,
    position: usize,
}

impl<'source> TokenStream<'source> {
    fn new(tokens: Vec<Token<'source>>) -> Self {
        debug_assert!(
            !tokens.is_empty(),
            "lexer must always produce at least an EOF token",
        );
        Self {
            tokens,
            position: 0,
        }
    }

    fn peek(&self) -> Token<'source> {
        self.tokens[self.position]
    }

    fn peek_ahead(&self, n: usize) -> Token<'source> {
        let last_index = self.tokens.len() - 1;
        let idx = self.position.saturating_add(n).min(last_index);
        self.tokens[idx]
    }

    fn read_keyword_as_qualifier(&mut self, keyword: &str) {
        for index in self.position..self.tokens.len().saturating_sub(1) {
            let next = self.tokens[index + 1];
            let token = &mut self.tokens[index];
            if token.text == keyword && next.kind == Dot && next.byte_offset == token.end_offset() {
                token.kind = Identifier;
            }
        }
    }

    fn previous(&self) -> Token<'source> {
        self.tokens[self.position.saturating_sub(1)]
    }

    fn previous_code(&self) -> Token<'source> {
        let mut index = self.position.saturating_sub(1);

        while index > 0 && matches!(self.tokens[index].kind, Comment | DocComment | FileComment) {
            index -= 1;
        }

        self.tokens[index]
    }

    fn consume(&mut self) -> Token<'source> {
        let token = self.tokens[self.position];
        if self.position + 1 < self.tokens.len() {
            self.position += 1;
        }
        token
    }

    fn consume_right_angle(&mut self) -> Option<Token<'source>> {
        let token = self.peek();
        match token.kind {
            RightAngleBracket => Some(self.consume()),
            ShiftRight => {
                let first = Token {
                    kind: RightAngleBracket,
                    text: ">",
                    byte_offset: token.byte_offset,
                    byte_length: 1,
                };
                let second = Token {
                    byte_offset: token.byte_offset + 1,
                    ..first
                };
                self.tokens[self.position] = first;
                self.tokens.insert(self.position + 1, second);
                Some(self.consume())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod import_order_tests {
    use super::IMPORT_AFTER_ITEM_CODE;
    use crate::ast::Expression;
    use crate::build_ast;

    fn codes(source: &str) -> Vec<String> {
        build_ast(source, 0)
            .errors
            .iter()
            .map(|error| error.code.clone())
            .collect()
    }

    #[test]
    fn imports_before_every_other_item_are_allowed() {
        for source in [
            "import \"go:fmt\"\nimport _ \"go:os\"\nimport alias \"go:io\"\nfn f() {}",
            "//! header\n\nimport \"go:fmt\"\n\nfn f() {}",
            "// note\nimport \"go:fmt\"\n\n/// docs\nfn f() {}",
            "import \"go:fmt\"\n\n#[test]\nfn f(t: T) {}",
            "import \"go:fmt\"",
        ] {
            assert!(codes(source).is_empty(), "for source: {source:?}");
        }
    }

    #[test]
    fn a_public_import_is_rejected() {
        for source in [
            "pub import \"go:fmt\"",
            "pub import _ \"go:fmt\"",
            "pub import alias \"go:fmt\"",
            "pub // note\nimport \"go:fmt\"",
            "import \"go:os\"\npub import \"go:fmt\"\nfn f() {}",
        ] {
            assert_eq!(
                codes(source),
                ["parse.pub_import"],
                "for source: {source:?}"
            );
        }
    }

    #[test]
    fn visibility_on_definitions_is_untouched() {
        for source in [
            "pub fn f() {}",
            "pub struct S {}",
            "pub enum E { A }",
            "pub const N: int = 1",
            "pub type T = int",
            "pub interface I {}",
        ] {
            assert!(codes(source).is_empty(), "for source: {source:?}");
        }
    }

    #[test]
    fn import_after_a_definition_is_rejected() {
        for source in [
            "fn f() {}\nimport \"go:fmt\"",
            "struct S {}\nimport _ \"go:fmt\"",
            "const N: int = 1\nimport alias \"go:fmt\"",
            "type T = int\nimport \"go:fmt\"",
            "import \"go:os\"\nfn f() {}\nimport \"go:fmt\"",
        ] {
            assert_eq!(
                codes(source),
                [IMPORT_AFTER_ITEM_CODE],
                "for source: {source:?}"
            );
        }
    }

    #[test]
    fn every_misplaced_import_is_reported() {
        let source = "fn f() {}\nimport \"go:fmt\"\nimport \"go:os\"";
        assert_eq!(
            codes(source),
            [IMPORT_AFTER_ITEM_CODE, IMPORT_AFTER_ITEM_CODE]
        );
    }

    #[test]
    fn a_misplaced_import_still_reaches_the_ast() {
        let result = super::Parser::lex_and_parse_file("fn f() {}\nimport \"go:fmt\"", 0);
        assert!(matches!(
            result.ast.last(),
            Some(Expression::PackageImport { .. })
        ));
    }

    #[test]
    fn a_parse_stopped_by_the_error_cap_is_truncated() {
        let mut source = String::from("fn f() {}\n");
        for index in 0..60 {
            source.push_str(&format!("import \"go:pkg{index}\"\n"));
        }
        source.push_str("fn last() {}\n");

        let result = super::Parser::lex_and_parse_file(&source, 0);
        assert!(result.truncated);
        assert!(!result.ast.iter().any(|item| matches!(
            item,
            Expression::Function { name, .. } if name == "last"
        )));
    }

    #[test]
    fn a_parse_that_reaches_the_end_is_not_truncated() {
        let result = super::Parser::lex_and_parse_file("fn f() {}\nimport \"go:fmt\"", 0);
        assert!(!result.truncated);
    }

    #[test]
    fn an_import_inside_a_block_keeps_its_own_error() {
        let source = "fn f() {\n  import \"go:fmt\"\n}";
        assert_eq!(codes(source), ["parse.nested_definition"]);
    }

    #[test]
    fn comments_between_imports_do_not_count_as_items() {
        let source = "import \"go:fmt\"\n// note\n\n// another note\nimport \"go:os\"\nfn f() {}";
        assert!(codes(source).is_empty());
    }
}

#[cfg(test)]
mod unexpected_token_tests {
    use crate::build_ast;

    #[test]
    fn inserted_semicolon_reads_as_end_of_line() {
        let source = "fn foo(a: int, b: int) -> int { a + b }\nfn main() {\n  let x = foo([]int(1), 2)\n  let y = 3\n}\n";
        let labels: Vec<String> = build_ast(source, 0)
            .errors
            .into_iter()
            .flat_map(|error| error.labels)
            .map(|(_, label)| label)
            .collect();
        assert!(
            labels
                .iter()
                .any(|label| label == "expected expression, found end of line"),
            "{labels:?}"
        );
        assert!(!labels.iter().any(|label| label.contains("Semicolon")));
    }
}

#[cfg(test)]
mod file_comment_tests {
    use crate::build_ast;

    fn file_comment(source: &str) -> Option<String> {
        let result = build_ast(source, 0);
        assert!(
            result.errors.is_empty(),
            "unexpected errors: {:?}",
            result.errors
        );
        result.file_comment
    }

    #[test]
    fn consecutive_lines_join_with_newlines() {
        assert_eq!(
            file_comment("//! a\n//! b\nfn f() {}").as_deref(),
            Some("a\nb")
        );
    }

    #[test]
    fn bare_line_contributes_empty_line() {
        assert_eq!(
            file_comment("//! a\n//!\n//! b\nfn f() {}").as_deref(),
            Some("a\n\nb")
        );
    }

    #[test]
    fn blank_line_between_runs_is_an_error() {
        for source in [
            "//! a\n\n//! b\n\nfn f() {}",
            "//! a\r\n\r\n//! b\r\n\r\nfn f() {}",
            "//! a\n//!\n\n//! b\nfn f() {}",
        ] {
            let result = build_ast(source, 0);
            let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
            assert_eq!(
                codes,
                ["parse.split_file_comment"],
                "for source: {source:?}"
            );
        }
    }

    #[test]
    fn anything_before_the_block_is_rejected() {
        for source in ["\n//! a\nfn f() {}", " //! a\nfn f() {}"] {
            let result = build_ast(source, 0);
            let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
            assert_eq!(
                codes,
                ["parse.misplaced_file_comment"],
                "for source: {source:?}"
            );
        }
    }

    #[test]
    fn blank_lines_after_the_block_are_allowed() {
        assert_eq!(
            file_comment("//! a\n//! b\n\n\nfn f() {}").as_deref(),
            Some("a\nb")
        );
    }

    #[test]
    fn leading_comment_makes_the_header_misplaced() {
        let result = build_ast("// leading\n//! too late\nfn f() {}", 0);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, ["parse.misplaced_file_comment"]);
    }

    #[test]
    fn interleaved_comment_ends_the_block() {
        let result = build_ast("//! a\n// note\n//! b\nfn f() {}", 0);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, ["parse.misplaced_file_comment"]);
    }

    #[test]
    fn comment_after_the_block_is_allowed() {
        assert_eq!(
            file_comment("//! a\n\n// section note\nfn f() {}").as_deref(),
            Some("a")
        );
    }

    #[test]
    fn file_without_header_has_no_file_comment() {
        assert_eq!(file_comment("fn f() {}"), None);
    }

    #[test]
    fn header_without_items_is_valid() {
        assert_eq!(
            file_comment("//! header only").as_deref(),
            Some("header only")
        );
    }

    #[test]
    fn header_before_doc_commented_item() {
        let result = build_ast("//! header\n/// item doc\nfn f() {}", 0);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        assert_eq!(result.file_comment.as_deref(), Some("header"));
    }

    #[test]
    fn misplaced_file_comment_reports_one_error_per_run() {
        let result = build_ast("fn f() {}\n//! a\n//! b\nfn g() {}", 0);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(codes, ["parse.misplaced_file_comment"]);
    }

    #[test]
    fn build_constraint_lines_are_rejected() {
        for source in [
            "//!+build ignore\nfn f() {}",
            "//! +build ignore\nfn f() {}",
            "//!  \t+build linux\nfn f() {}",
            "//! +build\nfn f() {}",
            "//! +build ignore\r\nfn f() {}",
            "//! +build\r\nfn f() {}",
            "//!\u{00A0}+build ignore\nfn f() {}",
            "//! +build\u{00A0}ignore\nfn f() {}",
            "//! +build\u{3000}ignore\nfn f() {}",
        ] {
            let result = build_ast(source, 0);
            let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
            assert_eq!(
                codes,
                ["parse.file_comment_build_constraint"],
                "for source: {source:?}"
            );
        }
    }

    #[test]
    fn build_constraint_lookalikes_are_allowed() {
        for source in [
            "//! +buildx tag\nfn f() {}",
            "//! use +build wisely\nfn f() {}",
            "//! +builder pattern\nfn f() {}",
        ] {
            let result = build_ast(source, 0);
            assert!(result.errors.is_empty(), "for source: {source:?}");
        }
    }
}
