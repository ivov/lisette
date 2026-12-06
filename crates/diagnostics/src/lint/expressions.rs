use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn unnecessary_reference(span: &Span, name: Option<&str>) -> LisetteDiagnostic {
    let (label, help) = match name {
        Some(n) => (
            format!("`{}` is already a reference", n),
            format!("Remove the `&` operator from `{}`", n),
        ),
        None => (
            "value is already a reference".to_string(),
            "Remove the `&` operator".to_string(),
        ),
    };
    LisetteDiagnostic::info("Unnecessary `&`")
        .lint(Lint::unnecessary_reference)
        .label(span, label)
        .help(help)
}

pub fn redundant_operation(span: &Span, always: Option<&str>) -> LisetteDiagnostic {
    match always {
        Some(value) => LisetteDiagnostic::info(format!("Operation always evaluates to `{value}`"))
            .lint(Lint::redundant_operation)
            .label(span, "the other operand cannot change the result")
            .help(format!("Simplify this operation to `{value}`")),
        None => LisetteDiagnostic::info("Operation has no effect")
            .lint(Lint::redundant_operation)
            .label(span, "one operand leaves the other unchanged")
            .help("Simplify this operation to its other operand"),
    }
}

pub fn unnecessary_min_or_max(span: &Span, op: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `{op}` call"))
        .lint(Lint::unnecessary_min_or_max)
        .label(span, "always returns the same operand")
        .help(format!(
            "Replace this `{op}` with the operand it always returns. The call has no effect."
        ))
}

pub fn manual_min_max(span: &Span, op: &str, extreme: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Manual `{op}()`"))
        .lint(Lint::manual_min_max)
        .label(span, format!("can use `{op}()`"))
        .help(format!(
            "This `if` returns the {extreme} of its two operands, same as `{op}()`"
        ))
}

pub fn integer_division_to_zero(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Integer division is always `0`")
        .lint(Lint::integer_division_to_zero)
        .label(span, "the numerator is smaller in magnitude")
        .help(
            "Dividing these integer literals truncates to `0` because the numerator is smaller in magnitude than the denominator. Did you mean floating-point division?",
        )
}

pub fn almost_swapped(span: &Span, first: &str, second: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Variables are not swapped")
        .lint(Lint::almost_swapped)
        .label(span, "does not swap values")
        .help(format!(
            "Save one value in a temporary variable first. `{first} = {second}` overwrites `{first}`, so `{second} = {first}` writes `{second}`'s own value back and the original `{first}` is lost"
        ))
}

pub fn self_assignment(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Self-assignment")
        .lint(Lint::self_assignment)
        .label(span, "assigning to itself")
        .help("Correct this assignment")
}

pub fn manual_compound_assignment(span: &Span, symbol: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual compound assignment")
        .lint(Lint::manual_compound_assignment)
        .label(span, "can be simpler")
        .help(format!("Use the `{symbol}` compound assignment operator"))
}

pub fn misrefactored_compound_assignment(
    span: &Span,
    target: &str,
    compound: &str,
    other: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn(format!("Compound assignment repeats `{target}`"))
        .lint(Lint::misrefactored_compound_assignment)
        .label(span, format!("uses `{target}` twice"))
        .help(format!(
            "To apply `{other}` once, write `{target} {compound} {other}`. The `{compound}` operator already includes `{target}`, so naming `{target}` again on the right applies it twice."
        ))
}

pub fn multiply_by_minus_one(span: &Span, operand: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Multiplication by `-1`")
        .lint(Lint::multiply_by_minus_one)
        .label(span, "can be simpler")
        .help(format!("Use the negation `-{operand}` instead"))
}

pub fn redundant_closure_call(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant closure call")
        .lint(Lint::redundant_closure_call)
        .label(span, "called immediately")
        .help("Drop the `(|| ...)()` wrapper and use its body directly")
}

pub fn redundant_closure(span: &Span, callee: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant closure")
        .lint(Lint::redundant_closure)
        .label(span, "can be simpler")
        .help(format!("Replace this closure with `{callee}`"))
}

pub fn excess_parens_on_condition(span: &Span, keyword: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary parentheses")
        .lint(Lint::excess_parens_on_condition)
        .label(span, "remove parentheses")
        .help(format!(
            "Lisette does not require parentheses around `{}` conditions",
            keyword
        ))
}
