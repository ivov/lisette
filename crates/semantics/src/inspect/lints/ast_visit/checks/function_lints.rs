use crate::inspect::walk::{FileVisitState, FunctionRole};
use syntax::ast::Expression;
use syntax::program::resolved_callee;

use super::{exit_after_defer, unconditional_recursion, waitgroup};

pub(crate) fn check_function_lints(
    expression: &Expression,
    state: &FileVisitState,
    role: FunctionRole<'_>,
    body_contents: FunctionBodyContents,
) {
    if body_contents.has_task && body_contents.has_waitgroup_call {
        waitgroup::check_waitgroup(expression, state);
    }
    if body_contents.has_defer && body_contents.has_exit_call {
        exit_after_defer::check_exit_after_defer(expression, state);
    }
    if body_contents.has_self_call {
        unconditional_recursion::check_unconditional_recursion(expression, state, role);
    }
}

fn recursive_target_fingerprint(
    expression: &Expression,
    state: &FileVisitState,
    role: FunctionRole<'_>,
) -> Option<(usize, u64)> {
    let Expression::Function { name, .. } = expression else {
        return None;
    };
    let package = state.package_id();
    let (length, hash) = match role {
        FunctionRole::Free => (
            package.len() + 1 + name.len(),
            fingerprint_segments(&[package, name]),
        ),
        FunctionRole::ImplMethod { type_name } => (
            package.len() + 1 + type_name.len() + 1 + name.len(),
            fingerprint_segments(&[package, type_name, name]),
        ),
        FunctionRole::InterfaceMethod { .. } => return None,
    };
    Some((length, hash))
}

fn fingerprint_segments(segments: &[&str]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for (index, segment) in segments.iter().enumerate() {
        if index != 0 {
            hash = (hash ^ u64::from(b'.')).wrapping_mul(0x100000001b3);
        }
        for byte in segment.bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    hash
}

pub(crate) struct FunctionBodyContents {
    has_defer: bool,
    has_exit_call: bool,
    has_task: bool,
    has_waitgroup_call: bool,
    has_self_call: bool,
    own_name_fingerprint: Option<(usize, u64)>,
}

impl FunctionBodyContents {
    pub(crate) fn new(
        expression: &Expression,
        state: &FileVisitState,
        role: FunctionRole<'_>,
    ) -> Self {
        Self {
            has_defer: false,
            has_exit_call: false,
            has_task: false,
            has_waitgroup_call: false,
            has_self_call: false,
            own_name_fingerprint: recursive_target_fingerprint(expression, state, role),
        }
    }

    pub(crate) fn observe(&mut self, expression: &Expression) {
        match expression {
            Expression::Defer { .. } => self.has_defer = true,
            Expression::Task { .. } => self.has_task = true,
            Expression::Call {
                expression: callee, ..
            } => {
                self.has_exit_call |= exit_after_defer::is_os_exit(callee);
                self.has_waitgroup_call |= waitgroup::waitgroup_method(callee).is_some();
                self.has_self_call |= self.own_name_fingerprint.is_some_and(|target| {
                    resolved_callee(callee).is_some_and(|resolved| {
                        let qualified_name = resolved.qualified_name();
                        qualified_name.len() == target.0
                            && fingerprint_segments(&[qualified_name.as_str()]) == target.1
                    })
                });
            }
            _ => {}
        }
    }
}
