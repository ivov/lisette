use crate::LisetteDiagnostic;
use syntax::ast::{BinaryOperator, Span};
use syntax::types::Type;

pub fn not_numeric(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("expected `int` or `float`, found `{}`", ty))
        .help("The negation operator `-` can only be used with `int` or `float`")
}

pub fn not_integer(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("expected integer type, found `{}`", ty))
        .help("The bitwise complement operator `^` can only be used with integer types")
}

pub fn not_numeric_for_binary(
    operator: &BinaryOperator,
    ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("expected `int` or `float`, found `{}`", ty))
        .help(format!(
            "The `{}` operator can only be used with `int` or `float`",
            operator
        ))
}

pub fn not_integer_for_binary(
    operator: &BinaryOperator,
    ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("expected integer type, found `{}`", ty))
        .help(format!(
            "The `{}` operator can only be used with integer types",
            operator
        ))
}

pub fn binary_operator_type_mismatch(
    operator: &BinaryOperator,
    left_ty: &Type,
    right_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    let (left_name, right_name) = Type::stringify_pair(left_ty, right_ty);
    let label_msg = format!(
        "cannot {} `{}` and `{}`",
        operator_verb(operator),
        left_name,
        right_name
    );

    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, label_msg)
        .help(format!(
            "The `{}` operator {}",
            operator,
            operator_help(operator)
        ))
}

pub fn not_orderable(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("expected orderable, found `{}`", ty))
        .help("Use comparison operators only with numeric or string types")
}

pub fn not_comparable(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("`{}` cannot be compared with `==`", ty))
        .help(format!(
            "The `==` and `!=` operators cannot be used on {reason} because they are not comparable in Go"
        ))
}

pub fn not_comparable_use_equals(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .infer_code("type_mismatch")
        .label(&span, format!("`{}` cannot be compared with `==`", ty))
        .help(format!("Use `.equals()` to compare {reason}"))
}

pub fn not_comparable_no_equals(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .infer_code("type_mismatch")
        .label(&span, format!("`{}` cannot be compared with `==`", ty))
        .help(format!(
            "`.equals()` will not help either, because {reason} cannot be compared"
        ))
}

pub fn not_comparable_interface(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(&span, format!("`{}` cannot be compared with `==`", ty))
        .help(
            "Compare the concrete values. An interface value's comparability depends on its \
             runtime type, so `==` and `!=` are not allowed here",
        )
}

pub fn not_equatable(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .infer_code("not_equatable")
        .label(&span, "cannot be compared")
        .help(format!(
            "`{ty}` cannot be compared because {reason} cannot be compared"
        ))
}

pub fn not_comparable_value_use_equals(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .infer_code("type_mismatch")
        .label(&span, format!("`{ty}` cannot be compared with `==`"))
        .help(format!("Use `.equals()` to compare `{ty}`"))
}

pub fn not_comparable_derive_equality(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .infer_code("type_mismatch")
        .label(&span, format!("`{ty}` cannot be compared with `==`"))
        .help(format!(
            "Mark `{ty}` with `#[equality]` to compare it with `.equals()`"
        ))
}

pub fn division_by_zero(span: Span, ieee: bool) -> LisetteDiagnostic {
    let help = if ieee {
        "This operation evaluates to `+Inf`, `-Inf`, or `NaN` at runtime, which is almost never intended"
    } else {
        "This operation will panic at runtime"
    };
    LisetteDiagnostic::error("Division by zero")
        .infer_code("division_by_zero")
        .label(&span, "cannot divide by zero")
        .help(help)
}

fn operator_verb(operator: &BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Addition => "add",
        BinaryOperator::Subtraction => "subtract",
        BinaryOperator::Multiplication => "multiply",
        BinaryOperator::Division => "divide",
        BinaryOperator::Remainder => "get remainder of",
        BinaryOperator::BitwiseAnd
        | BinaryOperator::BitwiseOr
        | BinaryOperator::BitwiseXor
        | BinaryOperator::BitwiseAndNot => "apply bitwise operator to",
        BinaryOperator::ShiftLeft | BinaryOperator::ShiftRight => "shift",
        BinaryOperator::Equal
        | BinaryOperator::NotEqual
        | BinaryOperator::LessThan
        | BinaryOperator::LessThanOrEqual
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterThanOrEqual => "compare",
        BinaryOperator::And | BinaryOperator::Or => "apply logical operator to",
        BinaryOperator::Pipeline => "pipe",
    }
}

fn operator_help(op: &BinaryOperator) -> &'static str {
    match op {
        BinaryOperator::Addition
        | BinaryOperator::Equal
        | BinaryOperator::NotEqual
        | BinaryOperator::LessThan
        | BinaryOperator::LessThanOrEqual
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterThanOrEqual => "requires both operands to have the same type",
        BinaryOperator::Subtraction | BinaryOperator::Multiplication | BinaryOperator::Division => {
            "requires both operands to have the same numeric type"
        }
        BinaryOperator::Remainder
        | BinaryOperator::BitwiseAnd
        | BinaryOperator::BitwiseOr
        | BinaryOperator::BitwiseXor
        | BinaryOperator::BitwiseAndNot => "requires both operands to have the same integer type",
        BinaryOperator::ShiftLeft | BinaryOperator::ShiftRight => {
            "requires integer operands (the result type comes from the left operand)"
        }
        BinaryOperator::And | BinaryOperator::Or => "requires both operands to be bool",
        BinaryOperator::Pipeline => "is handled before binary inference",
    }
}

pub fn repeated_if_condition(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`if` condition repeated in `else if`")
        .infer_code("repeated_if_condition")
        .label(span, "same as prior condition")
        .help(
            "This branch is unreachable because its condition duplicates the preceding condition. Did you mean a different condition?",
        )
}

pub fn impossible_comparison(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Impossible comparison")
        .infer_code("impossible_comparison")
        .label(span, "always `false`")
        .help(
            "Check the bounds, or did you mean `||`? No value satisfies both sides, so this `&&` is always `false`.",
        )
}

pub fn always_true_disjunction(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Always-true comparison")
        .infer_code("always_true_disjunction")
        .label(span, "always `true`")
        .help(
            "Check the bounds, or did you mean `&&`? Every value satisfies at least one side, so this `||` is always `true`.",
        )
}

pub fn nan_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::error("Comparison with NaN")
        .infer_code("nan_comparison")
        .label(span, format!("always {result}"))
        .help(
            "Use `math.IsNaN(x)` to test for NaN. NaN is unequal to every value including itself.",
        )
}

pub fn min_max(span: &Span, constant: i128) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Clamp always returns a constant")
        .infer_code("min_max")
        .label(span, format!("always `{constant}`"))
        .help(format!(
            "This clamp always returns `{constant}` regardless of its variable operand. Did you swap `min` and `max`?"
        ))
}

pub fn cannot_negate_unsigned(target_ty: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot negate unsigned type")
        .infer_code("cannot_negate_unsigned")
        .label(&span, format!("cannot negate `{}`", target_ty))
        .help("Unsigned types cannot represent negative values")
}

pub fn unsupported_modulo(is_complex: bool, span: Span) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Invalid operation").infer_code("unsupported_modulo");
    if is_complex {
        diagnostic
            .label(&span, "`%` is not supported on complex types")
            .help("Use `%` only on integer types")
    } else {
        diagnostic
            .label(&span, "`%` is not supported on floating-point types")
            .help("Use `math.Mod(x, y)` for floating-point modulo")
    }
}
