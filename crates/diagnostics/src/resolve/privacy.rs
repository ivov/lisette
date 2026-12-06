use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn private_field_access(
    field_name: &str,
    struct_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private field")
        .resolve_code("private_field_access")
        .label(&span, format!("private to `{}`", owning_package))
        .help(format!(
            "Mark the field as `pub`. Field `{}` of struct `{}` is private",
            field_name, struct_name
        ))
}

pub fn private_method_access(
    method_name: &str,
    type_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private method")
        .resolve_code("private_method_access")
        .label(&span, format!("private to `{}`", owning_package))
        .help(format!(
            "Mark the method as `pub`. Method `{}` of type `{}` is private",
            method_name, type_name
        ))
}

pub fn private_field_spread(
    field_name: &str,
    struct_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private field")
        .resolve_code("private_field_spread")
        .label(
            &span,
            format!("`{}` is private to `{}`", field_name, owning_package),
        )
        .help(format!(
            "Mark the field as `pub`. `{}` cannot be spread because field `{}` is private",
            struct_name, field_name
        ))
}

pub fn private_field_autofill(
    field_name: &str,
    struct_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private field")
        .resolve_code("private_field_autofill")
        .label(
            &span,
            format!("`{}` is private to `{}`", field_name, owning_package),
        )
        .help(format!(
            "Provide an explicit value, or have `{}` expose `{}` as `pub` or offer a \
             constructor. `{}` of `{}` cannot be autofilled because `{}` is private to \
             package `{}`.",
            owning_package, field_name, field_name, struct_name, field_name, owning_package
        ))
}
