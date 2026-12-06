use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::Type;

pub fn propagate_on_partial(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use `?` on `Partial`")
        .infer_code("propagate_on_partial")
        .label(&span, "`Partial` requires explicit `match`")
        .help(
            "Use `match` to handle `Ok`, `Err`, and `Both` explicitly. \
             The `?` operator is incompatible with `Partial` because it has \
             three variants.",
        )
}

pub fn try_requires_result_or_option(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("try_requires_result_or_option")
        .label(&span, "expects `Result` or `Option`")
        .help("Use the `?` operator only on `Result` or `Option`")
}

pub fn try_return_type_mismatch(expected: &str, actual_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("try_return_type_mismatch")
        .label(
            &span,
            format!(
                "expects `{}`, but function returns `{}`",
                expected, actual_ty
            ),
        )
        .help(format!(
            "Change the function return type to `{}` or remove the `?` operator",
            expected
        ))
}

pub fn cannot_propagate_error(declared: &str, operand: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot propagate error")
        .infer_code("cannot_propagate_error")
        .expected_found_label(&span, declared, operand)
        .help(propagation_framing_help(declared, operand))
}

fn propagation_framing_help(declared: &str, operand: &str) -> String {
    format!(
        "Convert the error to `{declared}` with `.map_err(...)`. `?` cannot propagate `{operand}` as `{declared}`"
    )
}

pub fn propagate_in_condition(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` cannot be used inside a condition")
        .infer_code("propagate_in_condition")
        .label(&span, "`?` inside condition")
        .help("Bind the result first: `let val = expression?; if val { ... }`")
}

pub fn propagate_in_assert(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` cannot be used inside `assert`")
        .infer_code("propagate_in_assert")
        .label(&span, "`?` inside `assert`")
        .help("Bind the result first: `let val = expression?; assert val`")
}

pub fn propagate_in_defer(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `?` in `defer`")
        .infer_code("propagate_in_defer")
        .label(&span, "`?` not allowed here")
        .help("Handle the error inside a `defer` block: `defer { if let Err(e) = file.close() { log(e); } }`. `defer` in combination with `?` is not allowed due to confusing semantics")
}

pub fn failure_propagation_in_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Failure propagation in expression position")
        .infer_code("failure_propagation_in_expression")
        .label(
            &span,
            "`Err(..)?` and `None?` always early-return and never produce a value",
        )
        .help("Use `return Err(..)` or `return None` instead")
}
