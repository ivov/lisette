use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn uninterpolated_fstring(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Uninterpolated f-string")
        .lint(Lint::uninterpolated_fstring)
        .label(span, "zero interpolations")
        .help("Remove the `f` prefix. A string without interpolations does not need to be a format string")
}

pub fn unprefixed_fstring(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unprefixed f-string")
        .lint(Lint::unprefixed_fstring)
        .label(span, format!("`{name}` will not be interpolated"))
        .help(format!(
            "Add the `f` prefix to interpolate `{name}`. Without it the braces stay literal text"
        ))
}

pub fn nested_fstring(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Nested f-string")
        .lint(Lint::nested_fstring)
        .label(span, "already inside an f-string")
        .help("Move the inner f-string's text and interpolations into the surrounding f-string")
}

pub fn redundant_fstring_conversion(span: &Span, method: &str, value: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Redundant `{method}`"))
        .lint(Lint::redundant_fstring_conversion)
        .label(span, "converts to a string")
        .help(format!(
            "Interpolate `{value}` directly. The f-string already formats it as a string"
        ))
}

pub fn unnecessary_raw_string(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary raw string")
        .lint(Lint::unnecessary_raw_string)
        .label(span, "no backslashes")
        .help("Remove the `r` prefix. A string without backslashes does not need to be raw")
}

pub fn invisible_in_string(
    span: &Span,
    codepoint: u32,
    name: &str,
    is_bidi: bool,
) -> LisetteDiagnostic {
    let (title, code, help) = if is_bidi {
        (
            "Bidirectional character in string",
            Lint::bidi_in_string,
            "Remove the character, or if it is intentional, write it as a `\\u` escape so it is visible in source. Bidirectional control characters can reorder surrounding text and enable source-spoofing attacks.",
        )
    } else {
        (
            "Invisible character in string",
            Lint::invisible_in_string,
            "Remove the character, or replace it with the visible character you meant. Invisible characters in strings can hide bugs and silently shift meaning.",
        )
    };
    LisetteDiagnostic::warn(title)
        .lint(code)
        .label(span, format!("contains U+{codepoint:04X} ({name})"))
        .help(help)
}

pub fn expression_only_fstring(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Expression-only f-string")
        .lint(Lint::expression_only_fstring)
        .label(span, "the entire f-string is an expression")
        .help("Use the expression directly. Wrapping it in an f-string adds no value")
}

pub fn redundant_pipeline_placeholder(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `_` in pipeline")
        .lint(Lint::redundant_pipeline_placeholder)
        .label(span, "already the first argument")
        .help("Remove the `_`. `|>` passes the value as the first argument when a step has no `_`")
}

pub fn trim_charset_misuse(span: &Span, function: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn(format!("Misuse of `{function}`"))
        .lint(Lint::trim_charset_misuse)
        .label(span, "treated as charset")
        .help(format!(
            "`strings.{function}` removes a set of characters, not a substring. Did you mean `strings.TrimPrefix` or `strings.TrimSuffix`?"
        ))
}

pub fn manual_equal_fold(
    span: &Span,
    negated: bool,
    namespace: &str,
    left_arg: &str,
    right_arg: &str,
) -> LisetteDiagnostic {
    let prefix = if negated { "!" } else { "" };
    LisetteDiagnostic::info("Inefficient string comparison")
        .lint(Lint::manual_equal_fold)
        .label(span, "can use `strings.EqualFold`")
        .help(format!(
            "Use `{prefix}{namespace}.EqualFold({left_arg}, {right_arg})` to compare case-insensitively in one call"
        ))
}

pub fn manual_bytes_equal(
    span: &Span,
    negated: bool,
    namespace: &str,
    left_arg: &str,
    right_arg: &str,
) -> LisetteDiagnostic {
    let prefix = if negated { "!" } else { "" };
    LisetteDiagnostic::info("Manual `bytes.Equal`")
        .lint(Lint::manual_bytes_equal)
        .label(span, "can use `bytes.Equal`")
        .help(format!(
            "Use `{prefix}{namespace}.Equal({left_arg}, {right_arg})` to compare byte slices directly"
        ))
}

pub fn redundant_sprintf(span: &Span, namespace: &str, value: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `Sprintf`")
        .lint(Lint::redundant_sprintf)
        .label(span, "returns its argument unchanged")
        .help(format!(
            "Use `{value}` directly. `{namespace}.Sprintf(\"%s\", {value})` formats a string as itself"
        ))
}

pub fn manual_replace_all(
    span: &Span,
    namespace: &str,
    s: &str,
    old: &str,
    new: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `strings.ReplaceAll`")
        .lint(Lint::manual_replace_all)
        .label(span, "can use `strings.ReplaceAll`")
        .help(format!(
            "Use `{namespace}.ReplaceAll({s}, {old}, {new})`. `{namespace}.Replace({s}, {old}, {new}, -1)` replaces every occurrence"
        ))
}

pub fn redundant_trim_guard(
    span: &Span,
    namespace: &str,
    prefix: bool,
    replacement: &str,
) -> LisetteDiagnostic {
    let (guard, trim, affix) = if prefix {
        ("HasPrefix", "TrimPrefix", "prefix")
    } else {
        ("HasSuffix", "TrimSuffix", "suffix")
    };
    LisetteDiagnostic::info(format!("Redundant `{namespace}.{guard}` guard"))
        .lint(Lint::redundant_trim_guard)
        .label(span, "can be simpler")
        .help(format!(
            "Replace the `if` with `{replacement}`. `{namespace}.{trim}` already returns the string unchanged when the {affix} is absent"
        ))
}

pub fn replace_count_zero(
    span: &Span,
    namespace: &str,
    s: &str,
    old: &str,
    new: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Zero replacement count")
        .lint(Lint::replace_count_zero)
        .label(span, "replaces nothing")
        .help(format!(
            "Use `{namespace}.ReplaceAll({s}, {old}, {new})` to replace every occurrence, or a positive count to replace that many. `{namespace}.Replace` with a count of `0` replaces nothing and returns `{s}` unchanged"
        ))
}

pub fn unnecessary_splitn(
    span: &Span,
    member: &str,
    original: &str,
    replacement: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `{member}`"))
        .lint(Lint::unnecessary_splitn)
        .label(span, "splits with no limit")
        .help(format!(
            "Use `{replacement}`. `{original}` splits with no limit"
        ))
}
