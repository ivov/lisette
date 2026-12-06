use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::Type;

pub fn incompatible_named_types(underlying_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("incompatible_named_types")
        .label(&span, "cannot compute")
        .help(format!(
            "Convert one to the other's type, or convert both to `{}`",
            underlying_ty
        ))
}

pub fn named_primitive_needs_conversion(
    primitive_ty: &Type,
    named_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .label(
            &span,
            format!("cannot compute `{}` with `{}`", primitive_ty, named_ty),
        )
        .help(format!("Convert with `as`, e.g. `value as {}`", named_ty))
}

pub fn convert_nan_to_int(span: &Span, target: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conversion of `NaN` to integer")
        .infer_code("convert_nan_to_int")
        .label(span, format!("`NaN` has no `{target}` value"))
        .help(
            "Guard with `math.IsNaN(...)` before converting, or keep the value as a float. In Go, converting `NaN` to an integer produces an arbitrary, implementation-specific value rather than a meaningful one.",
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidConversionKind {
    Complex,
    ByteToString,
    Other,
}

pub fn invalid_conversion(
    source_ty: &Type,
    target_ty: &Type,
    kind: InvalidConversionKind,
    span: Span,
) -> LisetteDiagnostic {
    let same_constructor_with_unresolved = source_ty
        .get_qualified_id()
        .zip(target_ty.get_qualified_id())
        .is_some_and(|(s, t)| s == t)
        && source_ty.has_unbound_variables();

    let help = if same_constructor_with_unresolved {
        format!(
            "Use a type annotation instead: `let x: {} = ...`",
            target_ty,
        )
    } else if source_ty.is_string() {
        "Use `strconv.Atoi()` to parse. Strings cannot be converted to numbers and require explicit parsing.".into()
    } else if kind == InvalidConversionKind::Complex {
        "Use `real(c)` or `imaginary(c)` to extract components. A complex number converts only to another complex type.".into()
    } else if kind == InvalidConversionKind::ByteToString {
        "Use `[b] as string` to preserve the byte (may be invalid UTF-8), or convert through a rune to encode as a codepoint: `let r = b as rune; r as string`. A byte has two readings as a string".into()
    } else {
        "Conversions are supported between types with the same underlying type, between numeric types, between string and byte/rune slices, from rune to string, from a slice to an array, and from concrete types to interfaces.".into()
    };

    LisetteDiagnostic::error("Invalid conversion")
        .infer_code("invalid_conversion")
        .label(
            &span,
            format!("cannot convert `{}` to `{}`", source_ty, target_ty),
        )
        .help(help)
}

pub fn chained_conversion(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid conversion")
        .infer_code("chained_conversion")
        .label(&span, "chained conversion not allowed")
        .help("Use an intermediate variable if you need to convert through multiple types")
}

pub fn redundant_conversion(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant conversion")
        .infer_code("redundant_conversion")
        .label(
            &span,
            format!("converting `{}` to itself has no effect", ty),
        )
        .help("Remove the unnecessary conversion")
}

pub fn redundant_assert_type(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant type assertion")
        .infer_code("redundant_assert_type")
        .label(&span, format!("already of type `{}`", ty))
        .help(format!(
            "`assert_type` narrows an `Unknown` value, but this value is already `{}`, so the assertion always succeeds",
            ty
        ))
}

pub fn float_literal_int_conversion(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot convert float literal to integer directly")
        .infer_code("float_literal_int_conversion")
        .label(&span, "unsupported conversion")
        .help("Bind to a variable first: `let f = 1.0; f as int`")
}

pub fn fractional_float_constant_int_conversion(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot convert a float constant with a fraction to an integer")
        .infer_code("fractional_float_constant_int_conversion")
        .label(
            &span,
            "Go rejects a constant conversion that loses the fraction",
        )
        .help("Bind to a variable first: `let f = F; f as int`")
}

pub fn assert_type_without_values(target: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type assertion never matches")
        .infer_code("assert_type_without_values")
        .label(&span, "always gives `None`")
        .help(format!(
            "No value has the type `{target}`, so the assertion cannot match. Remove it"
        ))
}

pub fn go_type_argument_without_values(
    target: &Type,
    callee: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type with no values")
        .infer_code("go_type_argument_without_values")
        .label(&span, format!("`{target}` has no values"))
        .help(format!(
            "{callee} can make a zero value of `{target}`, but no value of `{target}` exists. \
             Call it with a type that has values"
        ))
}

pub fn no_go_conversion(expected: &str, found: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("type_mismatch")
        .expected_found_label(&span, expected, found)
        .help("Go cannot convert the value to the expected type here. Change the value or the expected type so that both are the same type")
}
