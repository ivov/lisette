use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn array_type_arity(actual: usize, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Array` takes exactly two type arguments")
        .infer_code("array_type_arity")
        .label(
            &span,
            format!("expected `Array<T, N>`, found {actual} argument(s)"),
        )
        .help("Write `Array<ElementType, Length>`, e.g. `Array<int, 3>`")
}

pub fn array_size_not_literal(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array size must be an integer literal")
        .infer_code("array_size_not_literal")
        .label(&span, "expected an integer literal here")
        .help(
            "Array sizes are part of the type and must be constant, \
             e.g. `Array<int, 3>` or `Array<int, SIZE>`",
        )
}

pub fn array_size_unknown_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot find constant `{name}`"))
        .infer_code("array_size_unknown_constant")
        .label(&span, "not found in this scope")
        .help("An array size is an integer literal or the name of an integer constant")
}

pub fn array_size_not_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not a constant"))
        .infer_code("array_size_not_constant")
        .label(&span, "expected a constant here")
        .help("An array size is part of the type, so it cannot come from a runtime value")
}

pub fn array_size_local_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not a package-level constant"))
        .infer_code("array_size_local_constant")
        .label(&span, "declared inside a function")
        .help(format!(
            "Move `{name}` out of the function body to use it as an array size"
        ))
}

pub fn array_size_not_integer_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not an integer constant"))
        .infer_code("array_size_not_integer_constant")
        .label(&span, "expected an integer constant here")
        .help("An array size must be a whole number, e.g. `const SIZE = 3`")
}

pub fn array_size_computed_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not a literal constant"))
        .infer_code("array_size_computed_constant")
        .label(&span, "its initializer is computed, not a literal")
        .help(format!(
            "An array size reads the constant's literal value, so `{name}` must be \
             written as a single integer literal"
        ))
}

pub fn array_size_negative_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is negative"))
        .infer_code("array_size_negative_constant")
        .label(&span, "an array size cannot be negative")
        .help("Array sizes count elements, so they start at zero")
}

pub fn array_size_too_large(size: u64, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array size too large")
        .infer_code("array_size_too_large")
        .label(&span, "size exceeds the maximum")
        .help(format!(
            "An array size must fit in Go's `int` type, at most {}, but found {size}",
            i64::MAX
        ))
}

pub fn array_length_mismatch(expected: u64, actual: u64, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array length mismatch")
        .infer_code("array_length_mismatch")
        .label(
            &span,
            format!("expected an array of length {expected}, found length {actual}"),
        )
        .help("Fixed-size arrays of different lengths are distinct types")
}

pub fn array_literal_length_mismatch(
    expected: u64,
    actual: usize,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array literal has the wrong number of elements")
        .infer_code("array_literal_length_mismatch")
        .label(
            &span,
            format!("expected {expected} element(s), found {actual}"),
        )
        .help("An `Array<T, N>` literal must list exactly `N` elements")
}

pub fn spread_in_literal(span: Span, is_array: bool, spread: Option<&str>) -> LisetteDiagnostic {
    let (title, label, help) = if is_array {
        (
            "Spread in array literal",
            "array literals have no spread",
            match spread {
                Some(name) => format!(
                    "An array literal lists each element. Index the slice for each one, e.g. `{name}[0]`"
                ),
                None => {
                    "An array literal lists each element. Index the slice for each one".to_string()
                }
            },
        )
    } else {
        (
            "Spread in slice literal",
            "slice literals have no spread",
            match spread {
                Some(name) => format!(
                    "Join the elements with `append` and `...`, e.g. `[0].append({name}...)`"
                ),
                None => "Join the elements with `append` and `...`".to_string(),
            },
        )
    };
    LisetteDiagnostic::error(title)
        .infer_code("spread_in_literal")
        .label(&span, label)
        .help(help)
}

pub fn array_new_cannot_infer_size(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer the array element type and length")
        .infer_code("array_new_cannot_infer_size")
        .label(&span, "`Array.new` needs an element type and a length here")
        .help("Write the type arguments, e.g. `Array.new<int, 3>()`, or annotate the binding")
}

pub fn array_from_cannot_infer_size(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer the array element type and length")
        .infer_code("array_from_cannot_infer_size")
        .label(
            &span,
            "`Array.from` needs an element type and a length here",
        )
        .help(
            "Write the type arguments, e.g. `Array.from<int, 3>(xs)`, or annotate the binding \
             as `Option<Array<int, 3>>`",
        )
}

pub fn negative_size_literal(what: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Negative {what}"))
        .infer_code("negative_size_literal")
        .label(&span, format!("a {what} cannot be negative"))
        .help("This would always fail at runtime, so it is rejected here")
}
