use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::Expression;

use super::helpers::{is_eager_safe, is_eager_safe_mapper, method_call};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Some((map_call, args, span)) = method_call(expression, "unwrap_or") else {
        return;
    };
    let [default] = args else {
        return;
    };

    if !is_eager_safe(default) {
        return;
    }

    let Some((map_receiver, map_args, _)) = method_call(map_call, "map") else {
        return;
    };
    let [mapper] = map_args else {
        return;
    };
    if !is_eager_safe_mapper(mapper) {
        return;
    }

    let receiver_ty = &map_receiver.get_type();
    if !receiver_ty.is_option() && !receiver_ty.is_result() {
        return;
    }

    state.sink.push(lint::map_unwrap_or(span));
}
