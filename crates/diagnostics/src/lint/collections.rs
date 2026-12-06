use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn append_to_zero_filled(
    make_span: &Span,
    append_span: &Span,
    length: Option<u64>,
    element: &str,
) -> LisetteDiagnostic {
    let append_label = match length {
        Some(n) => format!("`append` adds element {} here", n + 1),
        None => "`append` adds elements after the zeros here".to_string(),
    };
    let help = match length {
        Some(n) => format!(
            "For an empty slice with room for {n}, use `Slice.new<{element}>().reserve({n})`"
        ),
        None => format!(
            "For an empty slice with reserved room, use `Slice.new<{element}>().reserve(n)`"
        ),
    };
    LisetteDiagnostic::warn("Appending to a zero-filled slice")
        .lint(Lint::append_to_zero_filled)
        .label(make_span, "already all zeros")
        .label(append_span, append_label)
        .help(help)
}

pub fn replaceable_with_autofill(span: &Span, kept: &str, struct_name: &str) -> LisetteDiagnostic {
    let example = if kept.is_empty() {
        format!("`{} {{ .. }}`", struct_name)
    } else {
        format!("`{} {{ {}, .. }}`", struct_name, kept)
    };
    LisetteDiagnostic::info("Replaceable with autofill spread")
        .lint(Lint::replaceable_with_autofill)
        .label(span, "has zero-valued fields")
        .help(format!(
            "Replace zero-valued fields with autofill spread: {}",
            example
        ))
}

pub fn redundant_field_names(span: &Span, written: &str, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant field name")
        .lint(Lint::redundant_field_names)
        .label(span, "can be simpler")
        .help(format!("Replace `{written}` with `{name}`"))
}

pub fn unnecessary_update(span: &Span, base: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary struct update")
        .lint(Lint::unnecessary_update)
        .label(span, "has no effect")
        .help(format!("Remove `..{base}`"))
}

pub fn manual_is_empty(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Length comparison can use `is_empty()`")
        .lint(Lint::manual_is_empty)
        .label(span, "can be simpler")
        .help(format!("Simplify to `{replacement}`"))
}

pub fn manual_find(span: &Span, receiver: &str, predicate: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Filtered slice thrown away")
        .lint(Lint::manual_find)
        .label(span, "can use `find`")
        .help(format!(
            "Use `{receiver}.find({predicate})` to return the first match directly. `filter(...).get(0)` builds the whole filtered slice"
        ))
}

pub fn manual_extend(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Element-by-element append")
        .lint(Lint::manual_extend)
        .label(span, "can be one append")
        .help(format!(
            "Spread the iterated slice to append all of it at once: `{replacement}`. This loop appends one element per iteration, growing the slice each time"
        ))
}

pub fn manual_contains(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `contains`")
        .lint(Lint::manual_contains)
        .label(span, "can be simpler")
        .help("Replace `.any(|x| x == value)` with `.contains(value)`")
}

pub fn unnecessary_first_then_check(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("First-element check can use `is_empty()`")
        .lint(Lint::unnecessary_first_then_check)
        .label(span, "can be simpler")
        .help(format!("Simplify to `{replacement}`"))
}

pub fn redundant_slice_bounds(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant slice bounds")
        .lint(Lint::redundant_slice_bounds)
        .label(span, "can be simpler")
        .help(format!("Simplify to `{replacement}`"))
}
