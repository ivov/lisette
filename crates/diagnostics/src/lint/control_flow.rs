use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn try_block_no_success_path(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Ineffective `try` block")
        .lint(Lint::try_block_no_success_path)
        .label(span, "always propagates")
        .help("A `try` block is effective only if the expression may succeed or fail")
}

pub fn verbose_failure_propagation(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Verbose failure propagation")
        .lint(Lint::verbose_failure_propagation)
        .label(span, "re-returns the failure by hand")
        .help("Use `?` to propagate the failure concisely")
}

pub fn regexp_in_loop(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Regexp recompiled on every iteration")
        .lint(Lint::regexp_in_loop)
        .label(span, "recompiled")
        .help(
            "Compile the pattern once outside the loop and reuse it: `regexp.MustCompile`, or `regexp.Compile` to keep the error",
        )
}

pub fn loop_runs_once(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Loop runs at most once")
        .lint(Lint::loop_runs_once)
        .label(span, "the body always exits before looping back")
        .help(
            "Make the exit conditional, or remove the loop. The body always exits on the first iteration, so the loop never repeats.",
        )
}

pub fn unnecessary_continue(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary `continue`")
        .lint(Lint::unnecessary_continue)
        .label(span, "redundant")
        .help("Remove the `continue`. The loop already continues once its body ends")
}

pub fn unconditional_recursion(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unconditional recursion")
        .lint(Lint::unconditional_recursion)
        .label(span, "recurses on every path")
        .help(format!(
            "Add a base case that returns without recursing. `{name}` always calls itself, so it overflows the stack instead of returning"
        ))
}

pub fn unnecessary_return(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary `return`")
        .lint(Lint::unnecessary_return)
        .label(span, "redundant in tail position")
        .help("Drop `return` and keep the value. The final expression of a function is its return value")
}

pub fn identical_if_branches(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Identical if-else branches")
        .lint(Lint::identical_if_branches)
        .label(span, "both branches are equivalent")
        .help("Remove the `if` and keep a single copy of the branch body")
}

pub fn collapsible_if(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Collapsible `if`")
        .lint(Lint::collapsible_if)
        .label(span, "can be merged into the outer `if`")
        .help("Merge this nested `if` into the outer condition with `&&`")
}

pub fn collapsible_else_if(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Collapsible `else if`")
        .lint(Lint::collapsible_else_if)
        .label(span, "can join the `else`")
        .help("Remove the braces around this `if` and write it as `else if`")
}

pub fn redundant_else(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `else`")
        .lint(Lint::redundant_else)
        .label(span, "unnecessary")
        .help(
            "Drop `else` and move its body to follow the `if`. The `if` branch always exits, so the `else` only adds nesting",
        )
}

pub fn unnecessary_bool_assignment(
    span: &Span,
    target: &str,
    condition: &str,
    negate: bool,
) -> LisetteDiagnostic {
    let help = if negate {
        format!("Replace the `if` with `{target} = !({condition})`")
    } else {
        format!("Replace the `if` with `{target} = {condition}`")
    };
    LisetteDiagnostic::info("Unnecessary boolean assignment")
        .lint(Lint::unnecessary_bool_assignment)
        .label(span, "can be simpler")
        .help(help)
}

pub fn single_element_loop(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Loop over a single element")
        .lint(Lint::single_element_loop)
        .label(span, "only one element")
        .help("Bind the element with `let` and remove the loop. The loop body runs once")
}

pub fn while_let_loop(span: &Span, pattern: &str, subject: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `while let`")
        .lint(Lint::while_let_loop)
        .label(span, "can be a `while let`")
        .help(format!(
            "Replace the `loop` and `match` with `while let {pattern} = {subject}`"
        ))
}

pub fn unnecessary_question_mark(span: &Span, wrapper: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `?` in `{wrapper}`"))
        .lint(Lint::unnecessary_question_mark)
        .label(span, "can be simpler")
        .help(format!("Replace `{wrapper}(x?)` with `x`"))
}

pub fn let_and_return(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant binding before return")
        .lint(Lint::let_and_return)
        .label(span, "bound and immediately returned")
        .help("Return the value directly instead of binding it first")
}

pub fn redundant_rebinding(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant rebinding")
        .lint(Lint::redundant_rebinding)
        .label(span, format!("rebinds `{name}` to itself"))
        .help(format!(
            "Remove `let {name} = {name}`. The existing `{name}` already refers to this value, so rebinding it does nothing."
        ))
}

pub fn eager_split_in_loop(span: &Span, original: &str, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary slice")
        .lint(Lint::eager_split_in_loop)
        .label(span, "only this loop reads it")
        .help(format!(
            "Use `{replacement}`, which returns the same parts one at a time. `{original}` allocates a slice that only this loop reads"
        ))
}

pub fn exit_after_defer(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("`os.Exit` skips `defer`")
        .lint(Lint::exit_after_defer)
        .label(span, "exits before `defer` can run")
        .help(
            "Run the cleanup before exiting instead of deferring it. `os.Exit` will terminate the process without running deferred calls",
        )
}

pub fn unnecessary_range_loop(span: &Span, collection: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary range loop")
        .lint(Lint::unnecessary_range_loop)
        .label(span, "can be simpler")
        .help(format!(
            "Iterate directly over the elements with `for value in {collection}`. This loop exposes the index only to access elements of `{collection}`"
        ))
}
