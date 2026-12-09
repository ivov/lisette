use ecow::EcoString;

use super::Parser;
use super::expressions::is_valid_assignment_target;
use crate::ast;
use crate::lex::TokenKind::{self, *};
use crate::parse_error::ParseError;
use crate::resolution::DotAccessResolution;
use crate::types::Type;
use std::string;

const RANGE_PREC: u8 = 6;
const CAST_PREC: u8 = 9;

#[derive(Clone, Copy)]
enum InfixStep {
    Range,
    Cast,
    Binary(u8),
    Postfix,
}

#[derive(Clone, Copy)]
pub(super) enum ExpressionContext {
    Normal,
    ControlFlowHeader,
}

impl ExpressionContext {
    pub(super) fn is_control_flow_header(self) -> bool {
        matches!(self, Self::ControlFlowHeader)
    }
}

impl<'source> Parser<'source> {
    pub(super) fn pratt_parse(
        &mut self,
        min_prec: u8,
        context: ExpressionContext,
    ) -> ast::Expression {
        if let Some(result) =
            self.with_recursion(|parser| parser.pratt_parse_inner(min_prec, context))
        {
            return result;
        }
        let span = self.span_from_token(self.current_token());
        self.resync_on_error();
        self.error_expression(span)
    }

    fn pratt_parse_inner(&mut self, min_prec: u8, context: ExpressionContext) -> ast::Expression {
        let start = self.current_token();
        let mut lhs = self.parse_left_hand_side(context);

        while !self.at_eof() && !self.too_many_errors() {
            if self.check_go_channel_send() {
                return lhs;
            }

            if self.check_increment_decrement(&lhs, start.byte_offset, context) {
                return lhs;
            }

            let Some(step) = self.next_infix_step(&lhs, min_prec, context) else {
                break;
            };

            if !self.deepen() {
                break;
            }

            lhs = match step {
                InfixStep::Range => self.parse_range(Some(lhs.into()), start, context),
                InfixStep::Cast => self.parse_cast(lhs, start.byte_offset),
                InfixStep::Binary(precedence) => {
                    self.parse_binary(lhs, precedence, start.byte_offset, context)
                }
                InfixStep::Postfix if self.format_string_followed_by_newline_delimiter(&lhs) => {
                    break;
                }
                InfixStep::Postfix => self.include_in_larger_expression(lhs),
            };
        }

        lhs
    }

    fn next_infix_step(
        &self,
        lhs: &ast::Expression,
        minimum_precedence: u8,
        context: ExpressionContext,
    ) -> Option<InfixStep> {
        if self.at_range() && RANGE_PREC > minimum_precedence {
            return Some(InfixStep::Range);
        }

        let kind = self.current_token().kind;
        if kind == As && CAST_PREC > minimum_precedence {
            return Some(InfixStep::Cast);
        }

        if minimum_precedence == 0 && kind == PipeDouble && self.newline_before_current() {
            return None;
        }

        if let Some(precedence) = self.binary_operator_precedence(kind)
            && precedence > minimum_precedence
        {
            return Some(InfixStep::Binary(precedence));
        }

        self.is_postfix_operator(lhs, context)
            .then_some(InfixStep::Postfix)
    }

    fn parse_cast(&mut self, expression: ast::Expression, start_offset: u32) -> ast::Expression {
        self.next();
        let target_type = self.parse_annotation();
        ast::Expression::Cast {
            id: self.next_expression_id(),
            expression: expression.into(),
            target_type,
            ty: Type::uninferred(),
            span: self.span_from_offset(start_offset),
        }
    }

    fn parse_binary(
        &mut self,
        left: ast::Expression,
        precedence: u8,
        start_offset: u32,
        context: ExpressionContext,
    ) -> ast::Expression {
        let operator = self.parse_binary_operator();
        let right = self.pratt_parse(precedence, context);
        ast::Expression::Binary {
            id: self.next_expression_id(),
            operator,
            left: left.into(),
            right: right.into(),
            ty: Type::uninferred(),
            span: self.span_from_offset(start_offset),
        }
    }

    fn format_string_followed_by_newline_delimiter(&self, expression: &ast::Expression) -> bool {
        is_format_string(expression)
            && matches!(self.current_token().kind, LeftParen | LeftSquareBracket)
            && self.newline_before_current()
    }

    fn binary_operator_precedence(&self, kind: TokenKind) -> Option<u8> {
        match kind {
            LeftAngleBracket if self.opens_type_args() => None,
            Pipeline => Some(1),
            PipeDouble if self.stream.peek_ahead(1).kind == Arrow => None,
            PipeDouble => Some(3),
            AmpersandDouble => Some(4),
            EqualDouble | NotEqual | LeftAngleBracket | RightAngleBracket | LessThanOrEqual
            | GreaterThanOrEqual => Some(5),
            Plus | Minus | Pipe | Caret => Some(7),
            Star | Slash | Percent | ShiftLeft | ShiftRight | Ampersand | AndNot => Some(8),
            _ => None,
        }
    }

    fn is_postfix_operator(&self, lhs: &ast::Expression, context: ExpressionContext) -> bool {
        match self.current_token().kind {
            LeftParen | LeftSquareBracket | QuestionMark | Dot => true,
            LeftCurlyBrace => match lhs {
                ast::Expression::Identifier { .. } | ast::Expression::DotAccess { .. } => {
                    self.is_struct_instantiation(context)
                }
                _ => false,
            },
            LeftAngleBracket => self.opens_type_args(),
            Colon if self.stream.peek_ahead(1).kind == Colon => true,
            _ => false,
        }
    }

    fn parse_left_hand_side(&mut self, context: ExpressionContext) -> ast::Expression {
        let start = self.current_token();

        match start.kind {
            Bang | Minus | Caret => {
                self.next();

                let operator = match start.kind {
                    Bang => ast::UnaryOperator::Not,
                    Minus => ast::UnaryOperator::Negative,
                    Caret => ast::UnaryOperator::BitwiseNot,
                    _ => unreachable!("guarded by match arm"),
                };

                let precedence = prefix_operator_precedence(start.kind);

                ast::Expression::Unary {
                    id: self.next_expression_id(),
                    operator,
                    expression: self.pratt_parse(precedence, context).into(),
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }

            Ampersand => {
                self.next();
                if self.current_token().kind == Mut {
                    let span = ast::Span::new(
                        self.file_id,
                        start.byte_offset,
                        self.current_token().byte_offset + self.current_token().byte_length
                            - start.byte_offset,
                    );

                    self.track_coded_error_at(
                        span,
                        "Unsupported `&mut`",
                        "ampersand_mut",
                        "Lisette has no mutable references",
                        "Use `&x`",
                    );

                    self.next();
                }
                let precedence = prefix_operator_precedence(start.kind);
                ast::Expression::Reference {
                    id: self.next_expression_id(),
                    expression: self.pratt_parse(precedence, context).into(),
                    ty: Type::uninferred(),
                    span: self.span_from_offset(start.byte_offset),
                }
            }

            _ => self.parse_atomic_expression(context),
        }
    }

    fn parse_type_args_after_expression(&mut self, lhs: ast::Expression) -> ast::Expression {
        let type_args = self.parse_type_args();

        if self.current_token().kind == Dot && self.stream.peek_ahead(1).kind == Identifier {
            let type_name = match &lhs {
                ast::Expression::Identifier { value, .. } => value.as_str(),
                ast::Expression::DotAccess { member, .. } => member.as_str(),
                _ => "",
            };

            let method = self.stream.peek_ahead(1).text;
            let args_str = type_args
                .iter()
                .map(format_annotation)
                .collect::<Vec<_>>()
                .join(", ");
            let plural = type_args.len() != 1;
            let title = if plural {
                "Misplaced type arguments"
            } else {
                "Misplaced type argument"
            };

            let help = if !type_name.is_empty() {
                format!(
                    "Set the type {} on the method: `{}.{}<{}>()`",
                    if plural { "arguments" } else { "argument" },
                    type_name,
                    method,
                    args_str,
                )
            } else {
                format!(
                    "Set the type {} on the method: `.{}<{}>()`",
                    if plural { "arguments" } else { "argument" },
                    method,
                    args_str,
                )
            };

            let Some(first) = type_args.first() else {
                return self.parse_function_call(lhs, type_args);
            };

            let first_span = first.get_span();
            let last_span = type_args.last().expect("non-empty").get_span();
            let span = ast::Span::new(
                self.file_id,
                first_span.byte_offset,
                (last_span.byte_offset + last_span.byte_length)
                    .saturating_sub(first_span.byte_offset),
            );

            let error = ParseError::new(title, span, format!("belongs on `{}`", method))
                .parse_code("misplaced_type_arguments")
                .help(help);
            self.errors.push(error);

            let dot_access = self.parse_field_access(lhs);
            return self.parse_function_call(dot_access, type_args);
        }

        if !self.is(LeftParen) {
            return self.recover_call_missing_parens(lhs, type_args);
        }

        self.parse_function_call(lhs, type_args)
    }

    fn parse_double_colon_after_expression(&mut self, lhs: ast::Expression) -> ast::Expression {
        let lhs_name = match &lhs {
            ast::Expression::Identifier { value, .. } => value.to_string(),
            ast::Expression::DotAccess { member, .. } => member.to_string(),
            _ => string::String::new(),
        };

        let colon_token = self.current_token();
        let span = ast::Span::new(self.file_id, colon_token.byte_offset, 2);
        let after = self.stream.peek_ahead(2);

        if after.kind == LeftAngleBracket {
            self.next();
            self.next();
            let type_args = self.parse_type_args();

            if self.at_turbofish_method() {
                return self.recover_turbofish_method(lhs, type_args, &lhs_name, span);
            }

            let help = if !lhs_name.is_empty() {
                format!("Use `{}<T>(...)`. Lisette does not use `::<T>`", lhs_name)
            } else {
                "Use `func<T>(...)`. Lisette does not use `::<T>`".to_string()
            };

            self.track_coded_error_at(
                span,
                "`::<T>` type arguments",
                "turbofish",
                "Rust-style type arguments",
                help,
            );

            self.parse_function_call(lhs, type_args)
        } else {
            let help = if !lhs_name.is_empty() && after.kind == Identifier {
                format!(
                    "Use `.` instead of `::` for enum variant access, e.g. `{}.{}`",
                    lhs_name, after.text
                )
            } else {
                "Use `.` instead of `::` for enum variant access".to_string()
            };

            self.track_coded_error_at(
                span,
                "`::` in a path",
                "double_colon_path",
                "Rust-style path",
                help,
            );

            self.recover_double_colon_access(lhs)
        }
    }

    fn include_in_larger_expression(&mut self, lhs: ast::Expression) -> ast::Expression {
        match self.current_token().kind {
            LeftParen => self.parse_function_call(lhs, vec![]),
            LeftSquareBracket => self.parse_index_expression(lhs),
            LeftCurlyBrace => self.parse_struct_call(lhs),
            QuestionMark => self.parse_try(lhs),
            Dot => self.parse_field_access(lhs),
            LeftAngleBracket => self.parse_type_args_after_expression(lhs),
            Colon => self.parse_double_colon_after_expression(lhs),

            _ => {
                debug_assert!(
                    false,
                    "is_postfix_operator and include_in_larger_expression are out of sync"
                );

                self.track_error("internal error", "Unexpected token in postfix position");
                self.resync_on_error();
                lhs
            }
        }
    }

    fn at_turbofish_method(&self) -> bool {
        self.is(Colon)
            && self.stream.peek_ahead(1).kind == Colon
            && self.stream.peek_ahead(2).kind == Identifier
    }

    fn recover_turbofish_method(
        &mut self,
        lhs: ast::Expression,
        type_args: Vec<ast::Annotation>,
        lhs_name: &str,
        span: ast::Span,
    ) -> ast::Expression {
        let method = self.stream.peek_ahead(2).text;
        let args = type_args
            .iter()
            .map(format_annotation)
            .collect::<Vec<_>>()
            .join(", ");
        let help = format!(
            "Use `{}.{}<{}>()`. Lisette does not use `::<T>`",
            lhs_name, method, args
        );

        self.track_coded_error_at(
            span,
            "`::<T>` type arguments",
            "turbofish",
            "Rust-style type arguments",
            help,
        );

        let dot_access = self.recover_double_colon_access(lhs);

        self.parse_function_call(dot_access, type_args)
    }

    fn recover_double_colon_access(&mut self, lhs: ast::Expression) -> ast::Expression {
        self.next();
        self.next();

        let field_start = self.current_token();
        let field: EcoString = self.current_token().text.into();
        self.ensure(Identifier);

        ast::Expression::DotAccess {
            id: self.next_expression_id(),
            ty: Type::uninferred(),
            expression: lhs.into(),
            member: field,
            span: self.span_from_offset(field_start.byte_offset),
            member_span: self.span_from_token(field_start),
            resolution: DotAccessResolution::Unresolved,
        }
    }

    pub(super) fn parse_range_end(&mut self, context: ExpressionContext) -> ast::Expression {
        self.pratt_parse(RANGE_PREC, context)
    }

    fn check_go_channel_send(&mut self) -> bool {
        if self.current_token().kind != LeftAngleBracket {
            return false;
        }
        let next = self.stream.peek_ahead(1);
        if next.kind != Minus {
            return false;
        }
        let current = self.current_token();
        if current.byte_offset + current.byte_length != next.byte_offset {
            return false;
        }

        let span = ast::Span::new(
            self.file_id,
            self.current_token().byte_offset,
            self.current_token().byte_length + 1,
        );

        self.track_coded_error_at(
            span,
            "Go-style channel send",
            "go_channel_send",
            "`<-` is not an operator",
            "Use `ch.Send(value)` inside a `select` expression",
        );

        self.resync_on_error();
        true
    }

    fn check_increment_decrement(
        &mut self,
        lhs: &ast::Expression,
        start_offset: u32,
        context: ExpressionContext,
    ) -> bool {
        let current = self.current_token();
        let kind = current.kind;
        if kind != Plus && kind != Minus {
            return false;
        }
        let next = self.stream.peek_ahead(1);
        if next.kind != kind {
            return false;
        }
        if current.byte_offset + current.byte_length != next.byte_offset {
            return false;
        }
        if !is_valid_assignment_target(lhs) {
            return false;
        }

        let mut ahead = 2;
        while matches!(
            self.stream.peek_ahead(ahead).kind,
            Comment | DocComment | FileComment
        ) {
            ahead += 1;
        }
        let after = self.stream.peek_ahead(ahead);
        let newline_after = {
            let from = (next.byte_offset + next.byte_length) as usize;
            let to = after.byte_offset as usize;
            from <= to && to <= self.source.len() && self.source[from..to].contains('\n')
        };

        let ends_statement = newline_after
            || matches!(
                after.kind,
                EOF | Semicolon | RightCurlyBrace | RightParen | RightSquareBracket | Comma
            )
            || (after.kind == LeftCurlyBrace && context.is_control_flow_header());
        if !ends_statement {
            return false;
        }

        let (operator, compound) = if kind == Plus {
            ("++", "+= 1")
        } else {
            ("--", "-= 1")
        };

        let span = ast::Span::new(self.file_id, current.byte_offset, 2);
        let target = self.source[start_offset as usize..current.byte_offset as usize].trim_end();
        let help = format!("Use `{target} {compound}` instead");
        self.track_coded_error_at(
            span,
            format!("Unsupported `{operator}` operator"),
            "increment_operator",
            format!("Lisette has no `{operator}` operator"),
            help,
        );

        self.next();
        self.next();
        true
    }
}

fn format_annotation(annotation: &ast::Annotation) -> string::String {
    match annotation {
        ast::Annotation::Constructor {
            name,
            params,
            writable,
            ..
        } => {
            let rendered = if params.is_empty() {
                name.to_string()
            } else {
                format!(
                    "{}<{}>",
                    name,
                    params
                        .iter()
                        .map(format_annotation)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };

            if *writable {
                format!("mut {}", rendered)
            } else {
                rendered
            }
        }
        ast::Annotation::Tuple { elements, .. } => {
            format!(
                "({})",
                elements
                    .iter()
                    .map(format_annotation)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        ast::Annotation::Function {
            params,
            return_type,
            ..
        } => {
            format!(
                "fn({}) -> {}",
                params
                    .iter()
                    .map(format_annotation)
                    .collect::<Vec<_>>()
                    .join(", "),
                format_annotation(return_type)
            )
        }
        ast::Annotation::Constant { value, text, .. } => {
            text.clone().unwrap_or_else(|| value.to_string())
        }
        ast::Annotation::Unknown | ast::Annotation::Opaque { .. } => "_".to_string(),
    }
}

fn prefix_operator_precedence(kind: TokenKind) -> u8 {
    match kind {
        Minus | Bang | Caret | Ampersand => 15,
        _ => {
            debug_assert!(false, "unexpected prefix operator: {:?}", kind);
            15
        }
    }
}

fn is_format_string(expression: &ast::Expression) -> bool {
    matches!(
        expression,
        ast::Expression::Literal {
            literal: ast::Literal::FormatString(_),
            ..
        }
    )
}
