use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn colon_in_subscript(
    span: Span,
    receiver: &str,
    type_name: Option<&str>,
) -> LisetteDiagnostic {
    let (message, label, help) = match type_name {
        Some("string") => (
            "Invalid syntax for string slicing",
            "expected a method call",
            format!(
                "Use `{receiver}.substring(a..b)` for a string, or `{receiver}.bytes()[a..b]` for a range of bytes"
            ),
        ),
        _ => (
            "Invalid syntax for subslicing",
            "expected `..`",
            format!(
                "Use `{receiver}[a..b]` or `{receiver}[a..=b]` for an exclusive or inclusive slice, respectively"
            ),
        ),
    };
    LisetteDiagnostic::error(message)
        .parse_code("colon_in_subscript")
        .label(&span, label)
        .help(help)
}

pub fn propagate_in_pipeline(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `?` in pipeline")
        .parse_code("propagate_in_pipeline")
        .label(&span, "propagate operator used here")
        .help("Extract the `?` operation to a `let` binding: `let result = (... |> parse)?`")
}

pub fn invalid_pipeline_target(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid pipeline")
        .parse_code("invalid_pipeline_target")
        .label(&span, "expected function")
        .help("Pipeline only supports functions (not lambdas)")
}

pub fn repeated_pipeline_placeholder(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Repeated `_` in pipeline")
        .parse_code("repeated_pipeline_placeholder")
        .label(&span, "second `_`")
        .help(
            "To use the value more than once, bind it with `let`. A pipeline passes one value, so `_` can appear only once",
        )
}

pub fn misplaced_pipeline_placeholder(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Misplaced `_` in pipeline")
        .parse_code("misplaced_pipeline_placeholder")
        .label(&span, "not a direct argument")
        .help(
            "`_` marks where the piped value goes, so it must be a direct argument of the call after `|>`, e.g. `x |> f(a, _)`",
        )
}
