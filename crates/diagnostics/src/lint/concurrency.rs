use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn waitgroup_add_in_task(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("`WaitGroup.Add` inside a `task`")
        .lint(Lint::waitgroup_add_in_task)
        .label(span, "may run after `Wait`")
        .help(
            "Prefer `wg.Go(|| ...)`, which counts the task and starts it in one step and runs `Done` for you, or move `Add` before the `task`",
        )
}

pub fn manual_waitgroup_go(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `WaitGroup.Go`")
        .lint(Lint::manual_waitgroup_go)
        .label(span, "counts the next `task`")
        .help(
            "Prefer `wg.Go(|| ...)`, which counts the task and starts it in one step and runs `Done` for you",
        )
}

pub fn task_argument_call(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Call evaluated before the `task` starts")
        .lint(Lint::task_argument_call)
        .label(span, "runs on the caller")
        .help(
            "Move the work into a `task { ... }` block to run it in the task, or bind it with `let` first to make the order visible",
        )
}

pub fn lost_cancel(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Context leaking")
        .lint(Lint::lost_cancel)
        .label(span, "never called")
        .help(
            "Call this cancel function (usually `defer cancel()`) to release the context, or it leaks until the parent is canceled",
        )
}
