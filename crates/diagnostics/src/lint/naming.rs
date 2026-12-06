use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

pub fn miscased_pascal(span: &Span, code: Lint, suggested_name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Miscased name")
        .lint(code)
        .label(span, "expected PascalCase")
        .help(format!("Rename to `{}`", suggested_name))
}

pub fn miscased_snake(span: &Span, code: Lint, suggested_name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Miscased name")
        .lint(code)
        .label(span, "expected snake_case")
        .help(format!("Rename to `{}`", suggested_name))
}

pub fn enum_variant_names(
    span: &Span,
    enum_name: &str,
    is_prefix: bool,
    example_old: &str,
    example_new: &str,
) -> LisetteDiagnostic {
    let affix = if is_prefix { "prefix" } else { "suffix" };
    LisetteDiagnostic::info("Variant names repeat the enum name")
        .lint(Lint::enum_variant_names)
        .label(span, "each variant repeats this name")
        .help(format!(
            "Drop the `{enum_name}` {affix} from each variant (`{example_old}` to `{example_new}`). A variant is already written as `{enum_name}.{example_new}`, so the {affix} repeats the enum name."
        ))
}

pub fn self_named_constructors(
    span: &Span,
    type_name: &str,
    method_name: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Constructor named after its type")
        .lint(Lint::self_named_constructors)
        .label(span, "repeats the type name")
        .help(format!(
            "Rename it to `new`, the conventional constructor name. Calling this as `{type_name}.{method_name}()` repeats the type name."
        ))
}
