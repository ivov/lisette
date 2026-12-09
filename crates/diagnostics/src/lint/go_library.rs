use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;
use syntax::package_id::strip_go_prefix;

pub fn unit_go_callback_result(span: &Span, result: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unit returned to a Go callback")
        .lint(Lint::unit_go_callback_result)
        .label(span, format!("returns `()` where Go expects `{result}`"))
        .help(
            "Go gets the unit value `struct{}{}` from this callback, not `nil`. For no command or no value, write `None` in place of the callback where the slot takes an `Option`.",
        )
}

pub fn duplicate_arguments(span: &Span, package: &str, function: &str) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    LisetteDiagnostic::warn("Duplicate arguments")
        .lint(Lint::duplicate_arguments)
        .label(span, "identical arguments")
        .help(format!(
            "Passing the same value twice to `{display_package}.{function}` makes this call a no-op. Did you mean to pass different values?"
        ))
}

pub fn manual_rotate(span: &Span, width: u64) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `bits.RotateLeft`")
        .lint(Lint::manual_rotate)
        .label(span, "can use `bits.RotateLeft`")
        .help(format!(
            "Use `bits.RotateLeft{width}` after `import \"go:math/bits\"`"
        ))
}

pub fn manual_time_since(span: &Span, namespace: &str, arg: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `time.Since`")
        .lint(Lint::manual_time_since)
        .label(span, "can use `time.Since`")
        .help(format!(
            "`{namespace}.Since({arg})` is shorthand for `{namespace}.Now().Sub({arg})`"
        ))
}

pub fn manual_time_until(span: &Span, namespace: &str, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `time.Until`")
        .lint(Lint::manual_time_until)
        .label(span, "can use `time.Until`")
        .help(format!(
            "`{namespace}.Until({receiver})` is shorthand for `{receiver}.Sub({namespace}.Now())`"
        ))
}

pub fn lost_query_mutation(span: &Span, method: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Lost query mutation")
        .lint(Lint::lost_query_mutation)
        .label(span, "mutates a discarded copy")
        .help(format!(
            "Bind the result of `URL.Query`, mutate it, then assign `values.Encode()` to `RawQuery`. `URL.Query` returns a fresh copy, so this `{method}` has no effect"
        ))
}

pub fn out_of_domain_value(
    span: &Span,
    type_display: &str,
    valid_display: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Out-of-domain value")
        .lint(Lint::out_of_domain_value)
        .label(span, "out of domain")
        .help(format!(
            "`{type_display}` has a closed domain (`{valid_display}`) that excludes this value"
        ))
}

pub fn infallible_assertion(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Infallible assertion")
        .lint(Lint::infallible_assertion)
        .label(span, "never fails")
        .help("Write a useful assertion. This assertion cannot catch a regression")
}
