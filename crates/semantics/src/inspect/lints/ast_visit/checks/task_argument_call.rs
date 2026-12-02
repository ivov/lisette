use std::iter::once;

use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use syntax::ast::Expression;
use syntax::program::{CallOperation, Definition, PRELUDE_PACKAGE_ID, resolved_definition_name};

pub(crate) fn check_task_argument_call(expression: &Expression, state: &FileVisitState) {
    let Expression::Task {
        expression: operand,
        ..
    } = expression
    else {
        return;
    };
    check_task_call_inputs(operand.unwrap_parens(), state);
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
    let expression = expression.unwrap_parens();
    match expression {
        Expression::Lambda { .. } | Expression::Task { .. } => return,
        Expression::Defer {
            expression: deferred,
            ..
        } => {
            check_task_call_inputs(deferred.unwrap_parens(), state);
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
        state.sink.push(diagnostics::lint::task_argument_call(span));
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

fn is_variant_constructor(qualified: &str, store: &Store) -> bool {
    let Some((prefix, variant)) = qualified.rsplit_once('.') else {
        return false;
    };
    if store.variant_of(prefix, variant).is_some() {
        return true;
    }
    prefix == PRELUDE_PACKAGE_ID
        && ["prelude.Option", "prelude.Result", "prelude.Partial"]
            .iter()
            .any(|enum_name| store.variant_of(enum_name, variant).is_some())
}
