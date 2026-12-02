use crate::inspect::walk::FileVisitState;
use crate::model::facts::Selections;
use syntax::ast::Expression;
use syntax::program::CallOperation;

use super::helpers::contains_jump_or_defer;

pub(crate) fn check_or_fn_call(expression: &Expression, state: &FileVisitState) {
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
    } = callee.unwrap_parens()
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

    if !contains_non_constructor_call(eager_argument, state.facts.selections()) {
        return;
    }

    let receiver_ty = receiver.get_type();
    let supported = receiver_ty.is_option()
        || (allows_result && receiver_ty.is_result())
        || (allows_partial && receiver_ty.is_partial());
    if !supported {
        return;
    }

    state.sink.push(diagnostics::lint::or_fn_call(
        &eager_argument.get_span(),
        eager,
        lazy,
    ));
}

fn contains_non_constructor_call(argument: &Expression, selections: &Selections) -> bool {
    match argument.unwrap_parens() {
        Expression::Lambda { .. } => false,
        call @ Expression::Call {
            expression: callee,
            args,
            ..
        } => {
            if is_value_constructor(callee, selections.call_operation(call)) {
                args.iter()
                    .any(|arg| contains_non_constructor_call(arg, selections))
            } else {
                true
            }
        }
        other => other
            .children()
            .into_iter()
            .any(|child| contains_non_constructor_call(child, selections)),
    }
}

fn is_value_constructor(callee: &Expression, operation: Option<&CallOperation>) -> bool {
    match operation {
        Some(CallOperation::TupleStructConstructor { .. }) => true,
        None
        | Some(
            CallOperation::Function
            | CallOperation::BoundMethod { .. }
            | CallOperation::Unavailable,
        ) => has_uppercase_leaf_name(callee),
        _ => false,
    }
}

fn has_uppercase_leaf_name(callee: &Expression) -> bool {
    match callee.unwrap_parens() {
        Expression::Identifier { value, .. } => starts_uppercase(value),
        Expression::DotAccess {
            expression: receiver,
            member,
            ..
        } => starts_uppercase(member) && receiver.get_type().as_import_namespace().is_none(),
        _ => false,
    }
}

fn starts_uppercase(name: &str) -> bool {
    name.chars().next().is_some_and(char::is_uppercase)
}
