use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::Expression;

use super::helpers::method_call;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((map_call, args, span)) = method_call(expression, "flatten") else {
        return;
    };
    if !args.is_empty() {
        return;
    }

    let Some((map_receiver, map_args, _)) = method_call(map_call, "map") else {
        return;
    };
    if map_args.len() != 1 {
        return;
    }

    if !map_receiver.get_type().is_option() {
        return;
    }

    state.sink.push(lint::map_flatten(span));
}
