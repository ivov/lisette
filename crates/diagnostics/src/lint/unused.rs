use crate::{Lint, LisetteDiagnostic};
use syntax::ast::{DeadCodeCause, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnusedExpressionKind {
    Literal,
    Result,
    Option,
    Partial,
    Value,
    SliceGrow,
    SliceReserve,
    Lambda,
    ParameterlessLambda,
}

impl UnusedExpressionKind {
    pub fn lint(&self) -> Lint {
        match self {
            Self::Literal => Lint::unused_literal,
            Self::Result => Lint::unused_result,
            Self::Option => Lint::unused_option,
            Self::Partial => Lint::unused_partial,
            Self::Value
            | Self::SliceGrow
            | Self::SliceReserve
            | Self::Lambda
            | Self::ParameterlessLambda => Lint::unused_value,
        }
    }
}

pub fn unused_variable(span: &Span, name: &str, is_struct_field: bool) -> LisetteDiagnostic {
    let help = if is_struct_field {
        format!(
            "Use this variable or prefix it with an underscore: `{}: _{}`.",
            name, name
        )
    } else {
        format!(
            "Use this variable or prefix it with an underscore: `_{}`.",
            name
        )
    };
    LisetteDiagnostic::warn("Unused variable")
        .lint(Lint::unused_variable)
        .label(span, "never used")
        .help(help)
}

pub fn unused_param(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused parameter")
        .lint(Lint::unused_param)
        .label(span, "never used")
        .help(format!(
            "Use this parameter or prefix it with an underscore: `_{}`.",
            name
        ))
}

pub fn unnecessary_mut(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused `mut`")
        .lint(Lint::unnecessary_mut)
        .label(span, "declared as mutable")
        .help("Remove `mut` from the declaration if you do not need to mutate the variable")
}

pub fn assigned_but_never_read(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Variable assigned but never read")
        .lint(Lint::assigned_but_never_read)
        .label(span, format!("`{}` is assigned but never read", name))
        .help("Read the variable after assigning it, or explicitly discard it with `let _ = ...`")
}

pub fn shadowed_capture(
    span: &Span,
    outer_span: &Span,
    name: &str,
    is_parameter: bool,
    is_struct_field: bool,
) -> LisetteDiagnostic {
    let rename = if is_struct_field {
        format!("Rename this binding to `{}: <new name>`", name)
    } else if is_parameter {
        "Rename this parameter".to_string()
    } else {
        "Rename this binding".to_string()
    };
    LisetteDiagnostic::warn("Shadowed capture")
        .lint(Lint::shadowed_capture)
        .primary_label(span, "shadows a binding this lambda could capture")
        .label(outer_span, "outer binding declared here")
        .help(format!(
            "{} so the outer `{}` stays readable inside the lambda",
            rename, name
        ))
}

pub fn dead_code(span: &Span, cause: DeadCodeCause) -> LisetteDiagnostic {
    let (code, msg) = match cause {
        DeadCodeCause::Return => (
            Lint::dead_code_after_return,
            "Unreachable code after return",
        ),
        DeadCodeCause::Break => (Lint::dead_code_after_break, "Unreachable code after break"),
        DeadCodeCause::Continue => (
            Lint::dead_code_after_continue,
            "Unreachable code after continue",
        ),
        DeadCodeCause::DivergingIf => (
            Lint::dead_code_after_diverging_if,
            "Unreachable code after diverging if/else",
        ),
        DeadCodeCause::DivergingMatch => (
            Lint::dead_code_after_diverging_match,
            "Unreachable code after diverging match",
        ),
        DeadCodeCause::InfiniteLoop => (
            Lint::dead_code_after_infinite_loop,
            "Unreachable code after infinite loop",
        ),
        DeadCodeCause::DivergingCall => (
            Lint::dead_code_after_diverging_call,
            "Unreachable code after diverging function call",
        ),
    };
    LisetteDiagnostic::warn(msg)
        .lint(code)
        .label(span, "unreachable from this point onward")
        .help("Remove this line and all code after it")
}

pub fn unused_expression(span: &Span, kind: UnusedExpressionKind) -> LisetteDiagnostic {
    let (code, msg, label, help) = match kind {
        UnusedExpressionKind::Literal => (
            Lint::unused_literal,
            "Unused literal",
            "this literal has no effect",
            "Remove this literal",
        ),
        UnusedExpressionKind::Result => (
            Lint::unused_result,
            "`Result` is silently discarded",
            "failure will go unnoticed",
            "Handle this `Result` with `?` or `match`, or explicitly discard it with `let _ = ...`",
        ),
        UnusedExpressionKind::Option => (
            Lint::unused_option,
            "`Option` is silently discarded",
            "absence will go unnoticed",
            "Handle this `Option` with `?` or `match`, or explicitly discard it with `let _ = ...`",
        ),
        UnusedExpressionKind::Partial => (
            Lint::unused_partial,
            "`Partial` is silently discarded",
            "partial result will go unnoticed",
            "Handle this `Partial` with `match`, or explicitly discard it with `let _ = ...`",
        ),
        UnusedExpressionKind::Value => (
            Lint::unused_value,
            "Unused expression value",
            "this value is discarded",
            "Use the value, or ignore with `let _ = ...`",
        ),
        UnusedExpressionKind::SliceGrow => (
            Lint::unused_value,
            "Unused `append()` output",
            "output is discarded",
            "Assign the output back to grow the slice `let s = s.append(...)` or discard the output with `let _ = s.append(...)`. `append()` outputs a new slice, leaving the original slice intact",
        ),
        UnusedExpressionKind::SliceReserve => (
            Lint::unused_value,
            "Unused `reserve()` output",
            "output is discarded",
            "Assign the output back `let s = s.reserve(...)` or discard the output with `let _ = s.reserve(...)`. `reserve()` outputs a new slice, leaving the original slice intact",
        ),
        UnusedExpressionKind::Lambda => (
            Lint::unused_value,
            "Unused lambda",
            "this lambda is discarded",
            "Call this lambda or store it",
        ),
        UnusedExpressionKind::ParameterlessLambda => (
            Lint::unused_value,
            "Unused lambda",
            "this lambda is discarded",
            "Call this lambda or store it. To continue an expression on the next line, put `||` at the end of the previous line",
        ),
    };
    LisetteDiagnostic::warn(msg)
        .lint(code)
        .label(span, label)
        .help(help)
}

pub fn unused_type_param(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused type parameter")
        .lint(Lint::unused_type_param)
        .label(span, "never used")
        .help("Remove the unused type parameter or use it in the signature")
}

pub fn type_param_only_in_bound(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Type parameter only used in bound")
        .lint(Lint::type_param_only_in_bound)
        .label(
            span,
            format!("`{}` is only used inside another parameter's bound", name),
        )
        .help("Remove it, or use it in a parameter type, return type, or bound left-hand side")
}

pub fn discarded_unit_binding(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Discard binds an expression with no value")
        .lint(Lint::discarded_unit_binding)
        .label(span, "this expression produces no value to discard")
        .help(
            "Remove `let _ = ` and keep the expression as a statement. A `let _ = ` discard is only meaningful when the expression produces a value.",
        )
}

pub fn unused_struct_field(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused field")
        .lint(Lint::unused_struct_field)
        .label(span, "never read")
        .help("Use or remove this field")
}

pub fn unused_enum_variant(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused variant")
        .lint(Lint::unused_enum_variant)
        .label(span, "never constructed or matched")
        .help("Use or remove this enum variant")
}

pub fn unused_import(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused import")
        .lint(Lint::unused_import)
        .label(span, "never used")
        .help("Use or remove this import")
}

pub fn redundant_import_alias(span: &Span, path: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant import alias")
        .lint(Lint::redundant_import_alias)
        .label(span, "alias matches package name exactly")
        .help(format!("Remove the alias: `import \"{path}\"`"))
}

pub fn unused_type(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused type")
        .lint(Lint::unused_type)
        .label(span, "never used")
        .help("Use or remove this type")
}

pub fn unused_function(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused function")
        .lint(Lint::unused_function)
        .label(span, "never called")
        .help("Call or remove this function")
}

pub fn unused_constant(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused constant")
        .lint(Lint::unused_constant)
        .label(span, "never used")
        .help("Use or remove this constant")
}
