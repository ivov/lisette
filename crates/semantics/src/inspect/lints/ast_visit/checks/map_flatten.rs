use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

use super::helpers::method_call;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((map_call, args, span)) = method_call(expression, "flatten") else {
        return;
    };
    if !args.is_empty() {
        return;
    }

    let map_call = map_call.unwrap_parens();
    let Some((map_receiver, map_args, _)) = method_call(map_call, "map") else {
        return;
    };
    if map_args.len() != 1 {
        return;
    }

    if !state.store.unaliased(&map_receiver.get_type()).is_option() {
        return;
    }

    state.sink.push(diagnostics::lint::map_flatten(span));
}
