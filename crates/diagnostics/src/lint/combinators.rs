use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn unreachable_partial_err(span: &Span, callee: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unreachable `Partial.Err` pattern")
        .lint(Lint::unreachable_partial_err)
        .label(span, "never matches")
        .help(format!(
            "To handle any error, check `.err()`. Go's `{callee}` reports failure as `Partial.Both`"
        ))
}

pub fn manual_map(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual map")
        .lint(Lint::manual_map)
        .label(span, "can be simpler")
        .help("Replace this `match` with `.map(...)`")
}

pub fn manual_unwrap_or(span: &Span, lazy_default: bool) -> LisetteDiagnostic {
    let method = if lazy_default {
        "unwrap_or_else"
    } else {
        "unwrap_or"
    };
    LisetteDiagnostic::info("Manual `unwrap_or`")
        .lint(Lint::manual_unwrap_or)
        .label(span, "can be simpler")
        .help(format!("Replace this `match` with `.{method}(...)`"))
}

pub fn manual_map_or(span: &Span, lazy_default: bool) -> LisetteDiagnostic {
    let replacement = if lazy_default {
        ".map_or_else(...)"
    } else {
        ".map_or(...)"
    };
    LisetteDiagnostic::info("Manual `map_or`")
        .lint(Lint::manual_map_or)
        .label(span, "can be simpler")
        .help(format!("Replace this `match` with `{replacement}`"))
}

pub fn manual_filter(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `filter`")
        .lint(Lint::manual_filter)
        .label(span, "can be simpler")
        .help("Replace this `match` with `.filter(...)`")
}

pub fn manual_ok_or(span: &Span, lazy: bool) -> LisetteDiagnostic {
    let method = if lazy { "ok_or_else" } else { "ok_or" };
    LisetteDiagnostic::info("Manual `ok_or`")
        .lint(Lint::manual_ok_or)
        .label(span, "can be simpler")
        .help(format!("Replace this `match` with `.{method}(...)`"))
}

pub fn manual_ok_err(span: &Span, method: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Manual `{method}`"))
        .lint(Lint::manual_ok_err)
        .label(span, "can be simpler")
        .help(format!("Replace this `match` with `.{method}()`"))
}

pub fn map_unwrap_or(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `map_or`")
        .lint(Lint::map_unwrap_or)
        .label(span, "can be simpler")
        .help("Replace `.map(f).unwrap_or(d)` with `.map_or(d, f)`")
}

pub fn and_then_instead_of_map(span: &Span, wrapper: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `map`")
        .lint(Lint::and_then_instead_of_map)
        .label(span, "can be simpler")
        .help(format!(
            "Replace `.and_then(|x| {wrapper}(y))` with `.map(|x| y)`"
        ))
}

pub fn map_flatten(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `and_then`")
        .lint(Lint::map_flatten)
        .label(span, "can be simpler")
        .help("Replace `.map(f).flatten()` with `.and_then(f)`")
}

pub fn map_identity(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `map`")
        .lint(Lint::map_identity)
        .label(span, "does nothing")
        .help("Remove `.map(|x| x)`, which returns its input unchanged")
}

pub fn unnecessary_map_on_constructor(
    span: &Span,
    variant: &str,
    method: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `{method}`"))
        .lint(Lint::unnecessary_map_on_constructor)
        .label(span, "can be simpler")
        .help(format!(
            "Replace `{variant}(x).{method}(f)` with `{variant}(f(x))`"
        ))
}

pub fn map_or_none(span: &Span, replacement: &str) -> LisetteDiagnostic {
    let help = if replacement == "ok" {
        "Replace `.map_or(None, Some)` with `.ok()`".to_string()
    } else {
        format!("Replace `.map_or(None, f)` with `.{replacement}(f)`")
    };
    LisetteDiagnostic::info(format!("Manual `{replacement}`"))
        .lint(Lint::map_or_none)
        .label(span, "can be simpler")
        .help(help)
}

pub fn manual_option_zip(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `zip`")
        .lint(Lint::manual_option_zip)
        .label(span, "can be simpler")
        .help("Replace `a.and_then(|x| b.map(|y| (x, y)))` with `a.zip(b)`")
}

pub fn unnecessary_lazy_evaluations(span: &Span, lazy: &str, eager: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary lazy evaluation")
        .lint(Lint::unnecessary_lazy_evaluations)
        .label(span, "can be simpler")
        .help(format!(
            "Replace `.{lazy}(...)` with `.{eager}(...)` to pass the value directly"
        ))
}

pub fn or_fn_call(span: &Span, eager: &str, lazy: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary eager evaluation")
        .lint(Lint::or_fn_call)
        .label(span, "always evaluated")
        .help(format!(
            "Replace `.{eager}(...)` with `.{lazy}(...)` so the fallback runs only when needed"
        ))
}
