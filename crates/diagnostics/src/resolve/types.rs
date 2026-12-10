use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::SELF_TYPE_NAME;

pub fn self_type_not_supported(span: Span) -> LisetteDiagnostic {
    let name_span = Span::new(span.file_id, span.byte_offset, SELF_TYPE_NAME.len() as u32);
    LisetteDiagnostic::error("Use of `Self` type")
        .resolve_code("self_type_not_supported")
        .label(&name_span, "disallowed")
        .help(
            "Use a type parameter, e.g. \
             `interface Ranked<T> { fn compare(other: T) -> int }`. \
             `Self` is only allowed inside an `impl` block",
        )
}

pub fn self_value_not_supported(span: Span) -> LisetteDiagnostic {
    let name_span = Span::new(span.file_id, span.byte_offset, SELF_TYPE_NAME.len() as u32);
    LisetteDiagnostic::error("Use of `Self` type")
        .resolve_code("self_type_not_supported")
        .label(&name_span, "disallowed")
        .help("`Self` is available only inside an `impl` method. Use the type name here")
}

pub fn self_type_with_arguments(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type arguments on `Self`")
        .resolve_code("self_type_with_arguments")
        .label(&span, "invalid")
        .help(format!("Use bare `Self`, which already means `{target}`"))
}

pub fn self_type_as_impl_target(span: Span) -> LisetteDiagnostic {
    let name_span = Span::new(span.file_id, span.byte_offset, SELF_TYPE_NAME.len() as u32);
    LisetteDiagnostic::error("Use of `Self` type")
        .resolve_code("self_type_as_impl_target")
        .label(&name_span, "disallowed")
        .help("Rename this type. `Self` is reserved for the type of an `impl` block.")
}

pub fn self_type_is_reserved(kind: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved type name")
        .resolve_code("self_type_is_reserved")
        .label(&span, "reserved")
        .help(format!(
            "Rename this {kind}. `Self` is reserved for the type of an `impl` block"
        ))
}

pub fn self_name_is_reserved(kind: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved name")
        .resolve_code("self_name_is_reserved")
        .label(&span, "reserved")
        .help(format!(
            "Rename this {kind}. `Self` is reserved for the type of an `impl` block"
        ))
}

pub fn self_in_interface_method(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Receiver on interface method")
        .resolve_code("self_in_interface_method")
        .label(&span, "not allowed here")
        .help("Remove `self` from the signature. Interface methods declare no receiver")
}

pub fn type_not_found(
    type_name: &str,
    annotation_span: Span,
    prefix_is_package: bool,
) -> LisetteDiagnostic {
    let simple_name = type_name.rsplit('.').next().unwrap_or(type_name);
    let qualifier_offset = (type_name.len() - simple_name.len()) as u32;
    let name_span = Span::new(
        annotation_span.file_id,
        annotation_span.byte_offset + qualifier_offset,
        simple_name.len() as u32,
    );

    if simple_name == "TestContext" {
        return LisetteDiagnostic::error("Type not found")
            .resolve_code("type_not_found")
            .label(&name_span, "only available in test files")
            .help(
                "`TestContext` is given to `#[test]` functions in `.test.lis` files and is not available in production code",
            );
    }

    let looks_like_type_param = simple_name.len() == 1
        && simple_name.chars().next().is_some_and(|c| c.is_uppercase())
        || ["Key", "Value", "Item", "Error", "Elem", "In", "Out"].contains(&simple_name);

    if looks_like_type_param {
        return LisetteDiagnostic::error("Undeclared type parameter")
            .resolve_code("type_not_found")
            .label(&name_span, "looks like a type parameter")
            .help(format!(
                "Declare the type parameter, e.g. `impl<{t}>` or `fn foo<{t}>`",
                t = simple_name
            ));
    }

    let diagnostic = LisetteDiagnostic::error("Type not found").resolve_code("type_not_found");

    if let Some((prefix, _)) = type_name.split_once('.') {
        if prefix_is_package {
            return diagnostic
                .label(
                    &name_span,
                    format!("`{simple_name}` not found in package `{prefix}`"),
                )
                .help("Ensure the type is exported and spelled correctly");
        }
        let prefix_span = Span::new(
            annotation_span.file_id,
            annotation_span.byte_offset,
            prefix.len() as u32,
        );
        return diagnostic
            .label(&prefix_span, "not declared or imported")
            .help(format!("Import the `{prefix}` package"));
    }

    let diagnostic = diagnostic.label(&name_span, "not declared or imported");
    match foreign_type_alias(simple_name) {
        Some(suggestion) => diagnostic.help(format!("Did you mean `{}`?", suggestion)),
        None => diagnostic.help(format!(
            "Define `{simple_name}`, or qualify it with the package that declares it"
        )),
    }
}

fn foreign_type_alias(name: &str) -> Option<&'static str> {
    Some(match name {
        "float" | "double" | "f64" => "float64",
        "f32" => "float32",
        "i8" => "int8",
        "i16" => "int16",
        "i32" => "int32",
        "i64" => "int64",
        "u8" => "uint8",
        "u16" => "uint16",
        "u32" => "uint32",
        "u64" => "uint64",
        "usize" | "isize" => "int",
        "str" | "String" => "string",
        "Vec" => "Slice",
        "HashMap" => "Map",
        _ => return None,
    })
}

pub fn value_in_type_position(
    name: &str,
    kind: &str,
    annotation_span: Span,
    help: Option<String>,
) -> LisetteDiagnostic {
    let name_span = Span::new(
        annotation_span.file_id,
        annotation_span.byte_offset,
        name.len() as u32,
    );

    let mut diag = LisetteDiagnostic::error("Value in type position")
        .resolve_code("value_in_type_position")
        .label(&name_span, format!("expected type, found {}", kind));

    if let Some(help) = help {
        diag = diag.help(help);
    }

    diag
}

pub fn undeclared_impl_type_param(
    type_name: &str,
    annotation_span: Span,
    receiver_name: &str,
) -> LisetteDiagnostic {
    let name_span = Span::new(
        annotation_span.file_id,
        annotation_span.byte_offset,
        type_name.len() as u32,
    );

    LisetteDiagnostic::error("Undeclared type parameter")
        .resolve_code("type_not_found")
        .label(&name_span, "not declared by this `impl`")
        .help(format!(
            "Declare the type parameter: `impl<{t}> {r}<{t}>`",
            t = type_name,
            r = receiver_name
        ))
}

pub fn circular_type_alias(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Circular type alias")
        .resolve_code("circular_type_alias")
        .label(&span, format!("`{}` references itself", type_name))
        .help("Type aliases cannot be recursive")
}
