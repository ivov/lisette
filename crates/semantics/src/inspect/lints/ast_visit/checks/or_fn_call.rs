use crate::inspect::walk::FileVisitState;
use crate::model::facts::Selections;
use crate::model::store::Store;
use diagnostics::lint;
use syntax::ast::Expression;
use syntax::program::CallOperation;
use syntax::resolution::resolved_definition_name;

use super::helpers::{contains_jump_or_defer, is_variant_constructor};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression
    else {
        return;
    };
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.as_ref()
    else {
        return;
    };

    let eager = member.as_str();
    let (lazy, eager_argument, allows_result, allows_partial) = match eager {
        "unwrap_or" => {
            let [default] = args.as_slice() else {
                return;
            };
            ("unwrap_or_else", default, true, true)
        }
        "ok_or" => {
            let [err] = args.as_slice() else {
                return;
            };
            ("ok_or_else", err, false, false)
        }
        "map_or" => {
            let [default, _mapper] = args.as_slice() else {
                return;
            };
            ("map_or_else", default, true, false)
        }
        _ => return,
    };

    if contains_jump_or_defer(eager_argument) {
        return;
    }

    if !contains_non_constructor_call(eager_argument, state.facts.selections(), state.store) {
        return;
    }

    let receiver_ty = &receiver.get_type();
    let supported = receiver_ty.is_option()
        || (allows_result && receiver_ty.is_result())
        || (allows_partial && receiver_ty.is_partial());
    if !supported {
        return;
    }

    state
        .sink
        .push(lint::or_fn_call(&eager_argument.get_span(), eager, lazy));
}

fn contains_non_constructor_call(
    argument: &Expression,
    selections: &Selections,
    store: &Store,
) -> bool {
    match argument {
        Expression::Lambda { .. } => false,
        call @ Expression::Call {
            expression: callee,
            args,
            ..
        } => {
            if is_value_constructor(callee, selections.call_operation(call), store) {
                args.iter()
                    .any(|arg| contains_non_constructor_call(arg, selections, store))
            } else {
                true
            }
        }
        other => other
            .children()
            .into_iter()
            .any(|child| contains_non_constructor_call(child, selections, store)),
    }
}

fn is_value_constructor(
    callee: &Expression,
    operation: Option<&CallOperation>,
    store: &Store,
) -> bool {
    match operation {
        Some(CallOperation::TupleStructConstructor { .. }) => true,
        None
        | Some(
            CallOperation::Function
            | CallOperation::BoundMethod { .. }
            | CallOperation::Unavailable,
        ) => resolved_definition_name(callee)
            .is_some_and(|qualified| is_variant_constructor(qualified, store)),
        _ => false,
    }
}
