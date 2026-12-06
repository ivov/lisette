use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;
use syntax::types::Type;

const CONTROL_FLOW_IN_EXPRESSION: &str = "control_flow_in_expression";

pub fn is_control_flow_in_expression(diagnostic: &LisetteDiagnostic) -> bool {
    diagnostic.has_code("infer", CONTROL_FLOW_IN_EXPRESSION)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchedTailKind {
    Result,
    Option,
    Partial,
    Value,
}

impl MismatchedTailKind {
    pub fn allow_alias(&self) -> Lint {
        match self {
            Self::Result => Lint::unused_result,
            Self::Option => Lint::unused_option,
            Self::Partial => Lint::unused_partial,
            Self::Value => Lint::unused_value,
        }
    }
}

pub fn mismatched_return_value(
    actual_span: &Span,
    actual_ty: &str,
    expected_span: &Span,
    expected_ty: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Mismatch between return type and return value")
        .infer_code("mismatched_return_value")
        .primary_label(actual_span, format!("returns `{}`", actual_ty))
        .label(
            expected_span,
            format!("has `{}` as implicit return type", expected_ty),
        )
        .help(format!(
            "If the `{}` return type is intended, discard the return value with `let _ = ...`. If the `{}` return value is intended, add `-> {}` to the function signature.",
            expected_ty, actual_ty, actual_ty
        ))
}

pub fn statement_as_tail(span: Span, expected: &Type) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Missing value at end of block")
        .infer_code("statement_as_tail")
        .label(&span, "produces `()`");

    if expected.is_function() {
        return diagnostic.help(
            "The block must produce a function, but it ends in a statement. \
             End the block with a function, or write a closure, e.g. `|| { ... }`",
        );
    }

    let fix = if expected.is_result() {
        let success = match expected.get_type_params() {
            Some([ok, ..]) if ok.is_unit() => "Ok(())",
            _ => "Ok(value)",
        };
        format!("End the block with `{}` or `Err(...)`.", success)
    } else if expected.is_option() {
        "End the block with `Some(value)` or `None`.".to_string()
    } else {
        format!(
            "End the block with an expression that produces `{}`.",
            expected
        )
    };

    diagnostic.help(format!("{} The block must produce `{}`.", fix, expected))
}

pub fn branch_type_mismatch(
    branch_ty: &Type,
    branch_span: Span,
    result_ty: &Type,
) -> LisetteDiagnostic {
    let (branch_name, result_name) = Type::stringify_pair(branch_ty, result_ty);

    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(
            &branch_span,
            format!(
                "this branch produces `{}`, not `{}`",
                branch_name, result_name
            ),
        )
        .help("All branches must produce the same type when used as a value")
}

pub fn try_block_empty(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty `try` block")
        .infer_code("try_block_empty")
        .label(&span, "no expressions to propagate from")
        .help("Ensure the `try` block contains at least one expression")
}

pub fn try_block_no_question_mark(try_keyword_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Useless `try` block")
        .infer_code("try_block_no_question_mark")
        .label(&try_keyword_span, "no `?` operator found")
        .help("A `try` block must contain at least one `?` for propagation")
}

pub fn try_block_mixed_carriers(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Mixed `try` block")
        .infer_code("try_block_mixed_carriers")
        .label(&span, "mixing `Option` and `Result`")
        .help("A `try` block must use either all `Option` operations or all `Result` operations")
}

pub fn break_outside_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` outside loop")
        .infer_code("break_outside_loop")
        .label(&span, "not inside a loop")
        .help("`break` can only be used inside `loop`, `for`, or `while`")
}

pub fn continue_outside_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` outside loop")
        .infer_code("continue_outside_loop")
        .label(&span, "not inside a loop")
        .help("`continue` can only be used inside `loop`, `for`, or `while`")
}

pub fn nested_function(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Nested function declaration")
        .infer_code("nested_function")
        .label(&span, "functions can only be declared at top level")
        .help("Use a lambda instead: `|x| x + 1` or `|x| { ... }`")
}

pub fn try_block_return(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` in `try` block")
        .infer_code("try_block_return")
        .label(&span, "not inside a function")
        .help("Use `return` inside a function, or use `Err(...)?` to exit the `try` block early")
}

pub fn try_block_break(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` in `try` block")
        .infer_code("try_block_break")
        .label(&span, "not inside a loop")
        .help("Use `break` inside a loop, or use `Err(...)?` to exit the `try` block early")
}

pub fn try_block_continue(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` in `try` block")
        .infer_code("try_block_continue")
        .label(&span, "not inside a loop")
        .help("Use `continue` inside a loop, or use `Err(...)?` to exit the `try` block early")
}

pub fn try_block_defer(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`defer` in `try` block")
        .infer_code("try_block_defer")
        .label(&span, "not inside a function")
        .help("Move the `defer` outside the `try` block, so it runs when the function returns")
}

pub fn recover_block_empty(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Empty `recover` block")
        .infer_code("recover_block_empty")
        .label(&span, "no expressions that could panic")
        .help("Ensure the `recover` block contains at least one expression that may panic")
}

pub fn recover_cannot_use_question_mark(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` in `recover` block")
        .infer_code("recover_cannot_use_question_mark")
        .label(&span, "cannot propagate to `recover` block")
        .help("Use a `try` block inside the `recover` block, or handle the `Result` explicitly")
}

pub fn recover_block_return(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` in `recover` block")
        .infer_code("recover_block_return")
        .label(&span, "not allowed inside `recover` block")
        .help("Remove the `return`, or move it inside a nested function")
}

pub fn recover_block_break(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` in `recover` block")
        .infer_code("recover_block_break")
        .label(&span, "not allowed inside `recover` block")
        .help("Remove the `break`, or move it inside a loop within the `recover` block")
}

pub fn recover_block_continue(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` in `recover` block")
        .infer_code("recover_block_continue")
        .label(&span, "not allowed inside `recover` block")
        .help("Remove the `continue`, or move it inside a loop within the `recover` block")
}

pub fn recover_block_defer(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`defer` in `recover` block")
        .infer_code("recover_block_defer")
        .label(&span, "not inside a function")
        .help("Move the `defer` outside the `recover` block, so it runs when the function returns")
}

pub fn empty_body_return_mismatch(expected_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(
            &span,
            format!("promises `{}`, but returns `()`", expected_ty),
        )
        .help(
            "Return a value or change the return type annotation to `()`. An empty function body implicitly returns `()`",
        )
}

pub fn task_in_expression_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `task`")
        .infer_code("task_in_expression_position")
        .label(&span, "produces no value")
        .help("Move `task` to its own statement")
}

pub fn defer_in_expression_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `defer`")
        .infer_code("defer_in_expression_position")
        .label(&span, "produces no value")
        .help("Move `defer` to its own statement")
}

pub fn break_value_in_non_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` with value in non-`loop` loop")
        .infer_code("break_value_in_non_loop")
        .label(&span, "`break` with value only allowed in `loop`")
        .help("In `for` and `while` loops, use `break` without a value. `break` with a value is only meaningful in `loop` expressions, which can return the value.")
}

pub fn loop_produces_no_value(span: &Span, keyword: &str, expected_ty: &str) -> LisetteDiagnostic {
    let keyword_span = Span::new(span.file_id, span.byte_offset, keyword.len() as u32);
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("loop_produces_no_value")
        .label(
            &keyword_span,
            format!("evaluates to `()`, but expected `{expected_ty}` here"),
        )
        .help(format!(
            "Use `loop` with `break <value>` to produce a value during iteration. `{keyword}` loops are for side effects and always evaluate to `()`."
        ))
}

pub fn defer_in_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`defer` inside loop")
        .infer_code("defer_in_loop")
        .label(&span, "not allowed inside loop")
        .help("Wrap the loop body in a helper function, e.g. `fn process(file: File) { defer file.close(); ... }` and call it in the loop: `for f in files { process(f); }`")
}

pub fn empty_infinite_loop(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty infinite loop")
        .infer_code("empty_infinite_loop")
        .label(span, "busy-spins")
        .help(
            "Block on a channel, call `time.Sleep`, or add a `break`. An empty `loop` spins forever at 100% CPU.",
        )
}

pub fn unchanging_loop_condition(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Loop condition never changes")
        .infer_code("unchanging_loop_condition")
        .label(span, "the loop either never runs or never ends")
        .help(
            "Nothing in the loop body changes this condition. Did you forget to update a variable, or mean to `break` out of the loop?",
        )
}

pub fn deferred_lock(span: Span, locked: &str, unlock: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Deferred `{locked}` instead of `{unlock}`"))
        .infer_code("deferred_lock")
        .label(&span, "re-locks at function exit")
        .help(format!(
            "Deferring `{locked}` re-acquires the lock when the function returns, deadlocking the next caller. Did you mean `{unlock}`?"
        ))
}

pub fn return_in_defer_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` in `defer` block")
        .infer_code("return_in_defer_block")
        .label(&span, "not allowed inside `defer` block")
        .help("Remove the `return` as it only exits the `defer` block")
}

pub fn break_in_defer_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` in `defer` block")
        .infer_code("break_in_defer_block")
        .label(&span, "not allowed inside `defer` block")
        .help("Remove the `break`, or move it inside a loop within the `defer` block")
}

pub fn continue_in_defer_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` in `defer` block")
        .infer_code("continue_in_defer_block")
        .label(&span, "not allowed inside `defer` block")
        .help("Remove the `continue`, or move it inside a loop within the `defer` block")
}

pub fn control_flow_in_expression(keyword: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!(
        "`{}` cannot be used in expression position",
        keyword
    ))
    .infer_code(CONTROL_FLOW_IN_EXPRESSION)
    .label(
        &span,
        format!("`{}` is a statement and cannot produce a value", keyword),
    )
    .help(format!(
        "Use `{}` as a standalone statement instead",
        keyword
    ))
}
