use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn double_negation(span: &Span, is_bool: bool) -> LisetteDiagnostic {
    let (code, msg) = if is_bool {
        (Lint::double_bool_negation, "Double boolean negation")
    } else {
        (Lint::double_int_negation, "Double numeric negation")
    };

    LisetteDiagnostic::warn(msg)
        .lint(code)
        .label(span, "accidental double negation")
        .help("Remove one of the negation operators")
}

pub fn negated_equality(span: &Span, is_equal: bool) -> LisetteDiagnostic {
    let (from, to) = if is_equal {
        ("!(a == b)", "a != b")
    } else {
        ("!(a != b)", "a == b")
    };

    LisetteDiagnostic::info("Negated equality comparison")
        .lint(Lint::negated_equality)
        .label(span, "can be simpler")
        .help(format!("Rewrite `{from}` as `{to}`"))
}

pub fn self_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn("Tautological comparison")
        .lint(Lint::self_comparison)
        .label(span, "comparing to itself")
        .help(format!(
            "This condition is always `{}`. Did you mean to compare different values?",
            result
        ))
}

pub fn unsigned_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .lint(Lint::unsigned_comparison)
        .label(span, "an unsigned integer is never negative")
        .help(
            "An unsigned integer is never negative, so this comparison always has the same result. Did you mean to compare to a different value?",
        )
}

pub fn type_limit_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .lint(Lint::type_limit_comparison)
        .label(span, "compares against the limit of the value's type")
        .help(format!(
            "This compares against the limit of the value's type, so this comparison is always `{result}`. Did you mean to compare to a different value?"
        ))
}

pub fn redundant_comparison(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant comparison")
        .lint(Lint::redundant_comparison)
        .label(span, "already implied by the other comparison")
        .help("Drop this comparison, since the expression is equivalent to the other side alone")
}

pub fn double_comparison(span: &Span, combined: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Comparisons can be combined")
        .lint(Lint::double_comparison)
        .label(span, format!("simplify to `{combined}`"))
        .help(format!(
            "These two comparisons cover the same operands, so they are equivalent to a single `{combined}`."
        ))
}

pub fn bad_bit_mask(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let (result, clause) = if always_true {
        ("true", "always satisfy")
    } else {
        ("false", "unable to satisfy")
    };

    LisetteDiagnostic::warn("Incompatible bit mask")
        .lint(Lint::bad_bit_mask)
        .label(span, format!("always `{result}`"))
        .help(format!(
            "Check the mask or the constant. The mask makes this value {clause} the comparison, so it is always `{result}`."
        ))
}

pub fn ineffective_bit_mask(
    span: &Span,
    mask_operator: &str,
    mask: i128,
    constant: i128,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Ineffective bit mask")
        .lint(Lint::ineffective_bit_mask)
        .label(span, "mask has no effect")
        .help(format!(
            "`{mask_operator} {mask}` does not change the result of comparing with `{constant}`, so the mask can be removed."
        ))
}

pub fn equal_operands(span: &Span, note: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Equal operands")
        .lint(Lint::equal_operands)
        .label(span, "identical operands")
        .help(format!(
            "Both operands are identical so the result {note}. Did you mean to use different operands?"
        ))
}

pub fn float_comparison(span: &Span, is_equal: bool) -> LisetteDiagnostic {
    let operator = if is_equal { "==" } else { "!=" };

    LisetteDiagnostic::warn("Exact float comparison")
        .lint(Lint::float_comparison)
        .label(span, format!("floats compared with `{operator}`"))
        .help(
            "Compare within a tolerance, e.g. `math.Abs(a - b) < c`. Floating-point results are rarely bit-exact, so `==` and `!=` may not behave as intended.",
        )
}

pub fn float_equality_without_abs(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Float equality without `abs`")
        .lint(Lint::float_equality_without_abs)
        .label(span, "difference is not wrapped in `math.Abs`")
        .help(
            "Compare the magnitude: `math.Abs(a - b) < c`. `a - b` is negative whenever `a` is below `b`, so this is also `true` when `a` is far below `b`.",
        )
}

pub fn non_negative_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .lint(Lint::non_negative_comparison)
        .label(span, "a length is never negative")
        .help(
            "A length is never negative, so this comparison always has the same result. Did you mean to compare to a different value?",
        )
}

pub fn goos_goarch_comparison(
    span: &Span,
    always_true: bool,
    const_name: &str,
    kind: &str,
    examples: &str,
) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .lint(Lint::goos_goarch_comparison)
        .label(span, format!("`runtime.{const_name}` never holds this value"))
        .help(format!(
            "`runtime.{const_name}` only ever holds a known {kind}, and this is not one. Did you mean a valid value, e.g. {examples}?"
        ))
}

pub fn duplicate_logical_operand(span: &Span, operand_text: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Duplicate logical operand")
        .lint(Lint::duplicate_logical_operand)
        .label(span, "accidental repetition")
        .help(format!("Simplify to `{operand_text}`"))
}

pub fn negated_logical_operand(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let (message, label, result, reason) = if always_true {
        (
            "Tautological logical operands",
            "always `true`",
            "true",
            "an operand or its negation always holds",
        )
    } else {
        (
            "Contradictory logical operands",
            "always `false`",
            "false",
            "an operand and its negation cannot both hold",
        )
    };

    LisetteDiagnostic::warn(message)
        .lint(Lint::negated_logical_operand)
        .label(span, label)
        .help(format!("Replace with `{result}`, since {reason}"))
}

pub fn bool_literal_comparison(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant comparison to boolean literal")
        .lint(Lint::bool_literal_comparison)
        .label(span, "can be simpler")
        .help(format!("Simplify to `{replacement}`"))
}
