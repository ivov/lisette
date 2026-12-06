use crate::LisetteDiagnostic;
use crate::text::{closest_by_distance, english_list};
use syntax::ast::Span;
use syntax::types::Type;

pub fn name_not_found_suggestion(
    variable_name: &str,
    available_names: &[String],
) -> Option<String> {
    if matches!(variable_name, "nil" | "null" | "Nil" | "undefined" | "_")
        || go_builtin_hint(variable_name).is_some()
    {
        return None;
    }
    closest_by_distance(variable_name, available_names).map(|(name, _)| name.clone())
}

pub fn name_not_found(
    variable_name: &str,
    span: Span,
    suggestion: Option<&str>,
    expected_ty: Option<&Type>,
    qualified: Option<&str>,
    test_fn_name: Option<&str>,
) -> LisetteDiagnostic {
    if matches!(variable_name, "nil" | "null" | "Nil" | "undefined") {
        let help = nil_help_for(expected_ty);
        return LisetteDiagnostic::error(format!("`{}` is not supported", variable_name))
            .resolve_code("nil_not_supported")
            .label(&span, "does not exist")
            .help(help);
    }

    if variable_name == "_" {
        return LisetteDiagnostic::error("Cannot read `_`")
            .resolve_code("underscore_read")
            .label(&span, "`_` discards a value")
            .help("Bind the value to a name to use it. `_` binds nothing, so it cannot be read");
    }

    if let Some(hint) = go_builtin_hint(variable_name) {
        return LisetteDiagnostic::error("Name not found")
            .resolve_code("name_not_found")
            .label(&span, "not a Lisette builtin")
            .help(hint);
    }

    if let Some(qualified) = qualified {
        return LisetteDiagnostic::error("Name not found")
            .resolve_code("name_not_found")
            .label(&span, "not declared or imported")
            .help(format!("Did you mean `{qualified}`?"));
    }

    if suggestion.is_none()
        && let Some(function) = test_fn_name.filter(|_| variable_name == "t")
    {
        return LisetteDiagnostic::error("Undeclared test handle")
            .resolve_code("undeclared_test_handle")
            .label(&span, format!("`{function}` declares no `t` parameter"))
            .help(format!(
                "Declare a `t` parameter to receive the test handle: `fn {function}(t)`"
            ));
    }

    let mut diagnostic = LisetteDiagnostic::error("Name not found")
        .resolve_code("name_not_found")
        .label(&span, "not declared or imported");

    if let Some(suggestion) = suggestion {
        diagnostic = diagnostic.help(format!("Did you mean `{}`?", suggestion));
    } else {
        diagnostic = diagnostic.help(format!("Define or import `{}`", variable_name));
    }

    diagnostic
}

fn nil_help_for(expected_ty: Option<&Type>) -> String {
    match expected_ty {
        Some(ty) if ty.is_slice() => format!("For an empty `{}`, use `[]`.", ty),
        Some(ty) if ty.is_map() => format!("For an empty `{}`, use `Map.new()`.", ty),
        _ => {
            "Absence is encoded with `Option<T>` in Lisette. Use `None` to represent absent values."
                .to_string()
        }
    }
}

pub fn self_in_static_method(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `self`")
        .resolve_code("self_in_static_method")
        .label(&span, "`self` is not available here")
        .help("Add a `self` parameter to the method if you need an instance method")
}

pub fn not_found_in_package(name: &str, package: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Name not found")
        .resolve_code("not_found_in_package")
        .label(
            &span,
            format!("`{}` not found in package `{}`", name, package),
        )
        .help("Ensure the name is exported and spelled correctly")
}

pub fn unsupported_go_symbol(
    name: &str,
    package: &str,
    reason: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unsupported Go symbol")
        .resolve_code("unsupported_go_symbol")
        .label(&span, format!("Lisette cannot use `{}.{}`", package, name))
        .help(reason)
}

pub fn underscore_assignment(span: Span, is_discard: bool) -> LisetteDiagnostic {
    let help = if is_discard {
        "To discard a value, write `let _ =` instead of `_ =`"
    } else {
        "Bind the value to a name, then change that name"
    };
    LisetteDiagnostic::error("Cannot assign to `_`")
        .resolve_code("underscore_assignment")
        .label(&span, "`_` binds nothing")
        .help(help)
}

fn unknown_variant_help(
    enum_name: &str,
    variant_name: &str,
    variants: &[String],
    bare_allowed: bool,
) -> String {
    let spell = |variant: &str| {
        if bare_allowed {
            format!("`{variant}`")
        } else {
            format!("`{enum_name}.{variant}`")
        }
    };
    match closest_by_distance(variant_name, variants) {
        Some((closest, _)) => format!("Did you mean {}?", spell(closest)),
        None => {
            let quoted: Vec<String> = variants.iter().map(|variant| spell(variant)).collect();
            format!(
                "Available variants for `{enum_name}` are {}",
                english_list(&quoted)
            )
        }
    }
}

pub fn enum_variant_constructor_not_found(
    span: Span,
    enum_info: Option<(&str, &[String])>,
    value_ty: &Type,
    written_path: &str,
    bare_allowed: bool,
) -> LisetteDiagnostic {
    let variant_name = written_path.rsplit('.').next().unwrap_or(written_path);
    let qualifier = written_path
        .rsplit_once('.')
        .map(|(qualifier, _)| qualifier);

    let (label, help) = if let Some((enum_name, variants)) = enum_info {
        if variants.iter().any(|v| v == variant_name) {
            let qualified = format!("{}.{}", enum_name, variant_name);
            match (qualifier, bare_allowed) {
                (Some(_), true) => (
                    format!("the enum is `{}`", enum_name),
                    format!("Use `{}`, or just `{}`", qualified, variant_name),
                ),
                (Some(_), false) => (
                    format!("the enum is `{}`", enum_name),
                    format!("Use `{}` to match this variant", qualified),
                ),
                (None, false) => (
                    "bare variants work only in match arms".to_string(),
                    format!("Use `{}` to match this variant", qualified),
                ),
                (None, true) => (
                    format!("the enum is `{}`", enum_name),
                    format!("Use `{}` to match this variant", variant_name),
                ),
            }
        } else {
            (
                format!("no variant `{}` on `{}`", variant_name, enum_name),
                unknown_variant_help(enum_name, variant_name, variants, bare_allowed),
            )
        }
    } else if value_ty.is_variable() || value_ty.is_error() || value_ty.is_never() {
        (
            "not a variant of any enum in scope".to_string(),
            "Check that an enum declares this variant, and check its spelling".to_string(),
        )
    } else {
        (
            format!("the value is `{}`, not an enum", value_ty),
            format!(
                "Use a pattern that matches `{}`, e.g. a binding or `_`",
                value_ty
            ),
        )
    };

    LisetteDiagnostic::error("Variant not found")
        .resolve_code("variant_not_found")
        .label(&span, label)
        .help(help)
}

pub(crate) const VALUE_AND_BOOL_HELP: &str = "Destructure the tuple with `let (value, ok) = ...`. \
                                   A value and a `bool` form a tuple, not an `Option`";

pub fn option_pattern_on_value_and_bool(ty: &Type, variant: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Variant not found")
        .resolve_code("variant_not_found")
        .label(
            &span,
            format!(
                "`{}` is an `Option` variant, but the value is `{}`",
                variant, ty
            ),
        )
        .help(VALUE_AND_BOOL_HELP)
}

pub fn struct_not_found(identifier: &str, span: Span) -> LisetteDiagnostic {
    let simple_name = identifier.rsplit('.').next().unwrap_or(identifier);
    let qualifier_offset = (identifier.len() - simple_name.len()) as u32;
    let name_span = Span::new(
        span.file_id,
        span.byte_offset + qualifier_offset,
        simple_name.len() as u32,
    );

    LisetteDiagnostic::error("Struct not found")
        .resolve_code("struct_not_found")
        .label(&name_span, "not declared or imported")
        .help("Define or import this struct")
}

fn go_builtin_hint(name: &str) -> Option<&'static str> {
    match name {
        "len" => Some("Use `items.length()`. Lisette has no `len` builtin"),
        "cap" => Some("Use `items.capacity()`. Lisette has no `cap` builtin"),
        "make" => Some(
            "Use `Slice.new<T>()`, `Map.new<K, V>()`, or `Channel.new<T>()`. Lisette has no `make` builtin",
        ),
        "append" => Some("Use `items.append(1)`. Lisette has no `append` builtin"),
        "close" => Some("Use `ch.close()`. Lisette has no `close` builtin"),
        "copy" => Some("Use `dst.copy_from(src)`. Lisette has no `copy` builtin"),
        "delete" => Some("Use `map.delete(key)`. Lisette has no `delete` builtin"),
        "new" => {
            Some("Use `MyStruct { field: value }` or `MyType.new()`. Lisette has no `new` builtin")
        }
        "print" | "println" | "printf" => Some(
            "Use `fmt.Println`, `fmt.Printf`, etc. after `import \"go:fmt\"`. Lisette has no `print` builtin",
        ),
        _ => None,
    }
}
