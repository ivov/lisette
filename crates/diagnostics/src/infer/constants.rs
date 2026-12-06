use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn const_reads_runtime_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`const` reads a value that is not a constant")
        .infer_code("const_requires_simple_expression")
        .label(&span, format!("`{name}` is not a constant"))
        .help(format!(
            "A `const` initializer can use only literals and other constants. Use `let` to bind a value computed from `{name}`"
        ))
}

pub fn const_disallows_composite(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Composite value in `const`")
        .infer_code("const_disallows_composite")
        .label(&span, "not allowed")
        .help(
            "Use a function that returns the value. `const` only accepts primitive values: `bool`, `int`, `float`, and `string`",
        )
}

pub fn const_cycle(cycle: &[String], span: Span) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::error("`const` init cycle")
        .infer_code("const_cycle")
        .help("`const` initializers cannot refer to themselves, either directly or transitively");
    diagnostic = if cycle.len() == 1 {
        diagnostic.label(&span, "self-reference")
    } else {
        let chain = cycle
            .iter()
            .map(|name| format!("`{}`", name))
            .collect::<Vec<_>>()
            .join(" → ");
        diagnostic.label(&span, format!("cycle: {} → `{}`", chain, cycle[0]))
    };
    diagnostic
}

pub fn unknown_in_const_annotation(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Unknown` in `const` annotation")
        .infer_code("unknown_in_const_annotation")
        .label(&span, "invalid annotation")
        .help("`Unknown` cannot be used to annotate a constant")
}

pub fn decimal_file_mode(span: &Span, value: u64) -> LisetteDiagnostic {
    LisetteDiagnostic::error("File permission written in decimal")
        .infer_code("decimal_file_mode")
        .label(span, format!("decimal {value} is octal 0o{value:o}"))
        .help(
            "Use a `0o` prefix (for example `0o644`) so the bits line up with the rwx triples. File permissions are conventionally written in octal.",
        )
}

pub fn oversized_shift(
    span: &Span,
    type_name: &str,
    bit_width: u32,
    shift_amount: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Shift amount exceeds integer width")
        .infer_code("oversized_shift")
        .label(span, "shift exceeds width")
        .help(format!(
            "`{type_name}` is {bit_width} bits wide, so shifting by {shift_amount} discards every bit of the value."
        ))
}

pub fn constant_too_large(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Constant too large")
        .infer_code("constant_too_large")
        .label(&span, "this constant does not fit in 512 bits")
        .help("Go limits integer constants to 512 bits. Use a smaller value")
}

pub fn constant_shift_too_large(span: &Span, shift_amount: &str, limit: u32) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Shift amount too large")
        .infer_code("shift_amount_too_large")
        .label(span, format!("shifts a constant by {shift_amount}"))
        .help(format!(
            "A shift of a constant can be at most {limit}. Shift a variable for a larger count"
        ))
}

pub fn negative_shift(span: &Span, shift_amount: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Negative shift amount")
        .infer_code("negative_shift")
        .label(span, format!("shifts by {shift_amount}"))
        .help("Shift the other way. A shift amount must be zero or greater")
}

pub fn shift_amount_too_large(span: &Span, shift_amount: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Shift amount too large")
        .infer_code("shift_amount_too_large")
        .label(span, format!("shifts by {shift_amount}"))
        .help(format!(
            "A shift amount must fit `uint`, so it cannot be more than {}",
            u64::MAX
        ))
}

pub fn integer_literal_overflow(
    target_ty: &str,
    min: i128,
    max: i128,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Integer literal overflow")
        .infer_code("integer_literal_overflow")
        .label(&span, format!("overflows `{}`", target_ty))
        .help(format!(
            "`{}` must be in range `{}` to `{}`",
            target_ty, min, max
        ))
}

pub fn constant_conversion_overflow(
    span: &Span,
    target_ty: &str,
    value: &str,
    min: i128,
    max: i128,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Constant conversion overflow")
        .infer_code("constant_conversion_overflow")
        .label(span, format!("constant `{value}` overflows `{target_ty}`"))
        .help(format!(
            "This expression always evaluates to `{value}`, and `{target_ty}` must be in range `{min}` to `{max}`"
        ))
}

pub fn constant_overflow(
    span: &Span,
    ty: &str,
    value: &str,
    min: i128,
    max: i128,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Constant overflow")
        .infer_code("constant_overflow")
        .label(span, format!("constant `{value}` overflows `{ty}`"))
        .help(format!(
            "This expression always evaluates to `{value}`, and `{ty}` must be in range `{min}` to `{max}`"
        ))
}

pub fn float_literal_overflow(target_ty: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Float literal overflow")
        .infer_code("float_literal_overflow")
        .label(&span, format!("value overflows `{}`", target_ty))
        .help(format!(
            "Use `{}` for larger values, or ensure the value fits in `{}`",
            if target_ty == "complex64" {
                "complex128"
            } else {
                "float64"
            },
            target_ty
        ))
}

pub fn const_before_declaration(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot use `{name}` before its declaration"))
        .infer_code("const_before_declaration")
        .label(&span, "local constant is not initialized yet")
        .help("Move the constant declaration before this use")
}

pub fn const_requires_simple_expression(
    span: Span,
    literal_form: Option<&str>,
    in_function: bool,
) -> LisetteDiagnostic {
    let help = match literal_form {
        Some(form) => format!("Write the literal directly: `{form}`"),
        None if in_function => "Use `let` for computed values".to_string(),
        None => "Call a function that returns the value".to_string(),
    };
    LisetteDiagnostic::error("`const` requires a simple expression")
        .infer_code("const_requires_simple_expression")
        .label(&span, "not a simple expression")
        .help(help)
}

pub fn complex_sub_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Complex expression used as sub-expression")
        .infer_code("complex_sub_expression")
        .label(&span, "expected simple expression")
        .help("Hoist to a `let` binding")
}
