use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, SelectArm, Span};

use super::helpers::expression_text;

pub(crate) fn check_single_arm_select(expression: &Expression, state: &FileVisitState) {
    let Expression::Select { arms, span, .. } = expression else {
        return;
    };

    let [arm] = arms.as_slice() else {
        return;
    };

    let SelectArm::MatchReceive {
        receive_expression, ..
    } = arm
    else {
        return;
    };

    let Some(receive_text) = expression_text(state.source(), receive_expression) else {
        return;
    };

    let select_keyword_span = Span::new(span.file_id, span.byte_offset, 6);
    state.sink.push(diagnostics::lint::single_arm_select(
        &select_keyword_span,
        receive_text,
    ));
}
