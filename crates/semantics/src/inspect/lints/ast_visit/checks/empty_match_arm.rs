use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

pub(crate) fn check_empty_match_arm(expression: &Expression, state: &FileVisitState) {
    let Expression::Match { arms, .. } = expression else {
        return;
    };

    for arm in arms {
        if let Expression::Block { items, span, .. } = &*arm.expression
            && items.is_empty()
        {
            state.sink.push(diagnostics::lint::empty_match_arm(span));
        }
    }
}
