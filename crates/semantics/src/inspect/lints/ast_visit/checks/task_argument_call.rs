use diagnostics::lint;
use std::iter::once;

use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use syntax::ast::Expression;
use syntax::program::{CallOperation, Definition};
use syntax::resolution::resolved_definition_name;

use super::helpers::is_variant_constructor;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Task {
        expression: operand,
        ..
    } = expression
    else {
        return;
    };
    check_task_call_inputs(operand, state);
}

fn check_task_call_inputs(call: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        spread,
        ..
    } = call
    else {
        return;
    };
    for part in once(callee.as_ref())
        .chain(args.iter())
        .chain(spread.as_deref())
    {
        check_eager_calls(part, state);
    }
}

fn check_eager_calls(expression: &Expression, state: &FileVisitState) {
    match expression {
        Expression::Lambda { .. } | Expression::Task { .. } => return,
        Expression::Defer {
            expression: deferred,
            ..
        } => {
            check_task_call_inputs(deferred, state);
            return;
        }
        _ => {}
    }
    if let Expression::Call {
        expression: callee,
        span,
        ..
    } = expression
        && let Some(operation) = state.facts.selections().call_operation(expression)
        && *operation != CallOperation::Unavailable
        && !constructs_value(callee, operation, state.store)
    {
        state.sink.push(lint::task_argument_call(span));
        return;
    }
    for child in expression.children() {
        check_eager_calls(child, state);
    }
}

fn constructs_value(callee: &Expression, operation: &CallOperation, store: &Store) -> bool {
    matches!(
        operation,
        CallOperation::TupleStructConstructor { .. } | CallOperation::NativeConstructor { .. }
    ) || resolved_definition_name(callee).is_some_and(|qualified| {
        store
            .get_definition(qualified)
            .is_some_and(Definition::is_type_definition)
            || is_variant_constructor(qualified, store)
    })
}
