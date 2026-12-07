use ecow::EcoString;
use rustc_hash::FxHashMap;

use super::pratt::ExpressionContext;
use super::strings::cook_string_contents;
use super::{MAX_TUPLE_ARITY, ParamMode, ParseError, Parser};
use crate::ast::{
    Annotation, Attribute, BinaryOperator, Binding, CallTypeArguments, Expression,
    FormatStringPart, FunctionBody, IdentifierResolution, ImportAlias, LetMode, Literal, SelectArm,
    Span, StructCallResolution, StructFieldAssignment, StructSpread, UnaryOperator, Visibility,
};
use crate::lex::Token;
use crate::lex::TokenKind::{self, *};
use crate::program::{DotAccessResolution, suggested_import_alias, unaliased_binding_name};
use crate::types::Type;
use std::collections::HashMap;
use std::string;

#[derive(Clone, Copy)]
enum GoMakeKind {
    Slice,
    Channel,
    Map,
}

impl<'source> Parser<'source> {
    pub(crate) fn parse_expression(&mut self) -> Expression {
        self.parse_expression_in(ExpressionContext::Normal)
    }

    pub(crate) fn parse_control_flow_header(&mut self) -> Expression {
        self.parse_expression_in(ExpressionContext::ControlFlowHeader)
    }

    fn parse_expression_in(&mut self, context: ExpressionContext) -> Expression {
        if let Some(result) = self.with_recursion(|parser| parser.pratt_parse(0, context)) {
            return result;
        }
        let span = self.span_from_token(self.current_token());
        self.resync_on_error();
        self.error_expression(span)
    }

    pub(super) fn parse_atomic_expression(&mut self, context: ExpressionContext) -> Expression {
        if self.keyword_in_value_position() {
            return self.recover_keyword_as_identifier();
        }

        match self.current_token().kind {
            Integer | Imaginary | Boolean | Char | String | RawString | Float => {
                self.parse_literal()
            }
            FormatStringStart => self.parse_format_string(),
            LeftParen => self.parse_parenthesized_expression(),
            LeftCurlyBrace => self.parse_block_expression(),
            LeftSquareBracket => self.parse_slice_literal(),
            Identifier => self.parse_identifier(),
            Function if self.stream.peek_ahead(1).kind == LeftParen => {
                self.parse_fn_as_lambda_recovery()
            }
            Function => self.parse_function(None, vec![], ParamMode::Strict),
            Match => self.parse_match(),
            If => self.parse_if(),
            Pipe | PipeDouble => self.parse_lambda(),
            Task => self.parse_task(),
            Defer => self.parse_defer(),
            Try => self.parse_try_block(),
            Recover => self.parse_recover_block(),
            Select => self.parse_select(),
            Loop => self.parse_loop(),
            Return => self.parse_return(false),
            Break => self.parse_break(),
            Continue => self.parse_continue(),
            DotDot | DotDotEqual => self.parse_range(None, self.current_token(), context),

            LeftAngleBracket
                if self.stream.peek_ahead(1).kind == Minus
                    && self.current_token().byte_offset + self.current_token().byte_length
                        == self.stream.peek_ahead(1).byte_offset =>
            {
                let start = self.current_token();
                let span = Span::new(self.file_id, start.byte_offset, start.byte_length + 1);
                self.track_coded_error_at(
                    span,
                    "Go-style channel receive",
                    "go_channel_receive",
                    "`<-` is not an operator",
                    "Use `select { let v = ch.receive() => ... }` to receive from a channel",
                );
                self.resync_on_error();
                self.error_expression(span)
            }

            Backtick => self.recover_unexpected_backtick(),

            _ => self.unexpected_token("expr"),
        }
    }

    pub(super) fn parse_range(
        &mut self,
        start: Option<Box<Expression>>,
        span_start: Token<'source>,
        context: ExpressionContext,
    ) -> Expression {
        if matches!(start.as_deref(), Some(Expression::Range { .. })) {
            self.track_coded_error(
                "Chained range",
                "chained_range",
                "a range cannot start a range",
                "Chained range operators are not supported",
            );
        }

        let inclusive = self.is(DotDotEqual);

        self.next();

        let has_end = !matches!(
            self.current_token().kind,
            RightCurlyBrace
                | RightSquareBracket
                | RightParen
                | LeftCurlyBrace
                | Semicolon
                | Comma
                | EOF
        );

        if inclusive && !has_end {
            self.track_error(
                "expected end value",
                "Inclusive ranges require an end value.",
            );
        }

        let end = if has_end {
            Some(Box::new(self.parse_range_end(context)))
        } else {
            None
        };

        Expression::Range {
            id: self.next_expression_id(),
            start,
            end,
            inclusive,
            ty: Type::uninferred(),
            span: self.span_from_offset(span_start.byte_offset),
        }
    }

    fn parse_literal(&mut self) -> Expression {
        let start = self.current_token();

        let literal = match self.current_token().kind {
            Integer => {
                let text = self.current_token().text;
                let literal = self.parse_expression_integer_text(text);
                self.next();
                literal
            }
            Float => {
                let raw = self.current_token().text;
                let cleaned = raw.replace('_', "");
                let f: f64 = cleaned.parse().unwrap_or_else(|_| {
                    self.track_coded_error(
                        "Literal out of range",
                        "literal_out_of_range",
                        format!("float literal '{}' is out of range", raw),
                        "Value must be a valid 64-bit floating point number.",
                    );
                    0.0
                });
                let text = if raw.contains('e') || raw.contains('E') || raw.contains('_') {
                    Some(raw.to_string())
                } else {
                    None
                };
                self.next();
                Literal::Float { value: f, text }
            }
            Imaginary => {
                let text = self.current_token().text;
                let coef: f64 = text[..text.len() - 1]
                    .replace('_', "")
                    .parse()
                    .unwrap_or_else(|_| {
                        self.track_coded_error(
                            "Literal out of range",
                            "literal_out_of_range",
                            format!("imaginary literal '{}' is out of range", text),
                            "Value must be a valid 64-bit floating point number.",
                        );
                        0.0
                    });
                self.next();
                Literal::Imaginary(coef)
            }
            Boolean => {
                let b = self.current_token().text == "true";
                self.next();
                Literal::Boolean(b)
            }
            String => {
                let s = self.current_token().text;
                self.next();
                let s_stripped = if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
                    &s[1..s.len() - 1]
                } else {
                    debug_assert!(false, "lexer produced String token without quotes: {:?}", s);
                    s
                };
                Literal::String {
                    value: cook_string_contents(s_stripped),
                    raw: false,
                }
            }
            RawString => {
                let s = self.current_token().text;
                self.next();
                let s_stripped = if s.len() >= 3 && s.starts_with("r\"") && s.ends_with('"') {
                    &s[2..s.len() - 1]
                } else if s.len() >= 2 && s.starts_with("r\"") {
                    // unterminated raw string, strip prefix only
                    &s[2..]
                } else {
                    debug_assert!(
                        false,
                        "lexer produced RawString token without prefix: {:?}",
                        s
                    );
                    s
                };
                Literal::String {
                    value: cook_string_contents(s_stripped),
                    raw: true,
                }
            }
            Char => {
                let c = self.current_token().text;
                self.next();
                let c_stripped = if c.len() >= 2 && c.starts_with('\'') && c.ends_with('\'') {
                    &c[1..c.len() - 1]
                } else {
                    debug_assert!(false, "lexer produced Char token without quotes: {:?}", c);
                    c
                };
                Literal::Char(c_stripped.to_string())
            }
            _ => return self.unexpected_token("literal"),
        };

        Expression::Literal {
            id: self.next_expression_id(),
            literal,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_slice_literal(&mut self) -> Expression {
        let start = self.current_token();
        let (expressions, _) =
            self.collect_delimited_expressions(LeftSquareBracket, RightSquareBracket);

        Expression::Literal {
            id: self.next_expression_id(),
            literal: Literal::Slice(expressions),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_identifier(&mut self) -> Expression {
        let start = self.current_token();
        let text = self.current_token().text;

        if text == "go" {
            let next = self.stream.peek_ahead(1).kind;
            if next == LeftCurlyBrace || next == Identifier {
                self.track_coded_error(
                    "Go-style `go` statement",
                    "go_statement",
                    "`go` is not a keyword",
                    "Use `task { ... }` or `task my_function()` to spawn a concurrent task.",
                );
            }
        }

        self.ensure(Identifier);

        if let Some(recovered) = self.try_macro_call(text, start.byte_offset) {
            return recovered;
        }

        let span = self.span_from_offset(start.byte_offset);
        Expression::Identifier {
            id: self.next_expression_id(),
            value: text.into(),
            ty: Type::uninferred(),
            span,
            name_span: span,
            resolution: IdentifierResolution::Unresolved,
        }
    }

    /// Recovers `name!(...)` or `name![...]` as one error, not as `name` then `!(...)`.
    pub(super) fn try_macro_call(&mut self, name: &str, start_offset: u32) -> Option<Expression> {
        let bang = self.current_token();
        let open = self.stream.peek_ahead(1);
        let close = match open.kind {
            LeftParen => RightParen,
            LeftSquareBracket => RightSquareBracket,
            _ => return None,
        };
        let name_end = start_offset + name.len() as u32;
        if bang.kind != Bang
            || bang.byte_offset != name_end
            || open.byte_offset != bang.end_offset()
        {
            return None;
        }

        let help = match name {
            "println" | "print" | "eprintln" | "eprint" => {
                "Use `fmt.Println(...)` after `import \"go:fmt\"`. Interpolate with an f-string, e.g. `fmt.Println(f\"{x}\")`"
            }
            "format" => "Use an f-string, e.g. `f\"{x}\"`",
            "vec" => "Use a slice literal, e.g. `[1, 2, 3]`",
            "panic" => "Call the `panic` function, e.g. `panic(\"something went wrong\")`",
            "assert" => "Remove the `!`. `assert` is a statement, e.g. `assert a == b`",
            "assert_eq" | "assert_ne" => "Use the `assert` statement, e.g. `assert a == b`",
            _ => "Call a function. Lisette has no macros",
        };
        let span = Span::new(self.file_id, start_offset, bang.end_offset() - start_offset);
        if !self.too_many_errors() {
            self.errors.push(
                ParseError::new("Unsupported macro call", span, "Lisette has no macros")
                    .parse_code("macro_call")
                    .help(help),
            );
        }

        self.next();
        self.consume_balanced(open.kind, close);

        Some(self.error_expression(self.span_from_offset(start_offset)))
    }

    pub(crate) fn parse_struct_call(&mut self, expression: Expression) -> Expression {
        let name = self.make_expression_name(&expression);
        let name_span = expression.get_span();
        let start_offset = name_span.byte_offset; // Start from the name, not the brace

        self.ensure(LeftCurlyBrace);

        let mut field_assignments = vec![];
        let mut spread = StructSpread::None;
        let mut seen_fields: FxHashMap<EcoString, Span> = FxHashMap::default();

        while self.is_not(RightCurlyBrace) {
            if self.is(DotDot) {
                if spread.is_some() {
                    self.track_coded_error(
                        "Misplaced spread",
                        "misplaced_spread",
                        "spread must be last",
                        "Move the `..spread` to the end of the struct.",
                    );
                    break;
                }

                let dotdot_token = self.current_token();
                let dotdot_span = self.span_from_token(dotdot_token);
                self.ensure(DotDot);

                if self.is(RightCurlyBrace) || self.is(Comma) {
                    spread = StructSpread::Autofill { span: dotdot_span };
                } else {
                    spread = StructSpread::From(Box::new(self.parse_expression()));
                }

                self.expect_comma_or(RightCurlyBrace);
                continue;
            }

            if spread.is_some() {
                self.track_coded_error("Misplaced spread", "misplaced_spread", "field after spread", "Move explicit fields before the spread. The `..spread` must be the last element in a struct expression.");
                break;
            }

            let field_name_token = self.current_token();
            let field_name_span = self.span_from_token(field_name_token);
            let field_name = self.read_identifier();

            if let Some(first_span) = seen_fields.get(&field_name) {
                self.error_duplicate_struct_field(&field_name, *first_span, field_name_span);
            } else {
                seen_fields.insert(field_name.clone(), field_name_span);
            }

            let field_value = if self.advance_if(Colon) {
                self.parse_expression()
            } else {
                let span = self.span_from_offset(field_name_token.byte_offset);
                Expression::Identifier {
                    id: self.next_expression_id(),
                    value: field_name.clone(),
                    ty: Type::uninferred(),
                    span,
                    name_span: span,
                    resolution: IdentifierResolution::Unresolved,
                }
            };

            field_assignments.push(StructFieldAssignment {
                name: field_name,
                name_span: field_name_span,
                value: Box::new(field_value),
            });

            self.expect_comma_or(RightCurlyBrace);
        }

        self.ensure(RightCurlyBrace);

        Expression::StructCall {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            name,
            name_span,
            field_assignments,
            spread,
            resolution: StructCallResolution::Unresolved,
            span: self.span_from_offset(start_offset),
        }
    }

    pub(crate) fn parse_index_expression(&mut self, expression: Expression) -> Expression {
        let start_offset = expression.get_span().byte_offset;

        self.ensure(LeftSquareBracket);

        let index_start = self.current_token();
        let lower = if self.is(Colon) {
            None
        } else {
            Some(Box::new(self.parse_expression()))
        };

        let mut from_colon_syntax = false;
        let index = if self.is(Colon) {
            from_colon_syntax = true;
            self.next();
            let upper = if self.is(RightSquareBracket) {
                None
            } else {
                Some(Box::new(self.parse_expression()))
            };
            Expression::Range {
                id: self.next_expression_id(),
                start: lower,
                end: upper,
                inclusive: false,
                ty: Type::uninferred(),
                span: self.span_from_offset(index_start.byte_offset),
            }
        } else {
            *lower.expect("non-colon index must have a lower expression")
        };

        self.ensure(RightSquareBracket);

        Expression::IndexedAccess {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            expression: expression.into(),
            index: index.into(),
            span: self.span_from_offset(start_offset),
            from_colon_syntax,
        }
    }

    pub(crate) fn parse_function_call(
        &mut self,
        expression: Expression,
        raw_type_args: Vec<Annotation>,
    ) -> Expression {
        let start_offset = expression.get_span().byte_offset;

        if raw_type_args.is_empty()
            && matches!(&expression, Expression::Identifier { value, resolution: IdentifierResolution::Unresolved, .. } if value == "make")
            && let Some(recovered) = self.try_go_make_shim(&expression)
        {
            return recovered;
        }

        let (args, spread) = self.collect_call_args();

        Expression::Call {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            expression: expression.into(),
            args,
            spread: spread.map(Box::new),
            type_arguments: CallTypeArguments::unresolved(raw_type_args),
            span: self.span_from_offset(start_offset),
        }
    }

    pub(crate) fn recover_call_missing_parens(
        &mut self,
        expression: Expression,
        raw_type_args: Vec<Annotation>,
    ) -> Expression {
        let start_offset = expression.get_span().byte_offset;
        let span = self.span_from_offset(start_offset);
        let called = self.source
            [span.byte_offset as usize..(span.byte_offset + span.byte_length) as usize]
            .trim_end();

        if !self.too_many_errors() {
            let label = if raw_type_args.len() == 1 {
                "expected `()` after type argument"
            } else {
                "expected `()` after type arguments"
            };

            self.errors.push(
                ParseError::new("Missing call parentheses", span, label)
                    .parse_code("call_missing_parens")
                    .help(format!("Add parentheses to call it: `{called}()`")),
            );
        }

        Expression::Call {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            expression: expression.into(),
            args: vec![],
            spread: None,
            type_arguments: CallTypeArguments::unresolved(raw_type_args),
            span,
        }
    }

    fn try_go_make_shim(&mut self, callee: &Expression) -> Option<Expression> {
        let kind = self.classify_go_make()?;
        let help = match (kind, self.scan_go_make_args()) {
            (GoMakeKind::Slice, 0) => "Use `Slice.new<T>()` for an empty slice.",
            (GoMakeKind::Slice, 1) => "Use `Slice.make<T>(n)` for a zero-filled slice.",
            (GoMakeKind::Slice, _) => {
                "For `make([]T, 0, c)` use `Slice.new<T>().reserve(c)`. For a nonzero length, use `Slice.make<T>(n)` and `reserve` the extra capacity."
            }
            (GoMakeKind::Channel, 0) => "Use `Channel.new<T>()`.",
            (GoMakeKind::Channel, _) => "Use `Channel.buffered<T>(n)`.",
            (GoMakeKind::Map, _) => "Use `Map.new<K, V>()`.",
        };

        let span = callee.get_span();
        if !self.too_many_errors() {
            self.errors.push(
                ParseError::new(
                    "Unsupported `make` call",
                    span,
                    "Lisette has no `make` builtin",
                )
                .parse_code("go_make_builtin")
                .help(help),
            );
        }

        self.consume_balanced(LeftParen, RightParen);

        Some(self.error_expression(self.span_from_offset(span.byte_offset)))
    }

    fn classify_go_make(&self) -> Option<GoMakeKind> {
        let first = self.stream.peek_ahead(1);
        let second = self.stream.peek_ahead(2);

        if first.kind == LeftSquareBracket
            && second.kind == RightSquareBracket
            && self.stream.peek_ahead(3).kind == Identifier
        {
            return Some(GoMakeKind::Slice);
        }

        if first.kind == Identifier && first.text == "chan" && second.kind == Identifier {
            return Some(GoMakeKind::Channel);
        }

        if first.kind == Identifier
            && first.text == "map"
            && second.kind == LeftSquareBracket
            && self.go_map_type_has_value()
        {
            return Some(GoMakeKind::Map);
        }

        None
    }

    fn go_map_type_has_value(&self) -> bool {
        let mut offset = 2;
        let mut depth = 0usize;
        loop {
            match self.stream.peek_ahead(offset).kind {
                EOF => return false,
                LeftSquareBracket => depth += 1,
                RightSquareBracket => {
                    depth -= 1;
                    if depth == 0 {
                        return self.stream.peek_ahead(offset + 1).kind == Identifier;
                    }
                }
                _ => {}
            }
            offset += 1;
        }
    }

    fn scan_go_make_args(&self) -> usize {
        let mut offset = 1;
        let mut paren = 1usize;
        let mut bracket = 0usize;
        let mut commas = 0usize;
        loop {
            match self.stream.peek_ahead(offset).kind {
                EOF => break,
                LeftParen => paren += 1,
                RightParen => {
                    paren -= 1;
                    if paren == 0 {
                        break;
                    }
                }
                LeftSquareBracket => bracket += 1,
                RightSquareBracket => bracket = bracket.saturating_sub(1),
                Comma if paren == 1 && bracket == 0 => commas += 1,
                _ => {}
            }
            offset += 1;
        }
        commas
    }

    fn consume_balanced(&mut self, open: TokenKind, close: TokenKind) {
        let mut depth = 0usize;
        while !self.at_eof() {
            let kind = self.current_token().kind;
            self.next();
            if kind == open {
                depth += 1;
            } else if kind == close {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
        }
    }

    fn collect_call_args(&mut self) -> (Vec<Expression>, Option<Expression>) {
        self.ensure(LeftParen);
        let mut args = vec![];

        while !self.at_eof() && !self.is(RightParen) {
            if self.handle_fn_as_lambda_in_call(&mut args) {
                continue;
            }
            if self.at_item_boundary()
                && !matches!(self.stream.peek_ahead(1).kind, RightParen | Comma)
            {
                break;
            }
            let start_position = self.stream.position;
            let arg = self.parse_expression();
            if self.at_item_boundary() {
                self.ensure_progress(start_position, RightParen);
            }
            if self.is(Ellipsis) {
                self.next();
                self.expect_comma_or(RightParen);
                if !self.is(RightParen) && !self.at_eof() {
                    self.track_coded_error(
                        "Misplaced spread",
                        "misplaced_spread",
                        "argument after spread",
                        "The `spread...` must be the last argument in the call.",
                    );
                    while !self.at_eof() && !self.is(RightParen) {
                        self.next();
                    }
                }
                self.advance_if(RightParen);
                return (args, Some(arg));
            }
            args.push(arg);
            self.expect_comma_or(RightParen);
        }

        self.advance_if(RightParen);
        (args, None)
    }

    fn handle_fn_as_lambda_in_call(&mut self, args: &mut Vec<Expression>) -> bool {
        if !(self.is(Function) && self.stream.peek_ahead(1).kind == LeftParen) {
            return false;
        }
        let span = self.track_fn_as_lambda_error();
        self.next(); // discard the rejected `fn`, which is itself a recovery anchor
        self.resync_on_error();
        args.push(self.error_expression(span));
        true
    }

    fn parse_fn_as_lambda_recovery(&mut self) -> Expression {
        let start = self.current_token();
        self.track_fn_as_lambda_error();

        self.ensure(Function);
        let params = self.parse_function_params(ParamMode::Strict);
        let return_annotation = self.parse_function_return_annotation();

        let body = if self.is(LeftCurlyBrace) {
            self.parse_block_expression()
        } else {
            self.error_expression(self.span_from_offset(start.byte_offset))
        };

        Expression::Lambda {
            id: self.next_expression_id(),
            params,
            return_annotation,
            body: body.into(),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn track_fn_as_lambda_error(&mut self) -> Span {
        let start = self.current_token();
        let span = Span::new(self.file_id, start.byte_offset, start.byte_length + 1);
        let error = ParseError::new("`fn` used as a lambda", span, "expected a lambda")
            .parse_code("fn_as_lambda")
            .help("Use a lambda instead: `|x| x * 2`");
        self.errors.push(error);
        span
    }

    pub(crate) fn parse_type_args(&mut self) -> Vec<Annotation> {
        self.ensure(LeftAngleBracket);

        let mut type_args = vec![];

        loop {
            if self.at_eof() {
                break;
            }

            // A turbofish arg is a type or an integer size (the `N` in `Array.new<T, N>()`).
            if self.at_size_position_value() {
                type_args.push(self.parse_size_type_arg());
            } else {
                type_args.push(self.parse_annotation());
            }

            if self.is_right_angle_like() {
                break;
            }

            self.ensure(Comma);
        }

        if !self.advance_if_right_angle() {
            self.ensure(RightAngleBracket);
        }

        type_args
    }

    pub(crate) fn parse_binary_operator(&mut self) -> BinaryOperator {
        let operator = match self.current_token().kind {
            Plus => BinaryOperator::Addition,
            Minus => BinaryOperator::Subtraction,
            Star => BinaryOperator::Multiplication,
            Slash => BinaryOperator::Division,
            Ampersand => BinaryOperator::BitwiseAnd,
            Pipe => BinaryOperator::BitwiseOr,
            Caret => BinaryOperator::BitwiseXor,
            AndNot => BinaryOperator::BitwiseAndNot,
            ShiftLeft => BinaryOperator::ShiftLeft,
            ShiftRight => BinaryOperator::ShiftRight,
            LeftAngleBracket => BinaryOperator::LessThan,
            LessThanOrEqual => BinaryOperator::LessThanOrEqual,
            RightAngleBracket => BinaryOperator::GreaterThan,
            GreaterThanOrEqual => BinaryOperator::GreaterThanOrEqual,
            Percent => BinaryOperator::Remainder,
            EqualDouble => BinaryOperator::Equal,
            NotEqual => BinaryOperator::NotEqual,
            AmpersandDouble => BinaryOperator::And,
            PipeDouble => BinaryOperator::Or,
            Pipeline => BinaryOperator::Pipeline,

            _ => {
                self.track_error(format!(
                    "expected binary operator, found {}",
                    self.current_token().kind
                ), "Binary operators: `+`, `-`, `*`, `/`, `%`, `&`, `|`, `^`, `&^`, `<<`, `>>`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `&&`, `||`.");
                BinaryOperator::Addition // meaningless fallback
            }
        };

        self.next();

        operator
    }

    fn parse_parenthesized_expression(&mut self) -> Expression {
        let start = self.current_token();

        let (expressions, has_trailing_comma) =
            self.collect_delimited_expressions(LeftParen, RightParen);
        let span = self.span_from_offset(start.byte_offset);

        match expressions.len() {
            0 => Expression::Unit {
                id: self.next_expression_id(),
                ty: Type::uninferred(),
                span,
            },
            1 => {
                if has_trailing_comma {
                    self.error_tuple_arity(1, span);
                }
                let expression = expressions.into_iter().next().expect("len is 1");
                Expression::Paren {
                    id: self.next_expression_id(),
                    ty: Type::uninferred(),
                    expression: expression.into(),
                    span,
                }
            }
            n => {
                if n > MAX_TUPLE_ARITY {
                    self.error_tuple_arity(n, span);
                }
                Expression::Tuple {
                    id: self.next_expression_id(),
                    ty: Type::uninferred(),
                    elements: expressions,
                    span,
                }
            }
        }
    }

    pub(crate) fn parse_try(&mut self, expression: Expression) -> Expression {
        let start_offset = expression.get_span().byte_offset;

        self.ensure(QuestionMark);

        Expression::Propagate {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            expression: expression.into(),
            span: self.span_from_offset(start_offset),
        }
    }

    fn parse_lambda(&mut self) -> Expression {
        let start = self.current_token();

        let params = if self.is(Pipe) {
            self.parse_lambda_params()
        } else {
            self.next();
            vec![]
        };

        let has_return_type = self.is(Arrow);
        let return_annotation = if has_return_type {
            self.next();
            self.parse_annotation()
        } else {
            Annotation::Unknown
        };

        if has_return_type && self.current_token().kind != LeftCurlyBrace {
            self.track_coded_error(
                "Lambda return type without a block",
                "lambda_return_type_without_block",
                "needs a block body",
                "A lambda with a return type requires a block body",
            );
        }

        let body = self.parse_expression();

        Expression::Lambda {
            id: self.next_expression_id(),
            params,
            return_annotation,
            body: body.into(),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_block_expression(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(LeftCurlyBrace);

        if self.looks_like_map_literal() {
            let key_span = self.span_from_token(self.current_token());
            self.consume_to_matching_close_brace();
            self.error_map_literal_not_supported(key_span);
            return Expression::Block {
                id: self.next_expression_id(),
                ty: Type::uninferred(),
                items: vec![],
                span: self.span_from_offset(start.byte_offset),
            };
        }

        let (items, span) = self.parse_braced_items(start, start);

        Expression::Block {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            items,
            span,
        }
    }

    fn parse_braced_items(
        &mut self,
        span_start: Token<'source>,
        opening_brace: Token<'source>,
    ) -> (Vec<Expression>, Span) {
        if let Some(result) = self.with_recursion(|parser| {
            let mut items = vec![];
            while parser.is_not(RightCurlyBrace) && !parser.too_many_errors() {
                let position = parser.position();
                let item = parser.parse_block_item();
                parser.advance_if(Semicolon);
                items.push(item);
                if parser.position() == position {
                    parser.next();
                }
            }
            let span = parser.close_brace_span(span_start, opening_brace);
            (items, span)
        }) {
            return result;
        }

        let span = self.span_from_token(self.current_token());
        self.consume_to_matching_close_brace();
        (vec![], span)
    }

    pub(crate) fn parse_function_params(&mut self, mode: ParamMode) -> Vec<Binding> {
        self.ensure(LeftParen);

        let mut params = vec![];

        while self.is_not(RightParen) && !self.at_parameter_recovery_boundary() {
            params.push(self.parse_binding_with_type(mode, params.is_empty()));
            if self.at_parameter_recovery_boundary() {
                break;
            }
            self.expect_comma_or(RightParen);
        }

        self.ensure_in_place(RightParen);

        params
    }

    fn parse_lambda_params(&mut self) -> Vec<Binding> {
        self.ensure(Pipe);

        let mut params = vec![];

        while self.is_not(Pipe) {
            let mut_span = self.parse_mut_span();
            let mut binding = self.parse_binding();
            binding.mut_span = mut_span;
            params.push(binding);
            self.expect_comma_or(Pipe);
        }

        self.ensure(Pipe);

        params
    }

    pub(crate) fn parse_function(
        &mut self,
        doc: Option<string::String>,
        attributes: Vec<Attribute>,
        param_mode: ParamMode,
    ) -> Expression {
        let start = self.current_token();

        self.ensure(Function);

        let name_token = self.current_token();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);

        let name = self.read_identifier_sequence();

        let name_span = Span::new(name_span.file_id, name_span.byte_offset, name.len() as u32);

        let generics = self.parse_generics();
        let params = self.parse_function_params(param_mode);
        let return_annotation = self.parse_function_return_annotation();

        let body = if self.is(LeftCurlyBrace) {
            FunctionBody::Definition(Box::new(self.parse_block_expression()))
        } else {
            FunctionBody::Declaration
        };

        Expression::Function {
            id: self.next_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            params,
            return_annotation,
            return_type: Type::uninferred(),
            visibility: Visibility::Private,
            body,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_field_access(&mut self, expression: Expression) -> Expression {
        self.ensure(Dot);

        let expression_start = expression.get_span().byte_offset;

        if self.advance_if(Star) {
            return Expression::Unary {
                id: self.next_expression_id(),
                ty: Type::uninferred(),
                operator: UnaryOperator::Deref,
                expression: expression.into(),
                span: self.span_from_offset(expression_start),
            };
        }

        if self.is(Integer) {
            let text = self.current_token().text;
            let member_span = self.span_from_token(self.current_token());
            let index: u32 = text.parse().unwrap_or_else(|_| {
                self.track_coded_error(
                    "Literal out of range",
                    "literal_out_of_range",
                    format!("tuple index '{}' is too large", text),
                    "Maximum index is `4294967295`.",
                );
                0
            });

            self.ensure(Integer);

            return Expression::DotAccess {
                id: self.next_expression_id(),
                ty: Type::uninferred(),
                expression: expression.into(),
                member: index.to_string().into(),
                span: self.span_from_offset(expression_start),
                member_span,
                resolution: DotAccessResolution::Unresolved,
            };
        }

        let field = self.current_token().text;
        let member_span = self.span_from_token(self.current_token());

        self.ensure(Identifier);

        Expression::DotAccess {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            expression: expression.into(),
            member: field.into(),
            span: self.span_from_offset(expression_start),
            member_span,
            resolution: DotAccessResolution::Unresolved,
        }
    }

    pub(crate) fn collect_delimited_expressions(
        &mut self,
        open: TokenKind,
        close: TokenKind,
    ) -> (Vec<Expression>, bool) {
        self.ensure(open);

        let mut expressions = vec![];
        let mut has_trailing_comma = false;
        loop {
            if self.at_eof() || self.is(close) {
                break;
            }

            if self.is(Function) && self.stream.peek_ahead(1).kind == LeftParen {
                let span = self.track_fn_as_lambda_error();
                self.next(); // discard the rejected `fn`, which is itself a recovery anchor
                self.resync_on_error();
                expressions.push(self.error_expression(span));
                continue;
            }

            if self.at_item_boundary() {
                let next = self.stream.peek_ahead(1).kind;
                if next != close && next != Comma {
                    break;
                }
            }
            let start_position = self.stream.position;
            expressions.push(self.parse_expression());
            if self.at_item_boundary() {
                // A keyword followed by a delimiter cannot start a declaration here.
                self.ensure_progress(start_position, close);
            }
            has_trailing_comma = self.is(Comma);
            self.expect_comma_or(close);
        }

        self.advance_if(close);

        (expressions, has_trailing_comma)
    }

    fn make_expression_name(&mut self, expression: &Expression) -> EcoString {
        let mut parts = Vec::new();
        let mut current = expression;

        loop {
            match current {
                Expression::Identifier { value, .. } => {
                    parts.push(value.clone());
                    break;
                }
                Expression::DotAccess {
                    expression, member, ..
                } => {
                    parts.push(member.clone());
                    current = expression;
                }
                _ => {
                    self.track_error(
                        "unexpected expression",
                        "Expected an identifier or dotted path.",
                    );
                    return "_".into();
                }
            }
        }

        parts.reverse();
        parts.join(".").into()
    }

    pub(crate) fn parse_let(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(Let);

        let assert = self.is(Assert);
        if assert {
            self.next(); // consume `assert`
        }

        let mut_span = self.parse_mut_span();

        if assert && let Some(span) = mut_span {
            self.track_coded_error_at(
                span,
                "Invalid `let assert`",
                "invalid_let_assert",
                "`let assert` cannot be combined with `mut`",
                "Remove `mut`. `let assert` binds a pattern that can fail to match",
            );
        }

        let mut binding = self.parse_binding_allowing_or();
        binding.mut_span = mut_span;

        if !self.is(Equal)
            && let Some(Annotation::Constructor { span, .. }) = binding.annotation.as_ref()
        {
            self.error_missing_initializer(*span);
            let stub_span = self.span_from_offset(start.byte_offset);
            return Expression::Let {
                id: self.next_expression_id(),
                binding: Box::new(binding),
                value: Box::new(self.error_expression(stub_span)),
                mode: if assert {
                    LetMode::Assert
                } else {
                    LetMode::Plain
                },
                ty: Type::uninferred(),
                span: stub_span,
            };
        }

        let equal = self.current_token();
        self.ensure(Equal);

        let expression = if equal.kind == Equal
            && ((self.at_item_boundary() && !self.is(Function))
                || self.at_function_declaration()
                || matches!(
                    self.current_token().kind,
                    For | While
                        | Assert
                        | Pub
                        | Semicolon
                        | RightCurlyBrace
                        | RightParen
                        | RightSquareBracket
                        | Comma
                        | EOF
                )) {
            let span = self.span_from_token(equal);
            self.errors.push(
                ParseError::new("Missing initializer", span, "expected expression after `=`")
                    .parse_code("expected_expression")
                    .help("Add a value to initialize the binding"),
            );
            self.error_expression(span)
        } else {
            self.parse_expression()
        };

        let else_clause = if self.is(Else) {
            let else_token = self.current_token();
            let span = Span::new(self.file_id, else_token.byte_offset, else_token.byte_length);
            self.next(); // consume `else`
            Some((Box::new(self.parse_block_expression()), span))
        } else {
            None
        };

        let mode = match (assert, else_clause) {
            (false, None) => LetMode::Plain,
            (true, None) => LetMode::Assert,
            (false, Some((block, else_span))) => LetMode::Else { block, else_span },
            (true, Some((block, else_span))) => {
                self.track_coded_error_at(
                    else_span,
                    "Invalid `let assert`",
                    "invalid_let_assert",
                    "`let assert` cannot have an `else` block",
                    "Remove the `else`. `let assert` already fails the test on mismatch",
                );
                LetMode::InvalidAssertElse { block, else_span }
            }
        };

        Expression::Let {
            id: self.next_expression_id(),
            binding: Box::new(binding),
            value: expression.into(),
            mode,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_import(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(Import);

        let alias = if self.current_token().kind == Identifier {
            let alias_token = self.current_token();
            let alias_text = alias_token.text;
            let alias_span = Span::new(
                self.file_id,
                alias_token.byte_offset,
                alias_token.byte_length,
            );

            if alias_text == "_" {
                self.next();
                Some(ImportAlias::Blank(alias_span))
            } else if self.stream.peek_ahead(1).kind == String {
                self.next();
                Some(ImportAlias::Named(alias_text.into(), alias_span))
            } else {
                None
            }
        } else {
            None
        };

        let name_token = self.current_token();

        if name_token.kind != String {
            let (title, code, label, help) = if name_token.kind == Identifier
                && self.stream.peek_ahead(1).kind == Colon
            {
                let package_name = name_token.text;
                (
                    "Unquoted import path",
                    "unquoted_import_path",
                    "expected double quotes".to_string(),
                    format!(
                        "Wrap the import path in double quotes: `import \"{0}:...\"`",
                        package_name
                    ),
                )
            } else if name_token.kind == Identifier {
                let package_name = name_token.text;
                let help = if matches!(self.stream.peek_ahead(1).kind, Dot | Slash) {
                    "Wrap the import path in double quotes, e.g. `import \"go:os\"`".to_string()
                } else {
                    format!("Wrap the import path in double quotes: `import \"{package_name}\"`")
                };
                (
                    "Unquoted import path",
                    "unquoted_import_path",
                    "expected double quotes".to_string(),
                    help,
                )
            } else {
                (
                    "Syntax error",
                    "syntax_error",
                    "expected package path".to_string(),
                    "Wrap the import path in double quotes, e.g. `import \"go:os\"`".to_string(),
                )
            };

            self.track_coded_error(title, code, label, help);
            self.resync_on_error();
            return self.error_expression(self.span_from_offset(start.byte_offset));
        }

        self.next();

        let raw = name_token.text;
        let unquoted: &str = if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
            &raw[1..raw.len() - 1]
        } else {
            debug_assert!(
                false,
                "lexer produced String token without quotes: {:?}",
                raw
            );
            raw
        };

        if alias.is_none() && self.is(As) && self.stream.peek_ahead(1).kind == Identifier {
            let as_token = self.current_token();
            let alias_identifier = self.stream.peek_ahead(1);
            self.next();
            self.next();
            self.error_import_alias_after_path(
                self.span_from_offset(as_token.byte_offset),
                alias_identifier.text,
                unquoted,
            );
        }

        let name: EcoString = unquoted.into();
        let name_span = Span::new(self.file_id, name_token.byte_offset, name_token.byte_length);

        if alias.is_none() {
            let unknown_package_names = HashMap::<string::String, string::String>::new();
            let package_name = unaliased_binding_name(unquoted, &unknown_package_names);
            if TokenKind::from_keyword(package_name).is_some() {
                self.track_coded_error_at(
                    name_span,
                    "Keyword as package name",
                    "keyword_package_name",
                    format!("package name `{package_name}` is a keyword"),
                    format!(
                        "Add an alias: `import {} \"{unquoted}\"`",
                        suggested_import_alias(unquoted, package_name)
                    ),
                );
                self.stream.read_keyword_as_qualifier(package_name);
            }
        }

        Expression::PackageImport {
            id: self.next_expression_id(),
            name,
            name_span,
            alias,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_assignment(&mut self) -> Expression {
        let start = self.current_token();

        let lhs = self.parse_expression();

        let compound_operator = match self.current_token().kind {
            PlusEqual => Some(BinaryOperator::Addition),
            MinusEqual => Some(BinaryOperator::Subtraction),
            StarEqual => Some(BinaryOperator::Multiplication),
            SlashEqual => Some(BinaryOperator::Division),
            PercentEqual => Some(BinaryOperator::Remainder),
            AmpersandEqual => Some(BinaryOperator::BitwiseAnd),
            PipeEqual => Some(BinaryOperator::BitwiseOr),
            CaretEqual => Some(BinaryOperator::BitwiseXor),
            AndNotEqual => Some(BinaryOperator::BitwiseAndNot),
            ShiftLeftEqual => Some(BinaryOperator::ShiftLeft),
            ShiftRightEqual => Some(BinaryOperator::ShiftRight),
            _ => None,
        };

        if let Some(operator) = compound_operator {
            if !self.is_valid_assignment_target(&lhs) {
                self.track_coded_error(
                    "Invalid assignment target",
                    "invalid_assignment_target",
                    "not assignable",
                    "Only variables, fields, and indices can be assigned to.",
                );
                self.next();
                let _rhs = self.parse_expression();
                return lhs;
            }
            self.next();
            let rhs = self.parse_expression();
            return Expression::Assignment {
                id: self.next_expression_id(),
                target: lhs.into(),
                value: rhs.into(),
                compound_operator: Some(operator),
                span: self.span_from_offset(start.byte_offset),
            };
        }

        if self.current_token().kind == Colon && self.stream.peek_ahead(1).kind == Equal {
            let span = Span::new(self.file_id, self.current_token().byte_offset, 2);
            self.track_coded_error_at(
                span,
                "Go-style short declaration",
                "go_short_declaration",
                "Lisette has no `:=`",
                "Use `let x = ...` instead of `:=` for variable declarations",
            );
            self.next();
            self.next();
            let _ = self.parse_expression();
            return lhs;
        }

        if !self.is(Equal) {
            return lhs;
        }

        if !self.is_valid_assignment_target(&lhs) {
            self.track_coded_error(
                "Invalid assignment target",
                "invalid_assignment_target",
                "not assignable",
                "Only variables, fields, and indices can be assigned to.",
            );
        }

        self.ensure(Equal);

        Expression::Assignment {
            id: self.next_expression_id(),
            target: lhs.into(),
            value: self.parse_expression().into(),
            compound_operator: None,
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(super) fn is_valid_assignment_target(&self, expression: &Expression) -> bool {
        use Expression::*;

        matches!(
            expression,
            Identifier { .. }
                | DotAccess { .. }
                | IndexedAccess { .. }
                | Unary {
                    operator: UnaryOperator::Deref,
                    ..
                }
        )
    }

    fn parse_format_string(&mut self) -> Expression {
        let start = self.current_token();
        self.ensure(FormatStringStart);

        let mut parts = Vec::new();

        loop {
            if self.at_eof() || self.at_item_boundary() {
                break;
            }
            match self.current_token().kind {
                FormatStringText => {
                    let text = self.current_token().text;
                    self.next();
                    parts.push(FormatStringPart::Text(cook_string_contents(text)));
                }
                FormatStringInterpolationStart => {
                    self.ensure(FormatStringInterpolationStart);
                    let expression = self.parse_expression();
                    parts.push(FormatStringPart::Expression(Box::new(expression)));
                    if self.is(Colon) {
                        let start_offset = self.current_token().byte_offset;
                        self.next();
                        while !self.at_eof()
                            && !self.is(FormatStringInterpolationEnd)
                            && !self.is(FormatStringEnd)
                            && !self.at_item_boundary()
                        {
                            self.next();
                        }
                        let span = self.span_from_offset(start_offset);
                        let error = ParseError::new(
                            "Format specifiers not supported",
                            span,
                            "not supported in format strings",
                        )
                        .parse_code("format_specifier")
                        .help(
                            "Use `fmt.Sprintf` for formatted output, e.g. `fmt.Sprintf(\"%02x\", n)`",
                        );
                        self.errors.push(error);
                    }
                    self.advance_if(FormatStringInterpolationEnd);
                }
                FormatStringEnd => {
                    self.ensure(FormatStringEnd);
                    break;
                }
                _ => break,
            }
        }

        Expression::Literal {
            id: self.next_expression_id(),
            literal: Literal::FormatString(parts),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_task(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(Task);

        let expression = if self.is(LeftCurlyBrace) {
            self.parse_block_expression()
        } else {
            self.parse_expression()
        };

        if !matches!(
            expression,
            Expression::Call { .. } | Expression::Block { .. }
        ) {
            let span = expression.get_span();
            let error = ParseError::new("Invalid `task`", span, "expected `()`")
                .parse_code("task_missing_parens")
                .help("Add parentheses to call the function");

            self.errors.push(error);
        }

        Expression::Task {
            id: self.next_expression_id(),
            expression: Box::new(expression),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    pub(crate) fn parse_defer(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(Defer);

        let expression = if self.is(LeftCurlyBrace) {
            self.parse_block_expression()
        } else {
            self.parse_expression()
        };

        if !matches!(
            expression,
            Expression::Call { .. } | Expression::Block { .. }
        ) {
            let span = expression.get_span();
            let error = ParseError::new("Invalid `defer`", span, "expected `()`")
                .parse_code("defer_missing_parens")
                .help("Add parentheses to call the function");

            self.errors.push(error);
        }

        Expression::Defer {
            id: self.next_expression_id(),
            expression: Box::new(expression),
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_try_block(&mut self) -> Expression {
        let start = self.current_token();
        let try_keyword_span = Span::new(self.file_id, start.byte_offset, start.byte_length);

        self.ensure(Try);

        if !self.is(LeftCurlyBrace) {
            let span = self.span_from_offset(start.byte_offset);
            let error = ParseError::new("Invalid `try`", span, "requires a block")
                .parse_code("try_without_block")
                .help("Use `try { expression }` instead of `try expression`");
            self.errors.push(error);
            let expression = self.parse_expression();
            return Expression::TryBlock {
                id: self.next_expression_id(),
                items: vec![expression],
                ty: Type::uninferred(),
                try_keyword_span,
                span: self.span_from_offset(start.byte_offset),
            };
        }

        let brace_token = self.current_token();
        self.ensure(LeftCurlyBrace);
        let (items, span) = self.parse_braced_items(start, brace_token);

        Expression::TryBlock {
            id: self.next_expression_id(),
            items,
            ty: Type::uninferred(),
            try_keyword_span,
            span,
        }
    }

    fn parse_recover_block(&mut self) -> Expression {
        let start = self.current_token();
        let recover_keyword_span = Span::new(self.file_id, start.byte_offset, start.byte_length);

        self.ensure(Recover);

        if !self.is(LeftCurlyBrace) {
            let span = self.span_from_offset(start.byte_offset);
            let error = ParseError::new("Invalid `recover`", span, "requires a block")
                .parse_code("recover_without_block")
                .help("Use `recover { expression }` instead of `recover expression`");
            self.errors.push(error);
            let expression = self.parse_expression();
            return Expression::RecoverBlock {
                id: self.next_expression_id(),
                items: vec![expression],
                ty: Type::uninferred(),
                recover_keyword_span,
                span: self.span_from_offset(start.byte_offset),
            };
        }

        let brace_token = self.current_token();
        self.ensure(LeftCurlyBrace);
        let (items, span) = self.parse_braced_items(start, brace_token);

        Expression::RecoverBlock {
            id: self.next_expression_id(),
            items,
            ty: Type::uninferred(),
            recover_keyword_span,
            span,
        }
    }

    fn parse_select(&mut self) -> Expression {
        let start = self.current_token();

        self.ensure(Select);
        self.ensure(LeftCurlyBrace);

        let mut arms = Vec::new();

        while self.is_not(RightCurlyBrace) {
            let arm = self.parse_select_arm();
            arms.push(arm);

            if self.is(RightCurlyBrace) {
                break;
            }

            self.ensure(Comma);
        }

        self.ensure(RightCurlyBrace);

        Expression::Select {
            id: self.next_expression_id(),
            arms,
            ty: Type::uninferred(),
            span: self.span_from_offset(start.byte_offset),
        }
    }

    fn parse_select_arm(&mut self) -> SelectArm {
        match self.current_token().kind {
            Let => {
                self.ensure(Let);
                let binding = self.parse_pattern();
                self.ensure(Equal);
                let receive_expression = Box::new(self.parse_expression());
                self.ensure(ArrowDouble);
                let body = Box::new(self.parse_expression());
                SelectArm::Receive {
                    binding: Box::new(binding),
                    receive_expression,
                    body,
                }
            }
            Match => {
                let match_expression = self.parse_match();
                if let Expression::Match { subject, arms, .. } = match_expression {
                    SelectArm::MatchReceive {
                        receive_expression: subject,
                        arms,
                    }
                } else {
                    self.ensure(ArrowDouble);
                    let body = Box::new(self.parse_expression());
                    SelectArm::Send {
                        send_expression: Box::new(match_expression),
                        body,
                    }
                }
            }
            Identifier if self.current_token().text == "_" => {
                let span = self.span_from_token(self.current_token());
                self.next();
                self.ensure(ArrowDouble);
                let body = Box::new(self.parse_expression());
                SelectArm::WildCard { span, body }
            }
            _ => {
                let send_expression = Box::new(self.parse_expression());
                self.ensure(ArrowDouble);
                let body = Box::new(self.parse_expression());
                SelectArm::Send {
                    send_expression,
                    body,
                }
            }
        }
    }

    fn keyword_in_value_position(&self) -> bool {
        if !self.current_token().kind.is_keyword() {
            return false;
        }

        match self.current_token().kind {
            Let | Struct | Enum | Impl | Interface | Type | Const | Import | Pub | For | While
            | Assert | Return | Break | Continue => false,

            Match | If | Task | Defer | Try | Recover | Select | Loop | Function => matches!(
                self.stream.peek_ahead(1).kind,
                RightParen
                    | Comma
                    | Dot
                    | Semicolon
                    | RightCurlyBrace
                    | RightSquareBracket
                    | ArrowDouble
                    | QuestionMark
                    | EOF
                    | Plus
                    | Star
                    | Slash
                    | Percent
                    | EqualDouble
                    | NotEqual
                    | LeftAngleBracket
                    | RightAngleBracket
                    | LessThanOrEqual
                    | GreaterThanOrEqual
                    | AmpersandDouble
                    | Ampersand
                    | Pipe
                    | Caret
                    | AndNot
                    | ShiftLeft
                    | ShiftRight
                    | Pipeline
                    | Equal
                    | PlusEqual
                    | MinusEqual
                    | StarEqual
                    | SlashEqual
                    | PercentEqual
                    | AmpersandEqual
                    | PipeEqual
                    | CaretEqual
                    | AndNotEqual
                    | ShiftLeftEqual
                    | ShiftRightEqual
                    | DotDot
                    | DotDotEqual
                    | As
            ),

            _ => true,
        }
    }

    fn recover_keyword_as_identifier(&mut self) -> Expression {
        let token = self.current_token();
        let keyword = token.text.to_string();
        let span = self.span_from_token(token);
        let error = if token.kind == Var {
            ParseError::new("Missing `let`", span, "expected `let`")
                .parse_code("expected_let")
                .help("Use `let` to declare a variable: `let x = 0`")
        } else {
            ParseError::new("Reserved keyword", span, "cannot be used as an identifier")
                .parse_code("keyword_as_identifier")
                .help(format!("Rename `{}`", keyword))
        };
        self.errors.push(error);
        self.next();
        Expression::Identifier {
            id: self.next_expression_id(),
            value: keyword.into(),
            ty: Type::uninferred(),
            span,
            name_span: span,
            resolution: IdentifierResolution::Unresolved,
        }
    }

    fn looks_like_map_literal(&self) -> bool {
        let first = self.current_token().kind;
        let second = self.stream.peek_ahead(1).kind;
        matches!(first, String | RawString | Integer | Float) && second == Colon
    }

    fn consume_to_matching_close_brace(&mut self) {
        let mut brace_depth = 1u32;
        while brace_depth > 0 && !self.at_eof() {
            match self.current_token().kind {
                LeftCurlyBrace => brace_depth += 1,
                RightCurlyBrace => brace_depth -= 1,
                _ => {}
            }
            if brace_depth > 0 {
                self.next();
            }
        }
        self.advance_if(RightCurlyBrace);
    }

    fn recover_unexpected_backtick(&mut self) -> Expression {
        let token = self.current_token();
        let token_span = self.span_from_token(token);
        let opening_span = Span::new(self.file_id, token.byte_offset, 1);
        let error = ParseError::new("Unexpected backtick", opening_span, "not allowed here")
            .parse_code("unexpected_backtick")
            .help(
                "Use a regular string `\"...\"` or a raw string `r\"...\"` for single- or multi-line strings. Backticks in Lisette are reserved for struct-tag attributes.",
            );
        self.errors.push(error);
        self.next();
        Expression::Literal {
            id: self.next_expression_id(),
            literal: Literal::String {
                value: string::String::new(),
                raw: true,
            },
            ty: Type::uninferred(),
            span: token_span,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::{Annotation, BinaryOperator, Expression};
    use crate::build_ast;

    fn count_nodes(expression: &Expression) -> usize {
        1 + expression
            .children()
            .into_iter()
            .map(count_nodes)
            .sum::<usize>()
    }

    fn first_assignment(expression: &Expression) -> Option<&Expression> {
        if matches!(expression, Expression::Assignment { .. }) {
            return Some(expression);
        }
        expression.children().into_iter().find_map(first_assignment)
    }

    #[test]
    fn compound_assignment_stores_only_the_rhs() {
        let result = build_ast("fn f() {\n let mut x = 0\n x += 5\n}", 0);
        assert!(result.errors.is_empty(), "{:?}", result.errors);

        let assignment = result
            .ast
            .iter()
            .find_map(first_assignment)
            .expect("an assignment");
        let Expression::Assignment {
            value,
            compound_operator,
            ..
        } = assignment
        else {
            unreachable!()
        };

        assert_eq!(*compound_operator, Some(BinaryOperator::Addition));
        assert!(
            matches!(value.as_ref(), Expression::Literal { .. }),
            "value should hold only the rhs, not a duplicated `x + 5`: {value:?}"
        );
    }

    #[test]
    fn function_type_annotation_captures_per_param_writability() {
        let result = build_ast("fn run(action: fn(mut Bar, Baz) -> ()) {}", 0);
        assert!(result.errors.is_empty(), "{:?}", result.errors);

        let Some(Expression::Function { params, .. }) = result
            .ast
            .iter()
            .find(|item| matches!(item, Expression::Function { .. }))
        else {
            unreachable!("expected a top-level function")
        };
        let Some(Annotation::Function {
            params: type_params,
            ..
        }) = &params[0].annotation
        else {
            panic!(
                "expected a function-type annotation, got {:?}",
                params[0].annotation
            )
        };

        assert_eq!(
            type_params
                .iter()
                .map(|param| matches!(param, Annotation::Constructor { writable: true, .. }))
                .collect::<Vec<_>>(),
            vec![true, false]
        );
    }

    #[test]
    fn lambda_parameter_can_be_mut() {
        let result = build_ast("fn f() {\n  let g = |mut x: int| x\n  let _ = g\n}", 0);
        assert!(result.errors.is_empty(), "{:?}", result.errors);

        fn find_lambda(expression: &Expression) -> Option<&Expression> {
            if matches!(expression, Expression::Lambda { .. }) {
                return Some(expression);
            }
            expression
                .children()
                .iter()
                .find_map(|child| find_lambda(child))
        }

        let Some(Expression::Lambda { params, .. }) = result.ast.iter().find_map(find_lambda)
        else {
            unreachable!("expected a lambda")
        };

        assert_eq!(params.len(), 1);
        assert!(
            params[0].is_mutable(),
            "`mut x` lambda parameter should be mutable"
        );
    }

    #[test]
    fn nested_compound_assignments_stay_linear() {
        let depth = 14;
        let source = format!(
            "fn f() {{ {}x{} }}",
            "{".repeat(depth),
            "}.f += 1".repeat(depth),
        );
        let result = build_ast(&source, 0);
        assert!(result.errors.is_empty(), "{:?}", result.errors);

        let nodes: usize = result.ast.iter().map(count_nodes).sum();
        assert!(
            nodes < 20 * depth,
            "nested compound assignments grew super-linearly: {nodes} nodes at depth {depth}",
        );
    }
}
