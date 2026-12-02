use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;

use super::helpers::{expressions_equivalent, is_side_effect_free};

const DUPLICATE_ARGUMENT_TARGETS: &[(&str, &str, usize, usize)] = &[
    ("go:math", "Max", 0, 1),
    ("go:math", "Min", 0, 1),
    ("go:reflect", "DeepEqual", 0, 1),
    ("go:bytes", "Equal", 0, 1),
    ("go:bytes", "Compare", 0, 1),
    ("go:bytes", "EqualFold", 0, 1),
    ("go:strings", "Compare", 0, 1),
    ("go:strings", "EqualFold", 0, 1),
    ("go:strings", "Replace", 1, 2),
    ("go:strings", "ReplaceAll", 1, 2),
];

pub(crate) fn check_duplicate_arguments(expression: &Expression, state: &FileVisitState) {
    let Expression::Call {
        expression: callee,
        args,
        span,
        ..
    } = expression
    else {
        return;
    };

    let Expression::DotAccess {
        expression: namespace,
        member,
        ..
    } = callee.unwrap_parens()
    else {
        return;
    };

    let namespace_ty = namespace.get_type();
    let Some(package_id) = namespace_ty.as_import_namespace() else {
        return;
    };

    for (target_package, target_function, first_index, second_index) in DUPLICATE_ARGUMENT_TARGETS {
        if package_id != *target_package || member != *target_function {
            continue;
        }
        let (Some(first_arg), Some(second_arg)) = (args.get(*first_index), args.get(*second_index))
        else {
            return;
        };
        if !is_side_effect_free(first_arg) || !is_side_effect_free(second_arg) {
            return;
        }
        if !expressions_equivalent(first_arg, second_arg) {
            return;
        }
        state.sink.push(diagnostics::lint::duplicate_arguments(
            span,
            target_package,
            target_function,
        ));
        return;
    }
}
