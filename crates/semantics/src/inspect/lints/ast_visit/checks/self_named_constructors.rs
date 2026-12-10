use crate::inspect::walk::FileVisitState;
use diagnostics::lint;
use syntax::ast::{Annotation, Expression};
use syntax::casing::to_snake_case;
use syntax::types::SELF_TYPE_NAME;

use super::helpers::first_param_is_self;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    if state.is_typedef_file() {
        return;
    }

    let Expression::ImplBlock {
        receiver_name,
        methods,
        ..
    } = expression
    else {
        return;
    };

    if receiver_name.is_empty() {
        return;
    }

    let expected = to_snake_case(receiver_name);

    for method in methods {
        let Expression::Function {
            name,
            name_span,
            params,
            return_annotation,
            ..
        } = method
        else {
            continue;
        };

        if first_param_is_self(params) {
            continue;
        }

        if name.as_str() != expected {
            continue;
        }

        let returns_self = matches!(
            return_annotation,
            Annotation::Constructor { name: returned, .. }
                if returned == receiver_name || returned == SELF_TYPE_NAME
        );
        if !returns_self {
            continue;
        }

        state.sink.push(lint::self_named_constructors(
            name_span,
            receiver_name,
            name,
        ));
    }
}
