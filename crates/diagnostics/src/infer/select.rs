use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::Type;

pub fn select_some_as_not_supported(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot alias `Some(...)` in select")
        .infer_code("select_some_as_not_supported")
        .label(&span, "`as` cannot be placed around `Some(...)`")
        .help("Place `as` inside `Some(...)` to bind the received value: `Some(value as alias)`")
}

pub fn expected_channel_receive(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Expected channel receive")
        .infer_code("expected_channel_receive")
        .label(&span, format!("`{}` is not a channel receive", ty))
        .help("Use `ch.receive()` to receive from a channel in select")
}

pub fn empty_select(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty select")
        .infer_code("empty_select")
        .label(&span, "select has no arms")
        .help("Add at least one channel operation arm, e.g. `select { ch.receive() => v { ... } }`")
}

pub fn expected_channel_send(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Expected channel operation")
        .infer_code("expected_channel_send")
        .label(&span, "not a channel operation")
        .help("Use `ch.send(value)` or `ch.receive()` in select arms")
}

pub fn bare_identifier_in_select_receive(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select case")
        .infer_code("bare_identifier_in_select_receive")
        .label(&span, "expected destructuring")
        .help("`ch.receive()` returns an `Option`, so use `let Some(v) = ch.receive()` to bind the value")
}

pub fn none_pattern_in_select_receive(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select case")
        .infer_code("none_pattern_in_select_receive")
        .label(&span, "expected match")
        .help("To detect channel close, use `match ch.receive() { Some(v) => ..., None => ... }`")
}

pub fn select_match_missing_arms(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_missing_arms")
        .label(&span, "missing `Some` and `None` arms")
        .help("Add a `Some(v) => ...` arm to handle received values and a `None => ...` arm to handle channel close, or simplify to `let Some(v) = ch.receive() => ...`")
}

pub fn select_match_missing_some_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_missing_some_arm")
        .label(&span, "missing `Some` arm")
        .help("Add a `Some(v) => ...` arm to handle received values. `None` only handles channel close")
}

pub fn select_match_missing_none_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_missing_none_arm")
        .label(&span, "missing `None` arm")
        .help("Add a `None => ...` arm to handle channel close, or simplify to `let Some(v) = ch.receive() => ...`. Matching on `ch.receive()` requires handling channel close")
}

pub fn select_match_duplicate_some_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_duplicate_some_arm")
        .label(&span, "duplicate")
        .help("Remove the duplicate `Some` arm. If you need to, use a `match` inside the arm body")
}

pub fn select_match_duplicate_none_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_duplicate_none_arm")
        .label(&span, "duplicate")
        .help("Remove the duplicate `None` arm. If you need to, use a `match` inside the arm body")
}

pub fn select_match_guard_not_allowed(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_guard_not_allowed")
        .label(&span, "not supported")
        .help("Move the condition inside the arm body: `Some(v) => { if condition { ... } }`. Match arms inside `select` do not support guards")
}

pub fn select_match_invalid_pattern(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .infer_code("select_match_invalid_pattern")
        .label(&span, "unsupported pattern")
        .help("Select match arms support only `Some(...)` and `None` patterns")
}

pub fn select_receive_refutable_pattern(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern in select receive might not match")
        .infer_code("select_receive_refutable_pattern")
        .label(&span, "may not match all received values")
        .help(
            "Use a regular `match` inside the arm body to filter values. \
             Select receive requires a binding that always matches, e.g. `Some(v)` or `Some(_)`",
        )
}

pub fn multiple_select_receives(first_span: Span, second_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select")
        .infer_code("multiple_select_receives")
        .label(&first_span, "first receive arm")
        .label(&second_span, "second receive arm")
        .help("Use `match ch.receive() { Some(v) => ..., None => ... }` to handle closes explicitly. Multiple shorthand receive arms can lead to unexpected behavior when a channel closes")
}

pub fn duplicate_select_default(first_span: Span, second_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select")
        .infer_code("duplicate_select_default")
        .label(&first_span, "first default arm")
        .label(&second_span, "duplicate default arm")
        .help("Remove the duplicate. A select block can have at most one default arm (`_ => ...`).")
}

pub fn non_exhaustive_select_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Non-exhaustive select expression")
        .infer_code("non_exhaustive_select_expression")
        .label(&span, "may not produce a value")
        .help(
            "To wait for a value, use a `match` receive arm with a `None` case: `match ch.receive() { Some(v) => v, None => ... }`. A default arm `_ => ...` makes the `select` non-blocking",
        )
}

pub fn complex_select_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Complex expression in `select` arm")
        .infer_code("complex_select_expression")
        .label(&span, "expected simple expression")
        .help("Hoist to a `let` binding before the `select`")
}

pub fn empty_select_default(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty `select` default arm in a loop")
        .infer_code("empty_select_default")
        .label(span, "busy-spins")
        .help("Drop the `_ =>` arm to block, or do work in it.")
}
