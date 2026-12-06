use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn never_call_in_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Never-returning call in expression position")
        .infer_code("never_call_in_expression")
        .label(&span, "this call never returns")
        .help("A call that never returns has no value to pass on. Make the call a statement")
}

pub fn defer_never_returns(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Deferred call never returns")
        .infer_code("defer_never_returns")
        .label(&span, "never returns")
        .help(
            "A deferred call runs as the function exits, and this call stops that exit. \
             Call it as a statement where the function must stop",
        )
}

pub fn never_callback_result(method: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Callback never returns")
        .infer_code("never_callback_result")
        .label(&span, format!("`{method}` needs a value from the callback"))
        .help(format!(
            "The callback never returns, so `{method}` has no value to wrap. \
             Call the function in a `match` arm instead"
        ))
}

pub enum NeverLetExit {
    ReturnOnly,
    ReturnAfterWork,
    BareReturn,
    Break,
    Continue,
    LoopWithoutBreak,
    NeverCall(Option<String>),
    EveryArm,
    EveryBranch,
    Other,
}

pub fn never_let_value(exit: NeverLetExit, span: Span) -> LisetteDiagnostic {
    let (label, help) = match exit {
        NeverLetExit::ReturnOnly => (
            "exits the function, not the block".to_string(),
            "Bind the value directly, without the block".to_string(),
        ),
        NeverLetExit::ReturnAfterWork => (
            "exits the function, not the block".to_string(),
            "End the block with the value, without `return`".to_string(),
        ),
        NeverLetExit::BareReturn => (
            "exits the function, not the block".to_string(),
            "Use `return` as a statement, outside the `let`".to_string(),
        ),
        NeverLetExit::Break => (
            "exits the loop, not the block".to_string(),
            "Use `break` as a statement, outside the `let`".to_string(),
        ),
        NeverLetExit::Continue => (
            "starts the next loop iteration".to_string(),
            "Use `continue` as a statement, outside the `let`".to_string(),
        ),
        NeverLetExit::LoopWithoutBreak => (
            "this loop has no `break`".to_string(),
            "End the loop with `break` and the value".to_string(),
        ),
        NeverLetExit::NeverCall(Some(name)) => (
            format!("`{name}` never returns"),
            format!("Call `{name}` as a statement, without the `let`"),
        ),
        NeverLetExit::NeverCall(None) => (
            "this call never returns".to_string(),
            "Make the call a statement, without the `let`".to_string(),
        ),
        NeverLetExit::EveryArm => (
            "every arm exits".to_string(),
            "End at least one arm with a value".to_string(),
        ),
        NeverLetExit::EveryBranch => (
            "every branch exits".to_string(),
            "End at least one branch with a value".to_string(),
        ),
        NeverLetExit::Other => (
            "never produces a value".to_string(),
            "Remove the `let` and keep the code as a statement".to_string(),
        ),
    };
    LisetteDiagnostic::error("No value to bind")
        .infer_code("never_let_value")
        .label(&span, label)
        .help(help)
}

pub fn never_function_value(expected: &str, found: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .expected_found_label(&span, expected, found)
        .help("A function that returns `Never` fits only where a function that returns `Never` is expected. Wrap the call in a closure, for example `|| fail()`")
}
