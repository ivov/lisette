use super::Parser;
use crate::ast::Expression;
use crate::lex::TokenKind::*;

impl<'source> Parser<'source> {
    pub(crate) fn parse_directive(&mut self) -> Expression {
        let start = self.current_token();
        self.track_coded_error(
            "Unknown directive",
            "unknown_directive",
            "no such directive",
            "Lisette has no directives",
        );

        self.next();
        if self.is(LeftParen) {
            self.collect_delimited_expressions(LeftParen, RightParen);
        }
        self.error_expression(self.span_from_offset(start.byte_offset))
    }
}
