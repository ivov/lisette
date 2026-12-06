use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::Expression;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Assignment {
        target,
        value,
        span,
        ..
    } = expression
    else {
        return;
    };

    let (
        Expression::Identifier {
            value: target_name, ..
        },
        Expression::Identifier {
            value: value_name, ..
        },
    ) = (target.as_ref(), value.as_ref())
    else {
        return;
    };

    if target_name != value_name {
        return;
    }

    state.sink.push(lint::self_assignment(span));
}
