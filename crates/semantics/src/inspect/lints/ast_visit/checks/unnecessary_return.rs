use crate::inspect::walk::FileVisitState;
use diagnostics::LocalSink;
use diagnostics::{Edit, Fix};
use syntax::ast::{Expression, Span};

pub(crate) fn check_unnecessary_return(expression: &Expression, state: &FileVisitState) {
    let Expression::Function { body, .. } = expression else {
        return;
    };
    let Some(body) = body.definition() else {
        return;
    };

    check_tail_returns(body, state.sink);
}

fn check_tail_returns(expression: &Expression, sink: &LocalSink) {
    match expression {
        Expression::Return {
            expression: value,
            span,
            ..
        } => {
            if !matches!(value.as_ref(), Expression::Unit { .. }) {
                let prefix = Span::new(
                    span.file_id,
                    span.byte_offset,
                    value.get_span().byte_offset - span.byte_offset,
                );
                sink.push(
                    diagnostics::lint::unnecessary_return(span)
                        .with_fix(Fix::new("Drop `return`", Edit::deletion(prefix))),
                );
            }
        }
        Expression::Block { items, .. } => {
            if let Some(last) = items.last() {
                check_tail_returns(last, sink);
            }
        }
        Expression::If {
            consequence,
            alternative,
            ..
        } => {
            check_tail_returns(consequence, sink);
            if let Some(alternative) = alternative {
                check_tail_returns(alternative, sink);
            }
        }
        Expression::IfLet {
            consequence,
            alternative,
            ..
        } => {
            check_tail_returns(consequence, sink);
            if let Some(alternative) = alternative.expression() {
                check_tail_returns(alternative, sink);
            }
        }
        Expression::Match { arms, .. } => {
            for arm in arms {
                check_tail_returns(&arm.expression, sink);
            }
        }
        _ => {}
    }
}
