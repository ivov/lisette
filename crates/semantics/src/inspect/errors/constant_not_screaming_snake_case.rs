use diagnostics::infer;
use syntax::ast::Expression;

use crate::inspect::walk::FileVisitState;
use syntax::casing::{is_screaming_snake_case, to_screaming_snake_case};

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if state.is_typedef_file() {
        return;
    }
    let Expression::Const {
        identifier,
        identifier_span,
        ..
    } = expression
    else {
        return;
    };
    if identifier.starts_with('_') || is_screaming_snake_case(identifier) {
        return;
    }
    state.sink.push(infer::constant_not_screaming_snake_case(
        identifier_span,
        &to_screaming_snake_case(identifier),
    ));
}
