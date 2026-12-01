use crate::LisetteDiagnostic;
use std::fmt::Display;
use std::mem;
use syntax::ast::{Annotation, BinaryOperator, BindingKind, Span};
use syntax::program::strip_go_prefix;
use syntax::types::{FunctionParameter, SELF_TYPE_NAME, SimpleKind, Type};

pub fn internal_error(detail: &str, span: Option<&Span>) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Internal compiler error")
        .with_infer_code("internal_error")
        .with_help(format!("Lisette has a bug: {detail}. Please report it"));
    match span {
        Some(span) => diagnostic.with_span_primary_label(span, "the compiler failed here"),
        None => diagnostic,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MismatchedTailKind {
    Result,
    Option,
    Partial,
    Value,
}

impl MismatchedTailKind {
    pub fn allow_alias(&self) -> &'static str {
        match self {
            Self::Result => "unused_result",
            Self::Option => "unused_option",
            Self::Partial => "unused_partial",
            Self::Value => "unused_value",
        }
    }
}

pub fn mismatched_tail_value(
    actual_span: &Span,
    actual_ty: &str,
    expected_span: &Span,
    expected_ty: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Mismatch between return type and return value")
        .with_infer_code("mismatched_return_value")
        .with_span_primary_label(actual_span, format!("returns `{}`", actual_ty))
        .with_span_label(
            expected_span,
            format!("has `{}` as implicit return type", expected_ty),
        )
        .with_help(format!(
            "If the `{}` return type is intended, discard the return value with `let _ = ...`. If the `{}` return value is intended, add `-> {}` to the function signature.",
            expected_ty, actual_ty, actual_ty
        ))
}

pub fn blank_import_non_go(blank_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Blank import of a Lisette package")
        .with_resolve_code("blank_import_non_go")
        .with_span_label(&blank_span, "only allowed for Go packages")
        .with_help(
            "Remove the underscore. Blank imports are allowed only for Go imports, \
             because Lisette packages have no `init()` side effects.",
        )
}

pub fn import_conflict(
    alias: &str,
    path1: &str,
    path2: &str,
    name_span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Import conflict")
        .with_resolve_code("import_conflict")
        .with_span_label(
            &name_span,
            format!("conflicts with prior import `{}`", alias),
        )
        .with_help(format!(
            "Add an alias to at least one of the imports: `import my_{} \"{}\"`. \
             `{}` and `{}` resolve to the same name",
            alias, path2, path1, path2
        ))
}

pub fn reserved_import_alias(alias: &str, alias_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved import alias")
        .with_resolve_code("reserved_import_alias")
        .with_span_label(&alias_span, "reserved name")
        .with_help(format!(
            "Choose a different alias, e.g. `import my_{} \"...\"`. \
             `{}` is a reserved name and cannot be used as an import alias",
            alias, alias
        ))
}

pub fn duplicate_import_path(path: &str, name_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate import")
        .with_resolve_code("duplicate_import")
        .with_span_label(&name_span, "already imported above")
        .with_help(format!(
            "Remove the duplicate import. Package `{}` is already imported.",
            path
        ))
}

pub fn name_shadows_import(name: &str, import_path: &str, name_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Name shadows import")
        .with_resolve_code("name_shadows_import")
        .with_span_label(&name_span, format!("conflicts with `{}`", import_path))
        .with_help(format!(
            "Rename `{}` or re-alias the package, e.g. `import {} \"{}\"`. \
             `{}` shadows the package alias `{}`.",
            name,
            suggested_import_alias(import_path, name),
            import_path,
            name,
            import_path
        ))
}

fn suggested_import_alias(import_path: &str, name: &str) -> String {
    let path = strip_go_prefix(import_path).unwrap_or(import_path);
    let mut alias = match path.rsplit_once('/') {
        Some((head, last)) => {
            let parent = head.rsplit_once('/').map_or(head, |(_, parent)| parent);
            format!("{}_{}", alias_segment(parent), alias_segment(last))
        }
        None => format!("{}_pkg", alias_segment(path)),
    };
    if alias == name {
        alias.push_str("_pkg");
    }
    alias
}

fn alias_segment(segment: &str) -> String {
    segment
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub fn statement_as_tail(span: Span, expected: &Type) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Missing value at end of block")
        .with_infer_code("statement_as_tail")
        .with_span_label(&span, "produces `()`");

    if matches!(expected, Type::Function(_)) {
        return diagnostic.with_help(
            "The block must produce a function, but it ends in a statement. \
             End the block with a function, or write a closure, e.g. `|| { ... }`",
        );
    }

    let fix = if expected.is_result() {
        let success = match expected.get_type_params() {
            Some([ok, ..]) if ok.is_unit() => "Ok(())",
            _ => "Ok(value)",
        };
        format!("End the block with `{}` or `Err(...)`.", success)
    } else if expected.is_option() {
        "End the block with `Some(value)` or `None`.".to_string()
    } else {
        format!(
            "End the block with an expression that produces `{}`.",
            expected
        )
    };

    diagnostic.with_help(format!("{} The block must produce `{}`.", fix, expected))
}

pub fn invalid_map_initialization(key: &Type, value: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Map` initialization")
        .with_infer_code("invalid_map_initialization")
        .with_span_label(&span, "invalid syntax")
        .with_help(format!(
            "To initialize a `Map`, use `Map.new<{}, {}>()`",
            key, value
        ))
}

pub fn self_type_not_supported(span: Span) -> LisetteDiagnostic {
    let name_span = Span::new(span.file_id, span.byte_offset, SELF_TYPE_NAME.len() as u32);
    LisetteDiagnostic::error("Use of `Self` type")
        .with_resolve_code("self_type_not_supported")
        .with_span_label(&name_span, "disallowed")
        .with_help(
            "Use a type parameter, e.g. \
             `interface Ranked<T> { fn compare(other: T) -> int }`. \
             `Self` is only allowed inside an `impl` block",
        )
}

pub fn self_type_with_arguments(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type arguments on `Self`")
        .with_resolve_code("self_type_with_arguments")
        .with_span_label(&span, "invalid")
        .with_help(format!("Use bare `Self`, which already means `{target}`"))
}

pub fn self_type_as_impl_target(span: Span) -> LisetteDiagnostic {
    let name_span = Span::new(span.file_id, span.byte_offset, SELF_TYPE_NAME.len() as u32);
    LisetteDiagnostic::error("Use of `Self` type")
        .with_resolve_code("self_type_as_impl_target")
        .with_span_label(&name_span, "disallowed")
        .with_help("Rename this type. `Self` is reserved for the type of an `impl` block.")
}

pub fn self_type_is_reserved(kind: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved type name")
        .with_resolve_code("self_type_is_reserved")
        .with_span_label(&span, "reserved")
        .with_help(format!(
            "Rename this {kind}. `Self` is reserved for the type of an `impl` block"
        ))
}

pub fn self_in_interface_method(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Receiver on interface method")
        .with_resolve_code("self_in_interface_method")
        .with_span_label(&span, "not allowed here")
        .with_help("Remove `self` from the signature. Interface methods declare no receiver")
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
            .with_resolve_code("type_not_found")
            .with_span_label(&name_span, "only available in test files")
            .with_help(
                "`TestContext` is given to `#[test]` functions in `.test.lis` files and is not available in production code",
            );
    }

    let looks_like_type_param = simple_name.len() == 1
        && simple_name.chars().next().is_some_and(|c| c.is_uppercase())
        || ["Key", "Value", "Item", "Error", "Elem", "In", "Out"].contains(&simple_name);

    if looks_like_type_param {
        return LisetteDiagnostic::error("Undeclared type parameter")
            .with_resolve_code("type_not_found")
            .with_span_label(&name_span, "looks like a type parameter")
            .with_help(format!(
                "Declare the type parameter, e.g. `impl<{t}>` or `fn foo<{t}>`",
                t = simple_name
            ));
    }

    let diagnostic = LisetteDiagnostic::error("Type not found").with_resolve_code("type_not_found");

    if let Some((prefix, _)) = type_name.split_once('.') {
        if prefix_is_package {
            return diagnostic
                .with_span_label(
                    &name_span,
                    format!("`{simple_name}` not found in package `{prefix}`"),
                )
                .with_help("Ensure the type is exported and spelled correctly");
        }
        let prefix_span = Span::new(
            annotation_span.file_id,
            annotation_span.byte_offset,
            prefix.len() as u32,
        );
        return diagnostic
            .with_span_label(&prefix_span, "not declared or imported")
            .with_help(format!("Import the `{prefix}` package"));
    }

    let diagnostic = diagnostic.with_span_label(&name_span, "not declared or imported");
    match foreign_type_alias(simple_name) {
        Some(suggestion) => diagnostic.with_help(format!("Did you mean `{}`?", suggestion)),
        None => diagnostic.with_help(format!(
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
        .with_resolve_code("value_in_type_position")
        .with_span_label(&name_span, format!("expected type, found {}", kind));

    if let Some(help) = help {
        diag = diag.with_help(help);
    }

    diag
}

pub fn integer_in_type_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Integer in type position")
        .with_infer_code("integer_in_type_position")
        .with_span_label(&span, "expected a type, found an integer literal")
        .with_help("Integer literals are not valid type arguments.")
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
        .with_resolve_code("type_not_found")
        .with_span_label(&name_span, "not declared by this `impl`")
        .with_help(format!(
            "Declare the type parameter: `impl<{t}> {r}<{t}>`",
            t = type_name,
            r = receiver_name
        ))
}

pub fn type_param_with_args(type_arg_count: usize, span: Span) -> LisetteDiagnostic {
    let noun = if type_arg_count == 1 {
        "type argument"
    } else {
        "type arguments"
    };

    LisetteDiagnostic::error("Invalid type argument")
        .with_infer_code("type_param_with_args")
        .with_span_label(&span, "type is not parameterized")
        .with_help(format!("Remove {}", noun))
}

pub fn type_args_on_non_generic(type_arg_count: usize, span: Span) -> LisetteDiagnostic {
    let noun = if type_arg_count == 1 {
        "type argument"
    } else {
        "type arguments"
    };

    LisetteDiagnostic::error("Unexpected type arguments")
        .with_infer_code("type_arg_on_non_generic")
        .with_span_label(&span, "accepts no type arguments")
        .with_help(format!("Remove the {} from this call", noun))
}

pub fn circular_type_alias(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Circular type alias")
        .with_resolve_code("circular_type_alias")
        .with_span_label(&span, format!("`{}` references itself", type_name))
        .with_help("Type aliases cannot be recursive")
}

pub fn const_reads_runtime_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`const` reads a value that is not a constant")
        .with_infer_code("const_requires_simple_expression")
        .with_span_label(&span, format!("`{name}` is not a constant"))
        .with_help(format!(
            "A `const` initializer can use only literals and other constants. Use `let` to bind a value computed from `{name}`"
        ))
}

pub fn const_disallows_composite(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Composite value in `const`")
        .with_infer_code("const_disallows_composite")
        .with_span_label(&span, "not allowed")
        .with_help(
            "Use a function that returns the value. `const` only accepts primitive values: `bool`, `int`, `float`, and `string`",
        )
}

pub fn const_cycle(cycle: &[String], span: Span) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::error("`const` init cycle")
        .with_infer_code("const_cycle")
        .with_help(
            "`const` initializers cannot refer to themselves, either directly or transitively",
        );
    diagnostic = if cycle.len() == 1 {
        diagnostic.with_span_label(&span, "self-reference")
    } else {
        let chain = cycle
            .iter()
            .map(|name| format!("`{}`", name))
            .collect::<Vec<_>>()
            .join(" → ");
        diagnostic.with_span_label(&span, format!("cycle: {} → `{}`", chain, cycle[0]))
    };
    diagnostic
}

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
            .with_resolve_code("nil_not_supported")
            .with_span_label(&span, "does not exist")
            .with_help(help);
    }

    if variable_name == "_" {
        return LisetteDiagnostic::error("Cannot read `_`")
            .with_resolve_code("underscore_read")
            .with_span_label(&span, "`_` discards a value")
            .with_help(
                "Bind the value to a name to use it. `_` binds nothing, so it cannot be read",
            );
    }

    if let Some(hint) = go_builtin_hint(variable_name) {
        return LisetteDiagnostic::error("Name not found")
            .with_resolve_code("name_not_found")
            .with_span_label(&span, "not a Lisette builtin")
            .with_help(hint);
    }

    if let Some(qualified) = qualified {
        return LisetteDiagnostic::error("Name not found")
            .with_resolve_code("name_not_found")
            .with_span_label(&span, "not declared or imported")
            .with_help(format!("Did you mean `{qualified}`?"));
    }

    // `t` is the conventional name for the handle a `#[test]` receives, but it is an
    // ordinary parameter the test must declare, not an implicit binding. A close-name
    // suggestion takes precedence, since then the real fix is the typo, not a new param.
    if suggestion.is_none()
        && let Some(function) = test_fn_name.filter(|_| variable_name == "t")
    {
        return LisetteDiagnostic::error("Undeclared test handle")
            .with_resolve_code("undeclared_test_handle")
            .with_span_label(&span, format!("`{function}` declares no `t` parameter"))
            .with_help(format!(
                "Declare a `t` parameter to receive the test handle: `fn {function}(t)`"
            ));
    }

    let mut diagnostic = LisetteDiagnostic::error("Name not found")
        .with_resolve_code("name_not_found")
        .with_span_label(&span, "not declared or imported");

    if let Some(suggestion) = suggestion {
        diagnostic = diagnostic.with_help(format!("Did you mean `{}`?", suggestion));
    } else {
        diagnostic = diagnostic.with_help(format!("Define or import `{}`", variable_name));
    }

    diagnostic
}

/// Pick a `nil`-replacement hint tailored to the expected type.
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
        .with_resolve_code("self_in_static_method")
        .with_span_label(&span, "`self` is not available here")
        .with_help("Add a `self` parameter to the method if you need an instance method")
}

pub fn static_method_called_on_instance(
    method_name: &str,
    type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Static method called on instance")
        .with_infer_code("static_method_on_instance")
        .with_span_label(&span, format!("`{}` is a static method", method_name))
        .with_help(format!(
            "Call it as `{}.{}(...)` on the type, not on an instance",
            type_name, method_name
        ))
}

pub fn variant_through_value(enum_name: &str, variant_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Enum variant reached through a value")
        .with_infer_code("variant_through_value")
        .with_span_label(
            &span,
            format!("`{variant_name}` is a variant of `{enum_name}`"),
        )
        .with_help(format!(
            "Name the variant through its enum: `{enum_name}.{variant_name}`"
        ))
}

pub fn function_or_value_not_found_in_package(
    name: &str,
    package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Name not found")
        .with_resolve_code("not_found_in_package")
        .with_span_label(
            &span,
            format!("`{}` not found in package `{}`", name, package),
        )
        .with_help("Ensure the name is exported and spelled correctly")
}

pub fn unsupported_go_symbol(
    name: &str,
    package: &str,
    reason: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unsupported Go symbol")
        .with_resolve_code("unsupported_go_symbol")
        .with_span_label(&span, format!("Lisette cannot use `{}.{}`", package, name))
        .with_help(reason)
}

pub fn receiver_type_mismatch(
    impl_type: &str,
    receiver_type: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("receiver_type_mismatch")
        .with_span_label(
            &span,
            format!(
                "expected `{}`, `Ref<{}>`, or `mut Ref<{}>`, found `{}`",
                impl_type, impl_type, impl_type, receiver_type
            ),
        )
        .with_help(format!(
            "Change the receiver type to `{}` for a copy, `Ref<{}>` to point at it, \
             or `mut Ref<{}>` to write through it",
            impl_type, impl_type, impl_type
        ))
}

pub fn receiver_must_be_named_self(actual_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid receiver name")
        .with_infer_code("receiver_not_self")
        .with_span_label(&span, "expected `self`")
        .with_help(format!(
            "Rename `{}` to `self`. In an instance method definition, Lisette expects the first parameter to be named `self`",
            actual_name
        ))
}

pub fn stringer_signature_mismatch(method_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved method signature")
        .with_infer_code("stringer_signature_mismatch")
        .with_span_label(
            &span,
            format!("`{}` must have signature `(self) -> string`", method_name),
        )
        .with_help(format!(
            "Change the signature to `(self) -> string`, or rename the method. `{}` is reserved for the Go `fmt.Stringer` (or `fmt.GoStringer`) interface and is auto-emitted by Lisette",
            method_name
        ))
}

pub fn json_method_override(method_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reserved JSON method")
        .with_infer_code("json_method_override")
        .with_span_label(
            &span,
            format!("`{}` collides with the method generated by `#[json]`", method_name),
        )
        .with_help(
            "Remove this method, or drop `#[json]` and write both yourself. `#[json]` already generates `MarshalJSON` and `UnmarshalJSON`",
        )
}

pub fn json_non_serializable_field(span: &Span, kind: &str, skippable: bool) -> LisetteDiagnostic {
    let fix = if skippable {
        "Drop the field, or exclude it with `#[json(skip)]`."
    } else {
        "Remove it from the variant."
    };
    LisetteDiagnostic::error("Non-serializable field in a `#[json]` type")
        .with_infer_code("json_non_serializable_field")
        .with_span_label(span, format!("a {kind} cannot be JSON-encoded"))
        .with_help(format!(
            "{fix} Go's `encoding/json` cannot marshal {kind}s."
        ))
}

pub fn cast_grants_permission(source: &str, target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing write permission")
        .with_infer_code("needs_writable")
        .with_span_label(
            &span,
            format!("cannot convert `{source}` to the more permissive `{target}`"),
        )
        .with_help(
            "Keep the value writable where it is created, or cast a `.clone()`. \
             A cast may drop `mut`, never restore it",
        )
}

pub fn immutable_loop_binding(
    variable_name: &str,
    collection: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let target = match collection {
        Some(collection) => format!("`{collection}[i]`"),
        None => "the collection by index".to_string(),
    };
    LisetteDiagnostic::error("Immutable loop binding")
        .with_infer_code("immutable")
        .with_span_label(
            &span,
            format!("`{variable_name}` binds a copy of each element"),
        )
        .with_help(format!(
            "Bind with `for mut {variable_name}` to write to the copy, \
             or write through {target} to update the collection"
        ))
}

pub fn loop_copy_write(
    variable_name: &str,
    collection: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let help = match collection {
        Some(collection) => format!(
            "Write through `{collection}[i]` to update the collection. \
             `{variable_name}` is a copy of the element, and the loop body does not read it \
             after this write, so the collection keeps its old value"
        ),
        None => format!(
            "`{variable_name}` is a copy of the element, and the loop body does not read it \
             after this write, so the write is lost"
        ),
    };
    LisetteDiagnostic::warn("Write to a loop copy")
        .with_infer_code("loop_copy_write")
        .with_span_label(&span, format!("only changes `{variable_name}`"))
        .with_help(help)
}

pub fn loop_binding_read_only(variable_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Immutable loop binding")
        .with_infer_code("immutable")
        .with_span_label(&span, format!("`{variable_name}` binds read-only elements"))
        .with_help(format!(
            "Bind with `for mut {variable_name}` to keep the elements writable"
        ))
}

pub fn mut_without_effect(written: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`mut` has no effect")
        .with_infer_code("mut_without_effect")
        .with_span_label(&span, "invalid")
        .with_help(format!(
            "Use `mut Ref<{written}>` for a writable pointer, or remove `mut` for a copy"
        ))
}

pub fn mut_on_impl_target(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`mut` has no effect")
        .with_infer_code("mut_on_impl_target")
        .with_span_label(&span, "invalid")
        .with_help(format!(
            "Remove `mut`. An `impl` block names the type being implemented, \
             and each method decides its own receiver, e.g. `self: mut Ref<{target}>`"
        ))
}

pub fn mut_under_read_only_wrapper(
    wrapper: &str,
    wrapper_span: Span,
    contents_span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`mut` has no effect")
        .with_infer_code("mut_without_effect")
        .with_span_label(&wrapper_span, "read-only")
        .with_span_label(&contents_span, "`mut` has no effect")
        .with_help(format!(
            "Write `mut` before `{wrapper}`, or remove the inner `mut`. \
             A read-only container makes its contents read-only"
        ))
}

pub fn assert_type_needs_concrete(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot assert to a type parameter")
        .with_infer_code("needs_writable")
        .with_span_label(&span, format!("`{target}` is not a concrete type"))
        .with_help(
            "Assert to a concrete read-only type. A type parameter could stand for a \
             writable type, and an assertion from `Unknown` never grants permission",
        )
}

pub fn assert_type_grants_permission(target: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing write permission")
        .with_infer_code("needs_writable")
        .with_span_label(
            &span,
            format!("cannot assert to the more permissive `{target}`"),
        )
        .with_help(
            "Assert to the read-only type, then write to a `.clone()`. An assertion may \
             narrow `Unknown` to a read-only type, never a writable one",
        )
}

pub fn spread_needs_writable(element_ty: &str, actual_ty: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing write permission")
        .with_infer_code("needs_writable")
        .with_span_label(
            &span,
            format!("spreads read-only elements where `{element_ty}` is expected"),
        )
        .with_help(format!(
            "Keep the elements writable where they are created, or pass clones. \
             Each spread element becomes a `{element_ty}` argument, and `{actual_ty}` \
             holds read-only elements"
        ))
}

pub fn aliased_writable_argument(
    place: &str,
    span: Span,
    indices_may_differ: bool,
) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Aliased writable argument")
        .with_infer_code("aliased_writable_argument");
    if indices_may_differ {
        diagnostic
            .with_span_label(
                &span,
                format!("`{place}` and another index in the same call can name the same element"),
            )
            .with_help(
                "The two indices can be equal when the program runs. \
                 Write one index as a constant offset of the other, such as `i` and `i + 1`, \
                 or pass a `.clone()` of the read-only argument",
            )
    } else {
        diagnostic
            .with_span_label(
                &span,
                format!("`{place}` is passed writably and again in the same call"),
            )
            .with_help(format!(
                "Pass `{place}.clone()` in one position. \
                 The callee's other view of `{place}` would change under it"
            ))
    }
}

#[derive(Debug, Clone)]
pub enum WriteContext {
    Element(ElementDeclaration),
    Parameter(String),
    Field(String),
    LoopElement {
        binding: String,
        collection: Option<String>,
    },
    LoopCopy {
        binding: String,
        collection: Option<String>,
    },
    AliasOf {
        binding: String,
        source: String,
    },
    ReadOnlyAnnotation(String),
    CallResult {
        callee: String,
        binding_source_span: Option<Span>,
    },
    GoFieldCopy {
        place: String,
        /// `i` for a slice, `k` for a map.
        index: &'static str,
    },
    ReadOnlyOwner {
        owner: String,
        field: String,
        origin: Option<String>,
    },
    ImmutableBinding(String),
}

#[derive(Debug, Clone)]
pub struct ReadOnlyComponent {
    pub kind: ReadOnlyComponentKind,
    pub declared: String,
    pub actual: String,
    pub span: Span,
    pub context: Option<WriteContext>,
}

#[derive(Debug, Clone)]
pub enum ReadOnlyComponentKind {
    Field(String),
    Spread(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct ElementDeclaration {
    pub name: String,
    pub replacement_type: String,
    pub place: String,
    /// `i` for a slice, `k` for a map.
    pub index: &'static str,
    /// None when the declaration sits in another file.
    pub declaration_span: Option<Span>,
}

const WRITABLE_AT_CREATION: &str =
    "Make the value writable where it is created, or pass a `.clone()`";

pub fn needs_writable_help(expected: &str, actual: &str, context: Option<WriteContext>) -> String {
    let remedy = needs_writable_remedy(expected, actual, context);
    format!("{remedy}. `{expected}` permits writes, `{actual}` does not")
}

pub fn needs_writable_remedy(
    expected: &str,
    actual: &str,
    context: Option<WriteContext>,
) -> String {
    match context {
        Some(WriteContext::ImmutableBinding(name)) => format!("Declare `let mut {name}`"),
        Some(WriteContext::Parameter(name)) => {
            format!("Declare the parameter `{name}` as `{expected}`")
        }
        Some(WriteContext::Field(name)) => format!("Declare the field `{name}` as `{expected}`"),
        Some(WriteContext::ReadOnlyOwner { owner, field, .. }) => format!(
            "Make `{owner}` writable where it is created. \
             `{field}` is declared writable, but `{owner}` is read-only, so its fields are too"
        ),
        Some(WriteContext::AliasOf { binding, source }) => format!(
            "Make `{source}` writable, or pass a `.clone()`. \
             `{binding}` shares storage with `{source}`, which is read-only"
        ),
        Some(WriteContext::ReadOnlyAnnotation(binding)) => {
            format!("Declare `{binding}` as `{expected}`. It is declared as `{actual}`")
        }
        Some(WriteContext::CallResult { callee, .. }) => {
            format!("Declare the return type of `{callee}` as `{expected}`. It returns `{actual}`")
        }
        Some(WriteContext::GoFieldCopy { place, index }) => go_field_copy_help(&place, index),
        Some(WriteContext::LoopElement {
            binding,
            collection,
        }) => match collection {
            Some(collection) => format!(
                "Declare `let mut {collection}`. \
                 `{binding}` binds elements of `{collection}`, which is read-only"
            ),
            None => format!("`{binding}` binds read-only elements"),
        },
        Some(WriteContext::LoopCopy {
            binding,
            collection,
        }) => match collection {
            Some(collection) => format!(
                "Bind with `for mut {binding}` to write to the copy, or write through \
                 `{collection}[i]` to update the collection. `{binding}` binds a copy of each element"
            ),
            None => format!(
                "Bind with `for mut {binding}` to write to the copy. \
                 `{binding}` binds a copy of each element"
            ),
        },
        _ => WRITABLE_AT_CREATION.to_string(),
    }
}

pub fn needs_writable_argument_help(actual: &str, requirement: &str) -> String {
    format!("{WRITABLE_AT_CREATION}. {requirement}, and `{actual}` does not permit writes")
}

fn go_field_copy_help(place: &str, index: &str) -> String {
    format!(
        "Write to `{place}[{index}]` directly. Each read of `{place}` copies it out of \
         a Go field, so a write to the copy does not reach the field"
    )
}

pub fn read_only_construction(
    expected: &str,
    actual: &str,
    constructed: &str,
    behind_ref: bool,
    components: &[ReadOnlyComponent],
) -> LisetteDiagnostic {
    let mut diagnostic =
        LisetteDiagnostic::error("Missing write permission").with_infer_code("needs_writable");
    let mut fields: Vec<&str> = vec![];
    let mut remedies: Vec<String> = vec![];
    for component in components {
        let ReadOnlyComponent {
            kind,
            declared,
            actual,
            span,
            context,
        } = component;
        let label = match kind {
            ReadOnlyComponentKind::Field(name) => {
                fields.push(name);
                format!("`{name}` is declared `{declared}`, but receives `{actual}`")
            }
            ReadOnlyComponentKind::Spread(supplied) => {
                fields.extend(supplied.iter().map(String::as_str));
                let verb = if supplied.len() == 1 { "comes" } else { "come" };
                format!(
                    "`{}` {verb} from a read-only `{actual}`",
                    supplied.join("`, `")
                )
            }
        };
        diagnostic = diagnostic.with_span_label(span, label);
        let remedy = needs_writable_remedy(declared, actual, context.clone());
        if !remedies.contains(&remedy) {
            remedies.push(remedy);
        }
    }
    let subject = match fields.as_slice() {
        [field] => format!("`{field}`"),
        [init @ .., last] => format!("`{}` and `{last}`", init.join("`, `")),
        [] => unreachable!("a read-only construction names at least one component"),
    };
    let outcome = if behind_ref {
        format!(
            "so the new `{constructed}` is read-only. A reference to it is `{actual}` \
             where `{expected}` is expected."
        )
    } else {
        format!("so the new `{constructed}` is read-only where `{expected}` is expected.")
    };
    diagnostic.with_help(format!(
        "{}. {subject} received less `mut` than declared, {outcome}",
        remedies.join(". ")
    ))
}

pub struct WriteTypes<'a> {
    pub governing: &'a str,
    pub root: &'a str,
    pub required: &'a str,
}

pub fn write_through_read_only(
    place: &str,
    hop: &str,
    types: WriteTypes<'_>,
    span: Span,
    context: Option<WriteContext>,
) -> LisetteDiagnostic {
    let WriteTypes {
        governing: governing_type,
        root: root_type,
        required: required_type,
    } = types;
    let diagnostic = LisetteDiagnostic::error(format!("Cannot write to `{place}`"))
        .with_infer_code("write_through_read_only");
    let element = match context {
        Some(WriteContext::Element(element)) => element,
        other => {
            let help = match other {
                Some(WriteContext::Parameter(name)) => {
                    format!("Declare the parameter `{name}` as `{required_type}`")
                }
                Some(WriteContext::Field(name)) => {
                    format!("Declare the field `{name}` as `mut {governing_type}`")
                }
                Some(WriteContext::LoopElement {
                    binding,
                    collection: Some(collection),
                }) => format!(
                    "Declare `let mut {collection}`. \
                     `{binding}` binds elements of `{collection}`, which is read-only"
                ),
                Some(WriteContext::LoopElement { binding, .. }) => format!(
                    "Declare the collection with `let mut`. \
                     `{binding}` binds read-only elements"
                ),
                Some(WriteContext::LoopCopy { binding, .. }) => format!(
                    "Bind with `for mut {binding}` to write to the copy. \
                     `{binding}` binds a copy of each element"
                ),
                Some(WriteContext::AliasOf { binding, source }) => format!(
                    "Make `{source}` writable, or write to a `.clone()` for an independent copy. \
                     `{binding}` shares storage with `{source}`, which is read-only"
                ),
                Some(WriteContext::ReadOnlyAnnotation(binding)) => format!(
                    "Declare `{binding}` as `{required_type}` to write through it. \
                     It is declared as `{root_type}`"
                ),
                Some(WriteContext::ReadOnlyOwner {
                    owner,
                    field,
                    origin,
                }) => {
                    let action = match origin {
                        Some(callee) => format!(
                            "Declare the return type of `{callee}` with `mut`, because `{owner}` comes from it"
                        ),
                        None => format!("Make `{owner}` writable where it is created"),
                    };
                    format!(
                        "{action}. `{field}` is declared writable, but `{owner}` is read-only, \
                         so its fields are too"
                    )
                }
                Some(WriteContext::GoFieldCopy { place, index }) => {
                    go_field_copy_help(&place, index)
                }
                Some(WriteContext::CallResult { callee, .. }) => format!(
                    "Declare the return type of `{callee}` as `{required_type}`, or bind the \
                     result and write to a `.clone()`. It returns `{root_type}`"
                ),
                _ => format!(
                    "Make it `mut {governing_type}` where it is created, \
                     or write to a `.clone()` for an independent copy"
                ),
            };
            let label = if hop.is_empty() {
                format!("`{governing_type}` permits no write")
            } else {
                format!("`{hop}` is read-only")
            };
            return diagnostic.with_span_label(&span, label).with_help(help);
        }
    };
    let ElementDeclaration {
        name,
        replacement_type,
        place,
        index,
        declaration_span,
    } = element;
    let rule = format!("`mut` makes `{name}` writable, but `{name}[{index}]` is still read-only");
    let remedy = format!(
        "Declare `{name}` as `{replacement_type}` to make both `{name}` and `{name}[{index}]` writable"
    );
    let mut diagnostic =
        diagnostic.with_span_label(&span, format!("this write goes through `{place}`"));
    let help = match declaration_span {
        Some(declaration_span) => {
            diagnostic = diagnostic.with_span_label(&declaration_span, &rule);
            remedy
        }
        None => format!("{remedy}. {rule}"),
    };
    diagnostic.with_help(help)
}

pub enum MutationHint<'a> {
    Pointer(&'a str),
    WritingCallee(&'a str),
}

pub fn underscore_assignment(span: Span, is_discard: bool) -> LisetteDiagnostic {
    let help = if is_discard {
        "To discard a value, write `let _ =` instead of `_ =`"
    } else {
        "Bind the value to a name, then change that name"
    };
    LisetteDiagnostic::error("Cannot assign to `_`")
        .with_resolve_code("underscore_assignment")
        .with_span_label(&span, "`_` binds nothing")
        .with_help(help)
}

pub fn disallowed_mutation(
    variable_name: &str,
    span: Span,
    self_type_name: Option<&str>,
    binding_kind: Option<BindingKind>,
    is_const_binding: bool,
    hint: Option<MutationHint<'_>>,
) -> LisetteDiagnostic {
    if let Some(MutationHint::Pointer(ref_type)) = hint {
        return LisetteDiagnostic::error("Missing `.*` on a pointer write")
            .with_infer_code("immutable")
            .with_span_label(&span, format!("`{variable_name}` is a `{ref_type}`"))
            .with_help(format!(
                "Write through the pointer with `{variable_name}.*`"
            ));
    }
    if variable_name == "self" {
        if let Some(type_name) = self_type_name {
            LisetteDiagnostic::error("Immutable receiver")
                .with_infer_code("value_receiver_immutable")
                .with_span_label(&span, "receiver is immutable")
                .with_help(format!(
                    "Use `self: mut Ref<{type_name}>` to make the receiver mutable"
                ))
        } else {
            LisetteDiagnostic::error("Immutable receiver")
                .with_infer_code("value_receiver_immutable")
                .with_span_label(&span, "receiver is immutable")
                .with_help(
                    "Use `self: mut Ref<T>` to make the receiver mutable, \
                     where `T` is the type this `impl` targets",
                )
        }
    } else if is_const_binding {
        LisetteDiagnostic::error("Cannot mutate `const`")
            .with_infer_code("immutable")
            .with_span_label(&span, "cannot mutate a `const`")
            .with_help(format!(
                "Rebind with `let mut {variable_name} = {variable_name}` to mutate a local copy. `const` bindings are immutable"
            ))
    } else if binding_kind.is_some_and(|kind| kind.is_pattern_position()) {
        LisetteDiagnostic::error("Immutable variable")
            .with_infer_code("immutable")
            .with_span_label(&span, "patterns cannot bind with `mut`")
            .with_help(format!(
                "Rebind with `let mut {variable_name} = {variable_name}`, then mutate that"
            ))
    } else {
        let help = if binding_kind.is_some_and(|kind| kind.is_param()) {
            format!(
                "Rebind with `let mut {variable_name} = {variable_name}` to mutate a local copy. Parameters are immutable"
            )
        } else if let Some(MutationHint::WritingCallee(callee)) = hint {
            format!(
                "Declare using `let mut {variable_name}` to mark the variable mutable. \
                 {callee} writes to `{variable_name}`"
            )
        } else {
            format!("Declare using `let mut {variable_name}` to mark the variable mutable")
        };
        LisetteDiagnostic::error("Immutable variable")
            .with_infer_code("immutable")
            .with_span_label(
                &span,
                format!("`{variable_name}` was declared without `mut`"),
            )
            .with_help(help)
    }
}

pub fn self_reference_in_assignment(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot reassign variable while taking its reference")
        .with_infer_code("self_reference_in_assignment")
        .with_span_label(&span, "disallowed")
        .with_help("Separate the reassignment from reference taking, or use a different variable")
}

pub fn uppercase_binding(span: Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid binding name")
        .with_infer_code("uppercase_binding")
        .with_span_label(&span, "binding names must start with a lowercase letter")
        .with_help(format!("Use a lowercase name instead of `{}`", name))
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
            // A written qualifier can be unbound or can be another enum that is in scope, so
            // the fact covering both is the enum's own path.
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
            let label = format!("no variant `{}` on `{}`", variant_name, enum_name);
            let help = if let Some(closest) = variants
                .iter()
                .filter_map(|v| {
                    let d = levenshtein_distance(variant_name, v);
                    (d <= 2).then_some((v, d))
                })
                .min_by_key(|(_, d)| *d)
                .map(|(v, _)| v)
            {
                if bare_allowed {
                    format!("Did you mean `{}`?", closest)
                } else {
                    format!("Did you mean `{}.{}`?", enum_name, closest)
                }
            } else {
                let variants_fmt = if bare_allowed {
                    format_list(variants, |v| format!("`{}`", v))
                } else {
                    format_list(variants, |v| format!("`{}.{}`", enum_name, v))
                };
                format!(
                    "Available variants for `{}` are {}",
                    enum_name, variants_fmt
                )
            };
            (label, help)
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
        .with_resolve_code("variant_not_found")
        .with_span_label(&span, label)
        .with_help(help)
}

const VALUE_AND_BOOL_HELP: &str = "Destructure the tuple with `let (value, ok) = ...`. \
                                   A value and a `bool` form a tuple, not an `Option`";

pub fn option_pattern_on_value_and_bool(ty: &Type, variant: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Variant not found")
        .with_resolve_code("variant_not_found")
        .with_span_label(
            &span,
            format!(
                "`{}` is an `Option` variant, but the value is `{}`",
                variant, ty
            ),
        )
        .with_help(VALUE_AND_BOOL_HELP)
}

pub fn option_member_on_value_and_bool(ty: &Type, member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Member not found")
        .with_infer_code("member_not_found")
        .with_span_label(
            &span,
            format!(
                "`{}` is an `Option` method, but the value is `{}`",
                member, ty
            ),
        )
        .with_help(VALUE_AND_BOOL_HELP)
}

pub fn const_pattern_not_eligible(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern target is not a matchable value")
        .with_infer_code("const_pattern_not_eligible")
        .with_span_label(&span, "a function cannot be a match pattern")
        .with_help(format!(
            "`{}` is a function or method value. Const patterns match named constants or package-level values that the compiler can emit as a Go `case`, not callables.",
            name
        ))
}

pub fn const_pattern_outside_match_arm(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Const pattern outside a match arm")
        .with_infer_code("const_pattern_outside_match_arm")
        .with_span_label(&span, "const patterns are only allowed in match arms")
        .with_help(format!(
            "Match on `{0}` inside a `match` expression, or compare with `==` in a `let` or function parameter. `{0}` is a constant, so this pattern can fail to match.",
            name
        ))
}

pub fn arity_mismatch(
    expected: &[Type],
    actual: &[Type],
    generic_params: &[String],
    is_constructor: bool,
    variant_hint: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let expected_str = if !generic_params.is_empty() {
        generic_params.join(", ")
    } else {
        expected
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let actual_str = actual
        .iter()
        .map(|t| t.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let expected_count = expected.len();
    let actual_count = actual.len();
    let expected_word = if expected_count == 1 {
        "argument"
    } else {
        "arguments"
    };
    let actual_word = if actual_count == 1 {
        "argument"
    } else {
        "arguments"
    };

    LisetteDiagnostic::error("Wrong argument count")
        .with_infer_code("arg_count_mismatch")
        .with_expected_found_label(
            &span,
            &format!("({expected_str})"),
            &format!("({actual_str})"),
        )
        .with_help(format!(
            "This {} expects {} {} but received {} {}{}",
            if is_constructor {
                "constructor"
            } else {
                "function"
            },
            expected_count,
            expected_word,
            actual_count,
            actual_word,
            variant_hint
                .map(|variant| format!(". Did you mean `{variant}`?"))
                .unwrap_or_default()
        ))
}

pub fn generics_arity_mismatch(
    expected_generic_params: &[String],
    actual_type_args: &[Annotation],
    actual_types: &[Type],
    span: Span,
) -> LisetteDiagnostic {
    let expected: Vec<Type> = expected_generic_params
        .iter()
        .map(|param| Type::Parameter(param.as_str().into()))
        .collect();

    let expected_str = expected
        .iter()
        .map(|t| t.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let actual_str = actual_types
        .iter()
        .map(|t| t.to_string())
        .collect::<Vec<_>>()
        .join(", ");

    let expected_count = expected.len();
    let actual_count = actual_types.len();
    let expected_word = if expected_count == 1 {
        "type parameter"
    } else {
        "type parameters"
    };
    let actual_word = if actual_count == 1 {
        "type parameter"
    } else {
        "type parameters"
    };

    let generics_span =
        if let (Some(first), Some(last)) = (actual_type_args.first(), actual_type_args.last()) {
            let first_span = first.get_span();
            let last_span = last.get_span();
            Span::new(
                first_span.file_id,
                first_span.byte_offset.saturating_sub(1),
                (last_span.byte_offset + last_span.byte_length + 1)
                    .saturating_sub(first_span.byte_offset.saturating_sub(1)),
            )
        } else {
            span
        };

    LisetteDiagnostic::error("Wrong type argument count")
        .with_infer_code("type_arg_count_mismatch")
        .with_span_label(&generics_span, {
            if actual_types.iter().any(Type::is_error) {
                let noun = if actual_count == 1 {
                    "type argument"
                } else {
                    "type arguments"
                };
                format!(
                    "expected `<{}>`, found {} {}",
                    expected_str, actual_count, noun
                )
            } else {
                format!("expected `<{}>`, found `<{}>`", expected_str, actual_str)
            }
        })
        .with_help(format!(
            "This type expects {} {} but received {} {}",
            expected_count, expected_word, actual_count, actual_word
        ))
}

pub fn tuple_arity_mismatch(
    pattern_arity: usize,
    expected_arity: usize,
    span: Span,
) -> LisetteDiagnostic {
    let expected_word = if expected_arity == 1 {
        "element"
    } else {
        "elements"
    };
    let actual_word = if pattern_arity == 1 {
        "element"
    } else {
        "elements"
    };
    LisetteDiagnostic::error("Tuple size mismatch")
        .with_infer_code("tuple_element_count_mismatch")
        .with_span_label(
            &span,
            format!(
                "expected {} {}, found {} {}",
                expected_arity, expected_word, pattern_arity, actual_word
            ),
        )
        .with_help("Adjust the pattern to match the number of elements in the tuple.")
}

pub fn struct_pattern_on_tuple_variant(
    variant: &str,
    written: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not a struct variant")
        .with_infer_code("struct_pattern_on_tuple_variant")
        .with_span_label(&span, format!("`{variant}` is a tuple variant"))
        .with_help(format!("Match it with `{written}`"))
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
        .with_resolve_code("struct_not_found")
        .with_span_label(&name_span, "not declared or imported")
        .with_help("Define or import this struct")
}

pub fn struct_missing_fields(
    struct_name: &str,
    missing: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let fields_list = missing.join(", ");

    let simple_name = struct_name.rsplit('.').next().unwrap_or(struct_name);
    let qualifier_offset = (struct_name.len() - simple_name.len()) as u32;
    let name_span = Span::new(
        span.file_id,
        span.byte_offset + qualifier_offset,
        simple_name.len() as u32,
    );

    LisetteDiagnostic::error(format!("Struct `{}` is missing fields", simple_name))
        .with_infer_code("missing_struct_fields")
        .with_span_label(&name_span, format!("missing fields: {}", fields_list))
        .with_help("Initialize all fields, or add `..` to autofill the rest")
}

pub fn pattern_missing_fields(missing: &[String], span: Span) -> LisetteDiagnostic {
    let (noun, fields_fmt) = if missing.len() == 1 {
        ("field", format!("`{}`", missing[0]))
    } else {
        let formatted: Vec<String> = missing.iter().map(|f| format!("`{}`", f)).collect();
        ("fields", formatted.join(", "))
    };

    let pronoun = if missing.len() == 1 { "it" } else { "them" };

    LisetteDiagnostic::error("Missing pattern fields")
        .with_infer_code("pattern_missing_fields")
        .with_span_label(&span, format!("missing {}", fields_fmt))
        .with_help(format!(
            "Include the missing {}, or use `..` to ignore {}",
            noun, pronoun
        ))
}

pub fn private_field_access(
    field_name: &str,
    struct_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private field")
        .with_resolve_code("private_field_access")
        .with_span_label(&span, format!("private to `{}`", owning_package))
        .with_help(format!(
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
        .with_resolve_code("private_method_access")
        .with_span_label(&span, format!("private to `{}`", owning_package))
        .with_help(format!(
            "Mark the method as `pub`. Method `{}` of type `{}` is private",
            method_name, type_name
        ))
}

pub fn private_field_in_spread(
    field_name: &str,
    struct_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private field")
        .with_resolve_code("private_field_spread")
        .with_span_label(
            &span,
            format!("`{}` is private to `{}`", field_name, owning_package),
        )
        .with_help(format!(
            "Mark the field as `pub`. `{}` cannot be spread because field `{}` is private",
            struct_name, field_name
        ))
}

pub fn private_field_in_autofill(
    field_name: &str,
    struct_name: &str,
    owning_package: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Private field")
        .with_resolve_code("private_field_autofill")
        .with_span_label(
            &span,
            format!("`{}` is private to `{}`", field_name, owning_package),
        )
        .with_help(format!(
            "Provide an explicit value, or have `{}` expose `{}` as `pub` or offer a \
             constructor. `{}` of `{}` cannot be autofilled because `{}` is private to \
             package `{}`.",
            owning_package, field_name, field_name, struct_name, field_name, owning_package
        ))
}

pub enum FieldNoZeroCause<'a> {
    Type,
    TypeParameterUnbounded,
    EnumWithoutDefault,
    PrivateField {
        struct_name: &'a str,
        field: &'a str,
        owning_package: &'a str,
    },
    HiddenGoState {
        go_type: &'a str,
    },
}

pub fn field_no_zero(
    struct_name: &str,
    field_name: &str,
    field_ty: &Type,
    chain: &[&str],
    cause: FieldNoZeroCause<'_>,
    span: Span,
) -> LisetteDiagnostic {
    let path = if chain.is_empty() {
        field_name.to_string()
    } else {
        format!("{}.{}", field_name, chain.join("."))
    };
    let main = match cause {
        FieldNoZeroCause::PrivateField {
            struct_name: priv_struct,
            field: priv_field,
            owning_package: priv_package,
        } => format!(
            "Provide an explicit value for `{}`, or have `{}` expose `{}` as `pub`. \
             `{}` of `{}` cannot be autofilled because `{}.{}` is private to package `{}`.",
            field_name,
            priv_package,
            priv_field,
            field_name,
            struct_name,
            priv_struct,
            priv_field,
            priv_package
        ),
        FieldNoZeroCause::HiddenGoState { go_type } => format!(
            "Obtain a `{}` from its documented Go constructor and pass it explicitly, \
             or wrap the field type in `Option<T>`. Field `{}` is `{}`, which has Go-side \
             state hidden from Lisette, so it has no zero value.",
            go_type, path, go_type
        ),
        FieldNoZeroCause::TypeParameterUnbounded => format!(
            "Add the bound `<{}: Zeroable>`, provide an explicit value, or wrap the \
             field type in `Option<T>`. Field `{}` is the type parameter `{}`, which has \
             no zero value unless it is bounded.",
            field_ty, path, field_ty
        ),
        FieldNoZeroCause::EnumWithoutDefault => format!(
            "Mark one variant of `{}` as `#[default]`, provide an explicit value, or wrap \
             the field type in `Option<T>`. Field `{}` is the enum `{}`, which has no zero \
             value.",
            field_ty, path, field_ty
        ),
        FieldNoZeroCause::Type if chain.is_empty() => format!(
            "Provide an explicit value, or wrap the field type in `Option<T>`. \
             Field `{}` of type `{}` has no zero value.",
            field_name, field_ty
        ),
        FieldNoZeroCause::Type => format!(
            "Provide an explicit value for `{}`, or wrap the field type in `Option<T>`. \
             Field `{}` of type `{}` has no zero value.",
            field_name, path, field_ty
        ),
    };
    LisetteDiagnostic::error("Field has no zero value")
        .with_infer_code("field_no_zero")
        .with_span_label(&span, "no zero available")
        .with_help(main)
}

pub enum MapReadNoZeroCause<'a> {
    NilMap,
    ContainsNilMap(&'a Type),
    NoZero,
}

pub fn map_read_no_zero(
    value_ty: &Type,
    receiver: &str,
    cause: MapReadNoZeroCause<'_>,
    span: Span,
) -> LisetteDiagnostic {
    let (title, label, help) = match cause {
        MapReadNoZeroCause::NilMap => (
            "Nil map for missing key",
            format!("`{value_ty}` is nil when the key is missing"),
            format!(
                "Use `{receiver}.get(key)`. Bracket reads return a zero value when the key is \
                 missing, and the zero value of `{value_ty}` is a nil map, which panics on write, \
                 so this bracket read is disallowed"
            ),
        ),
        MapReadNoZeroCause::ContainsNilMap(leaf_ty) => (
            "Nil map for missing key",
            format!("`{value_ty}` contains `{leaf_ty}`, which is nil when the key is missing"),
            format!(
                "Use `{receiver}.get(key)`. Bracket reads return a zero value when the key is \
                 missing, and the zero value of `{value_ty}` contains a nil `{leaf_ty}`, which \
                 panics on write, so this bracket read is disallowed"
            ),
        ),
        MapReadNoZeroCause::NoZero if matches!(value_ty, Type::Parameter(_)) => (
            "No zero value for missing key",
            format!("`{value_ty}` is not guaranteed to have a zero value"),
            format!(
                "Add the bound `<{value_ty}: Zeroable>`, or use `{receiver}.get(key)`. \
                 Bracket reads can return a zero value when the key is missing, but the type \
                 parameter `{value_ty}` can be instantiated with a type that has no zero value, \
                 e.g. `Ref<T>`, so this bracket read is disallowed"
            ),
        ),
        MapReadNoZeroCause::NoZero => (
            "No zero value for missing key",
            format!("`{value_ty}` has no zero value"),
            format!(
                "Use `{receiver}.get(key)`. Bracket reads can return a zero value when the key \
                 is missing, but `{value_ty}` has no zero value, so this bracket read is \
                 disallowed"
            ),
        ),
    };
    LisetteDiagnostic::error(title)
        .with_infer_code("map_read_no_zero")
        .with_span_label(&span, label)
        .with_help(help)
}

pub fn unresolved_receiver_type(member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer receiver type")
        .with_infer_code("unresolved_receiver_type")
        .with_span_label(
            &span,
            format!(
                "cannot resolve `.{}` because the receiver type is unknown",
                member
            ),
        )
        .with_help(
            "Annotate the receiver's binding, e.g. `let x: SomeType = ...` or \
             `|param: SomeType| ...`.",
        )
}

pub fn member_not_found(
    ty: &Type,
    field: &str,
    span: Span,
    available_fields: Option<&[String]>,
    unwrap_hint: Option<UnwrapHint>,
    is_call_target: bool,
) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::error("Member not found")
        .with_infer_code("member_not_found")
        .with_span_label(&span, format!("no member `{}` on type `{}`", field, ty));

    if matches!(field, "unwrap" | "expect") && (ty.is_option() || ty.is_result() || ty.is_partial())
    {
        let help = if ty.is_option() {
            format!(
                "Use `?` to propagate, `match` to handle both cases (e.g. `match <expr> \
                 {{ Some(x) => x, None => ... }}`), `let else` for early exit, or \
                 `unwrap_or(default)` for a fallback. Lisette does not provide `{}()`.",
                field
            )
        } else if ty.is_result() {
            format!(
                "Use `?` to propagate, `match` to handle both cases (e.g. `match <expr> \
                 {{ Ok(x) => x, Err(e) => ... }}`), `let else` for early exit, or \
                 `unwrap_or(default)` for a fallback. Lisette does not provide `{}()`.",
                field
            )
        } else {
            format!(
                "Use `match` to handle all three cases (e.g. `match <expr> \
                 {{ Ok(x) => ..., Err(e) => ..., Both(x, e) => ... }}`) or `unwrap_or(default)` \
                 for a fallback. Lisette does not provide `{}()`, and the `?` operator is not \
                 supported on `Partial`.",
                field
            )
        };
        diagnostic = diagnostic.with_help(help);
        return diagnostic;
    }

    if let Some(hint) = unwrap_hint {
        let (access, action) = if is_call_target {
            (format!("{}(...)", field), format!("call `{}` on it", field))
        } else {
            (field.to_string(), format!("read `{}` from it", field))
        };
        let (wrapper_name, pattern) = match hint.wrapper {
            UnwrapWrapper::Option => (
                "Option",
                format!("match <expr> {{ Some(x) => x.{}, None => ... }}", access),
            ),
            UnwrapWrapper::Result => (
                "Result",
                format!("match <expr> {{ Ok(x) => x.{}, Err(e) => ... }}", access),
            ),
        };
        diagnostic = diagnostic.with_help(format!(
            "Unwrap the `{}` to extract the `{}` value, then {}, e.g. `{}`",
            wrapper_name, hint.inner_ty, action, pattern
        ));
        return diagnostic;
    }

    if let Some(help) = common_method_help(ty, field) {
        return diagnostic.with_help(help);
    }

    let suggestion = available_fields.and_then(|fields| find_similar_name(field, fields));

    if let Some(suggestion) = suggestion {
        let rendered = if is_call_target {
            format!("{}()", suggestion)
        } else {
            suggestion
        };
        diagnostic = diagnostic.with_help(format!("Did you mean `{}`?", rendered));
    } else {
        diagnostic = diagnostic.with_help("Ensure the field or method is defined on this type");
    }

    diagnostic
}

fn common_method_help(ty: &Type, field: &str) -> Option<String> {
    let help = if ty.is_map() {
        match field {
            "keys" | "values" => {
                let go_fn = if field == "keys" { "Keys" } else { "Values" };
                format!(
                    "Use `maps.{go_fn}(m)` from `import \"go:maps\"`, which returns an iterator. \
                     Wrap it in `slices.Collect(...)` or `slices.Sorted(...)` for a `Slice`"
                )
            }
            "insert" | "set" | "put" => {
                "Assign through an index, e.g. `m[key] = value`".to_string()
            }
            "remove" => {
                "Use `delete`, e.g. `m.delete(key)`. To read the value first, use `m.get(key)`"
                    .to_string()
            }
            "contains_key" | "contains" | "has" | "has_key" => {
                "Use `get`, which returns an `Option`, e.g. `m.get(key).is_some()`".to_string()
            }
            _ => return None,
        }
    } else if ty.is_slice() {
        match field {
            "push" | "push_back" => {
                "Use `append`, which returns the extended slice, e.g. `items = items.append(x)`"
                    .to_string()
            }
            "sort" | "sort_unstable" if has_ordered_elements(ty) => {
                "Use `slices.Sort(items)` from `import \"go:slices\"`, which sorts the slice in place"
                    .to_string()
            }
            "sort" | "sort_unstable" | "sort_by" | "sort_unstable_by" => {
                "Use `slices.SortFunc(items, |a, b| ...)` from `import \"go:slices\"`, which sorts \
                 the slice in place"
                    .to_string()
            }
            "iter" | "into_iter" | "iter_mut" => format!(
                "`Slice` methods such as `map`, `filter` and `fold` work on the slice directly. \
                 Remove `.{field}()`, or loop with `for x in items`"
            ),
            "first" => "Use `get`, which returns an `Option`, e.g. `items.get(0)`".to_string(),
            "last" => "Use `get`, which returns an `Option`, e.g. `items.get(items.length() - 1)`"
                .to_string(),
            _ => return None,
        }
    } else if ty.is_string() {
        match field {
            "trim" => "Use `strings.TrimSpace(s)` from `import \"go:strings\"`".to_string(),
            "to_string" => "The value is already a `string`. Remove `.to_string()`".to_string(),
            "chars" => "Use `runes()`, which returns a `Slice<rune>`".to_string(),
            _ => return None,
        }
    } else {
        return None;
    };
    Some(help)
}

fn has_ordered_elements(slice: &Type) -> bool {
    slice
        .get_type_params()
        .and_then(|params| params.first())
        .and_then(Type::as_simple)
        .is_some_and(|kind| kind.is_ordered() || kind == SimpleKind::String)
}

pub fn ambiguous_selector(
    ty: &Type,
    member: &str,
    sources: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let from = sources.join("` and `");
    LisetteDiagnostic::error("Ambiguous member")
        .with_infer_code("ambiguous_selector")
        .with_span_label(
            &span,
            format!("`{}` is promoted from more than one embed", member),
        )
        .with_help(format!(
            "Reach `{}` through the embedded field that declares the one you want. \
             `{}` is promoted into `{}` from `{}`, so the selection is ambiguous.",
            member, member, ty, from
        ))
}

#[derive(Debug, Clone, Copy)]
pub enum UnwrapWrapper {
    Option,
    Result,
}

#[derive(Debug, Clone)]
pub struct UnwrapHint {
    pub wrapper: UnwrapWrapper,
    pub inner_ty: Type,
}

pub fn not_numeric(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("expected `int` or `float`, found `{}`", ty))
        .with_help("The negation operator `-` can only be used with `int` or `float`")
}

pub fn not_integer(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("expected integer type, found `{}`", ty))
        .with_help("The bitwise complement operator `^` can only be used with integer types")
}

pub fn not_numeric_for_binary(
    operator: &BinaryOperator,
    ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("expected `int` or `float`, found `{}`", ty))
        .with_help(format!(
            "The `{}` operator can only be used with `int` or `float`",
            operator
        ))
}

pub fn not_integer_for_binary(
    operator: &BinaryOperator,
    ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("expected integer type, found `{}`", ty))
        .with_help(format!(
            "The `{}` operator can only be used with integer types",
            operator
        ))
}

pub fn binary_operator_type_mismatch(
    operator: &BinaryOperator,
    left_ty: &Type,
    right_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    let (left_name, right_name) = Type::stringify_pair(left_ty, right_ty);
    let label_msg = format!(
        "cannot {} `{}` and `{}`",
        operator_verb(operator),
        left_name,
        right_name
    );

    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, label_msg)
        .with_help(format!(
            "The `{}` operator {}",
            operator,
            operator_help(operator)
        ))
}

pub fn not_orderable(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("expected orderable, found `{}`", ty))
        .with_help("Use comparison operators only with numeric or string types")
}

pub fn param_needs_ordered_bound(param: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("expected orderable, found `{}`", param))
        .with_help(format!(
            "Add the bound where `{param}` is declared: `<{param}: Ordered>`. \
             `{param}` is an unconstrained type parameter"
        ))
}

pub fn not_comparable(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("`{}` cannot be compared with `==`", ty))
        .with_help(format!(
            "The `==` and `!=` operators cannot be used on {reason} because they are not comparable in Go"
        ))
}

pub fn not_comparable_use_equals(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("`{}` cannot be compared with `==`", ty))
        .with_help(format!("Use `.equals()` to compare {reason}"))
}

pub fn not_comparable_no_equals(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("`{}` cannot be compared with `==`", ty))
        .with_help(format!(
            "`.equals()` will not help either, because {reason} cannot be compared"
        ))
}

pub fn not_comparable_interface(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("`{}` cannot be compared with `==`", ty))
        .with_help(
            "Compare the concrete values. An interface value's comparability depends on its \
             runtime type, so `==` and `!=` are not allowed here",
        )
}

pub fn not_equatable(ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .with_infer_code("not_equatable")
        .with_span_label(&span, "cannot be compared")
        .with_help(format!(
            "`{ty}` cannot be compared because {reason} cannot be compared"
        ))
}

/// `<T: Comparable>` for one parameter, `<A: Comparable, B: Comparable>` for several.
fn comparable_bound_list(parameters: &[String]) -> String {
    let bounds = parameters
        .iter()
        .map(|parameter| format!("{parameter}: Comparable"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("<{bounds}>")
}

fn declared_where(parameters: &[String]) -> String {
    match parameters {
        [one] => format!("where `{one}` is declared"),
        _ => "where they are declared".to_string(),
    }
}

pub fn param_needs_comparable_bound(
    ty: &Type,
    parameters: &[String],
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing comparable bound")
        .with_infer_code("param_needs_comparable_bound")
        .with_span_label(&span, format!("`{ty}` cannot be compared with `==`"))
        .with_help(format!(
            "Add the bound {}: `{}`",
            declared_where(parameters),
            comparable_bound_list(parameters)
        ))
}

pub fn param_needs_comparable_bound_for_equals(
    ty: &Type,
    parameters: &[String],
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing comparable bound")
        .with_infer_code("param_needs_comparable_bound")
        .with_span_label(&span, format!("`{ty}` cannot be compared"))
        .with_help(format!(
            "Add the bound {}: `{}`",
            declared_where(parameters),
            comparable_bound_list(parameters)
        ))
}

pub fn param_needs_comparable_bound_then_equals(
    ty: &Type,
    parameters: &[String],
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing comparable bound")
        .with_infer_code("param_needs_comparable_bound")
        .with_span_label(&span, format!("`{ty}` cannot be compared with `==`"))
        .with_help(format!(
            "Add the bound {}: `{}`, then use `.equals()`",
            declared_where(parameters),
            comparable_bound_list(parameters)
        ))
}

pub fn not_comparable_value_use_equals(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("`{ty}` cannot be compared with `==`"))
        .with_help(format!("Use `.equals()` to compare `{ty}`"))
}

pub fn not_comparable_derive_equality(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid comparison")
        .with_infer_code("type_mismatch")
        .with_span_label(&span, format!("`{ty}` cannot be compared with `==`"))
        .with_help(format!(
            "Mark `{ty}` with `#[equality]` to compare it with `.equals()`"
        ))
}

pub fn type_outside_constraint(
    argument: &str,
    argument_is_parameter: bool,
    parameter: &str,
    function: &str,
    terms: &str,
    span: Span,
) -> LisetteDiagnostic {
    let label = if argument_is_parameter {
        format!("`{argument}` can be a type that `{function}` does not accept for `{parameter}`")
    } else {
        format!("`{function}` does not accept `{argument}` for `{parameter}`")
    };
    LisetteDiagnostic::error("Type not in Go constraint")
        .with_infer_code("type_outside_constraint")
        .with_span_label(&span, label)
        .with_help(format!(
            "Pass one of these types for `{parameter}`: {terms}. A `~` type also accepts a named \
             type whose underlying type it is"
        ))
}

pub fn not_orderable_bound(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Bound not satisfied")
        .with_infer_code("not_orderable_bound")
        .with_span_label(&span, "does not satisfy `cmp.Ordered`")
        .with_help(
            "Relax the bound or pass an orderable argument. The type parameter must be \
             `cmp.Ordered` but the argument is not orderable",
        )
}

pub struct EquatableFieldHint<'a> {
    pub type_name: &'a str,
    pub param_name: &'a str,
}

pub fn not_comparable_bound(
    reason: &str,
    hint: Option<EquatableFieldHint<'_>>,
    span: Span,
) -> LisetteDiagnostic {
    let help = match hint {
        Some(EquatableFieldHint {
            type_name,
            param_name,
        }) => format!(
            "Declare `{param_name}`'s bound as an interface holding \
             `fn equals(other: {param_name}) -> bool`, because `{type_name}` already has its own \
             `equals`. `Comparable` requires `==`, and {reason} cannot be compared with `==` in Go"
        ),
        None => format!(
            "If you own this bound, relax it, or accept the comparison as an explicit argument \
             instead. `Comparable` requires `==`, and {reason} cannot be compared with `==` in Go"
        ),
    };
    LisetteDiagnostic::error("Bound not satisfied")
        .with_infer_code("not_comparable_bound")
        .with_span_label(&span, "does not satisfy `Comparable`")
        .with_help(help)
}

pub fn bound_only_in_value_position(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{}` is a bound, not a value type", name))
        .with_infer_code("bound_only_in_value_position")
        .with_span_label(&span, "not allowed here")
        .with_help(format!(
            "Use `{}` only as a bound to constrain a generic parameter, e.g. `fn f<T: {}>(x: T)`",
            name, name
        ))
}

pub fn missing_bound_on_param(
    param_name: &str,
    required_bound: &str,
    span: Span,
) -> LisetteDiagnostic {
    let short = required_bound.rsplit('.').next().unwrap_or(required_bound);
    LisetteDiagnostic::error("Missing bound on type parameter")
        .with_infer_code("missing_bound_on_param")
        .with_span_label(&span, format!("does not satisfy `{}`", short))
        .with_help(format!(
            "Add this bound to the enclosing function: `<{}: {}>`. \
             The parameter must be `{}` but the argument is unbounded",
            param_name, required_bound, required_bound
        ))
}

pub fn missing_transitive_bound(
    param_name: &str,
    required_bound: &str,
    referenced_type: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing bound on type parameter")
        .with_infer_code("missing_transitive_bound")
        .with_span_label(&span, format!("must satisfy `{required_bound}`"))
        .with_help(format!(
            "Add the bound: `{}: {}`. `{}` requires its type argument to satisfy `{}`",
            param_name, required_bound, referenced_type, required_bound
        ))
}

pub fn division_by_zero(span: Span, ieee: bool) -> LisetteDiagnostic {
    let help = if ieee {
        "This operation evaluates to `+Inf`, `-Inf`, or `NaN` at runtime, which is almost never intended"
    } else {
        "This operation will panic at runtime"
    };
    LisetteDiagnostic::error("Division by zero")
        .with_infer_code("division_by_zero")
        .with_span_label(&span, "cannot divide by zero")
        .with_help(help)
}

pub fn incompatible_named_types(underlying_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("incompatible_named_types")
        .with_span_label(&span, "cannot compute")
        .with_help(format!(
            "Convert one to the other's type, or convert both to `{}`",
            underlying_ty
        ))
}

pub fn named_primitive_needs_cast(
    primitive_ty: &Type,
    named_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(
            &span,
            format!("cannot compute `{}` with `{}`", primitive_ty, named_ty),
        )
        .with_help(format!("Convert with `as`, e.g. `value as {}`", named_ty))
}

pub fn invalid_division_order(
    operator: &BinaryOperator,
    left_ty: &Type,
    right_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    let (op_symbol, help_msg) = match operator {
        BinaryOperator::Division => (
            "/",
            format!(
                "To divide by `{}`, the dividend (left operand) must also be `{}`",
                right_ty, right_ty
            ),
        ),
        BinaryOperator::Remainder => (
            "%",
            format!(
                "To take the remainder by `{}`, the dividend (left operand) must also be `{}`",
                right_ty, right_ty
            ),
        ),
        _ => unreachable!(),
    };

    LisetteDiagnostic::error("Invalid operation")
        .with_infer_code("invalid_division_order")
        .with_span_label(
            &span,
            format!("cannot compute `{}` {} `{}`", left_ty, op_symbol, right_ty),
        )
        .with_help(help_msg)
}

pub fn branch_type_mismatch(
    branch_ty: &Type,
    branch_span: Span,
    result_ty: &Type,
) -> LisetteDiagnostic {
    let (branch_name, result_name) = Type::stringify_pair(branch_ty, result_ty);

    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(
            &branch_span,
            format!(
                "this branch produces `{}`, not `{}`",
                branch_name, result_name
            ),
        )
        .with_help("All branches must produce the same type when used as a value")
}

pub fn let_else_must_diverge(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `else` block")
        .with_infer_code("let_else_must_diverge")
        .with_span_primary_label(&span, "this branch does not diverge")
        .with_help("Add `return`, `break`, `continue`, or a diverging call in the `else` block")
}

pub fn return_outside_function(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` outside function")
        .with_infer_code("return_outside_function")
        .with_span_label(&span, "`return` outside function")
        .with_help("Use `return` only inside a function body")
}

pub fn disallowed_mut_use(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `mut`")
        .with_infer_code("mut_not_allowed")
        .with_span_label(&span, "not allowed here")
        .with_help("`mut` is not allowed with destructuring patterns")
}

pub fn cannot_match_on_functions(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid pattern")
        .with_infer_code("invalid_pattern")
        .with_span_label(&span, "cannot pattern match on functions")
        .with_help("Functions cannot be compared for equality")
}

pub fn cannot_match_on_unknown(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot match on Unknown")
        .with_infer_code("cannot_match_on_unknown")
        .with_span_label(&span, "is type `Unknown`")
        .with_help("Use `assert_type` to narrow this value into a concrete type before matching, e.g. `let value = assert_type<MyType>(x)?`")
}

pub fn cannot_match_on_unconstrained_type(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferred type")
        .with_infer_code("cannot_match_on_unconstrained_type")
        .with_span_label(&span, "type cannot be inferred at this point")
        .with_help("Add a type annotation on the value before matching on it")
}

pub fn duplicate_binding_in_pattern(
    name: &str,
    first_span: Span,
    second_span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate binding")
        .with_infer_code("duplicate_binding_in_pattern")
        .with_span_label(&first_span, format!("first use of `{}`", name))
        .with_span_label(&second_span, "used again")
        .with_help("Remove the duplicate binding")
}

pub fn literal_pattern_in_binding(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern might not match")
        .with_infer_code("literal_in_binding")
        .with_span_label(&span, "value might not equal this literal")
        .with_help("Use `match` or `if` to compare values")
}

pub fn as_binding_in_irrefutable_context(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `as` binding")
        .with_infer_code("as_binding_in_irrefutable_context")
        .with_span_label(&span, "`as` is disallowed here")
        .with_help("Use `as` only in `match`, `if let`, and `while let`")
}

pub fn select_some_as_binding_not_supported(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot alias `Some(...)` in select")
        .with_infer_code("select_some_as_not_supported")
        .with_span_label(&span, "`as` cannot be placed around `Some(...)`")
        .with_help(
            "Place `as` inside `Some(...)` to bind the received value: `Some(value as alias)`",
        )
}

pub fn redundant_as_identifier(inner: &str, alias: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Redundant `as` binding")
        .with_infer_code("redundant_as_binding")
        .with_span_label(&span, format!("`{}` already binds this value", inner))
        .with_help(format!(
            "Use `{}` directly, or rename `{}` to `{}`",
            alias, inner, alias
        ))
}

pub fn redundant_as_wildcard(alias: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Redundant `as` binding")
        .with_infer_code("redundant_as_binding")
        .with_span_label(&span, "`_` binds nothing")
        .with_help(format!("Replace `_ as {}` with just `{}`", alias, alias))
}

pub fn redundant_as_literal(literal: &str, alias: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Redundant `as` binding")
        .with_infer_code("redundant_as_binding")
        .with_span_label(&span, format!("`{}` is always `{}`", alias, literal))
        .with_help(format!(
            "Replace `{} as {}` with just `{}`",
            literal, alias, literal
        ))
}

pub fn or_pattern_in_irrefutable_context(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid or-pattern")
        .with_infer_code("or_pattern_in_irrefutable")
        .with_span_label(&span, "or-patterns are not allowed here")
        .with_help(
            "Use a `match` expression. Or-patterns can only be used in `match`, `if let`, \
             `while let`, and `let ... else`",
        )
}

pub fn or_pattern_binding_mismatch(
    span: Span,
    missing_in_later: &[&str],
    missing_in_first: &[&str],
) -> LisetteDiagnostic {
    let missing = if !missing_in_later.is_empty() {
        missing_in_later.join(", ")
    } else {
        missing_in_first.join(", ")
    };

    LisetteDiagnostic::error("Invalid or-pattern")
        .with_infer_code("or_pattern_binding_mismatch")
        .with_span_label(&span, "only bound here")
        .with_help(format!(
            "Use a wildcard `_` instead of a binding, or ensure all alternatives bind the same variable. Variable {} is not bound in all alternatives",
            missing
        ))
}

pub fn or_pattern_type_mismatch(span: Span, first_ty: &str, alt_ty: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid or-pattern")
        .with_infer_code("or_pattern_type_mismatch")
        .with_expected_found_label(&span, first_ty, alt_ty)
        .with_help(
            "Use a wildcard `_` instead of a binding, or use separate match arms for each variant",
        )
}

pub fn unknown_iterable_type(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .with_infer_code("type_not_inferred")
        .with_span_label(&span, "cannot be inferred")
        .with_help("Add a type annotation to the iterable expression")
}

pub fn not_iterable(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not iterable")
        .with_infer_code("not_iterable")
        .with_span_label(&span, format!("`{}` is not iterable", ty))
        .with_help("Use `Slice`, `Array`, `Map`, `Range`, `Channel`, or `string`")
}

pub fn tuple_literal_required_in_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid loop pattern")
        .with_infer_code("invalid_pattern")
        .with_span_label(&span, "tuple literal required here")
        .with_help(
            "Use a `(key, value)` destructuring pattern for map, enumerated, or paired-iterator iteration",
        )
}

pub fn propagate_on_partial(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use `?` on `Partial`")
        .with_infer_code("propagate_on_partial")
        .with_span_label(&span, "`Partial` requires explicit `match`")
        .with_help(
            "Use `match` to handle `Ok`, `Err`, and `Both` explicitly. \
             The `?` operator is incompatible with `Partial` because it has \
             three variants.",
        )
}

pub fn try_requires_result_or_option(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("try_requires_result_or_option")
        .with_span_label(&span, "expects `Result` or `Option`")
        .with_help("Use the `?` operator only on `Result` or `Option`")
}

pub fn try_outside_function(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` outside function")
        .with_infer_code("try_outside_function")
        .with_span_label(&span, "`?` outside function")
        .with_help("Use `?` only inside a function that returns `Result` or `Option`")
}

pub fn try_return_type_mismatch(expected: &str, actual_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("try_return_type_mismatch")
        .with_span_label(
            &span,
            format!(
                "expects `{}`, but function returns `{}`",
                expected, actual_ty
            ),
        )
        .with_help(format!(
            "Change the function return type to `{}` or remove the `?` operator",
            expected
        ))
}

pub fn try_block_empty(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty `try` block")
        .with_infer_code("try_block_empty")
        .with_span_label(&span, "no expressions to propagate from")
        .with_help("Ensure the `try` block contains at least one expression")
}

pub fn try_block_no_question_mark(try_keyword_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Useless `try` block")
        .with_infer_code("try_block_no_question_mark")
        .with_span_label(&try_keyword_span, "no `?` operator found")
        .with_help("A `try` block must contain at least one `?` for propagation")
}

pub fn mixed_carriers_in_try_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Mixed `try` block")
        .with_infer_code("try_block_mixed_carriers")
        .with_span_label(&span, "mixing `Option` and `Result`")
        .with_help(
            "A `try` block must use either all `Option` operations or all `Result` operations",
        )
}

pub fn break_outside_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` outside loop")
        .with_infer_code("break_outside_loop")
        .with_span_label(&span, "not inside a loop")
        .with_help("`break` can only be used inside `loop`, `for`, or `while`")
}

pub fn continue_outside_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` outside loop")
        .with_infer_code("continue_outside_loop")
        .with_span_label(&span, "not inside a loop")
        .with_help("`continue` can only be used inside `loop`, `for`, or `while`")
}

pub fn nested_function(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Nested function declaration")
        .with_infer_code("nested_function")
        .with_span_label(&span, "functions can only be declared at top level")
        .with_help("Use a lambda instead: `|x| x + 1` or `|x| { ... }`")
}

pub fn return_in_try_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` in `try` block")
        .with_infer_code("try_block_return")
        .with_span_label(&span, "not inside a function")
        .with_help(
            "Use `return` inside a function, or use `Err(...)?` to exit the `try` block early",
        )
}

pub fn break_in_try_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` in `try` block")
        .with_infer_code("try_block_break")
        .with_span_label(&span, "not inside a loop")
        .with_help("Use `break` inside a loop, or use `Err(...)?` to exit the `try` block early")
}

pub fn continue_in_try_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` in `try` block")
        .with_infer_code("try_block_continue")
        .with_span_label(&span, "not inside a loop")
        .with_help("Use `continue` inside a loop, or use `Err(...)?` to exit the `try` block early")
}

pub fn defer_in_try_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`defer` in `try` block")
        .with_infer_code("try_block_defer")
        .with_span_label(&span, "not inside a function")
        .with_help("Move the `defer` outside the `try` block, so it runs when the function returns")
}

pub fn recover_block_empty(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Empty `recover` block")
        .with_infer_code("recover_block_empty")
        .with_span_label(&span, "no expressions that could panic")
        .with_help("Ensure the `recover` block contains at least one expression that may panic")
}

pub fn recover_cannot_use_question_mark(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` in `recover` block")
        .with_infer_code("recover_cannot_use_question_mark")
        .with_span_label(&span, "cannot propagate to `recover` block")
        .with_help(
            "Use a `try` block inside the `recover` block, or handle the `Result` explicitly",
        )
}

pub fn return_in_recover_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` in `recover` block")
        .with_infer_code("recover_block_return")
        .with_span_label(&span, "not allowed inside `recover` block")
        .with_help("Remove the `return`, or move it inside a nested function")
}

pub fn break_in_recover_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` in `recover` block")
        .with_infer_code("recover_block_break")
        .with_span_label(&span, "not allowed inside `recover` block")
        .with_help("Remove the `break`, or move it inside a loop within the `recover` block")
}

pub fn continue_in_recover_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` in `recover` block")
        .with_infer_code("recover_block_continue")
        .with_span_label(&span, "not allowed inside `recover` block")
        .with_help("Remove the `continue`, or move it inside a loop within the `recover` block")
}

pub fn defer_in_recover_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`defer` in `recover` block")
        .with_infer_code("recover_block_defer")
        .with_span_label(&span, "not inside a function")
        .with_help(
            "Move the `defer` outside the `recover` block, so it runs when the function returns",
        )
}

pub fn expected_channel_receive(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Expected channel receive")
        .with_infer_code("expected_channel_receive")
        .with_span_label(&span, format!("`{}` is not a channel receive", ty))
        .with_help("Use `ch.receive()` to receive from a channel in select")
}

pub fn empty_select(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty select")
        .with_infer_code("empty_select")
        .with_span_label(&span, "select has no arms")
        .with_help(
            "Add at least one channel operation arm, e.g. `select { ch.receive() => v { ... } }`",
        )
}

pub fn expected_channel_send(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Expected channel operation")
        .with_infer_code("expected_channel_send")
        .with_span_label(&span, "not a channel operation")
        .with_help("Use `ch.send(value)` or `ch.receive()` in select arms")
}

pub fn bare_identifier_in_select_receive(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select case")
        .with_infer_code("bare_identifier_in_select_receive")
        .with_span_label(&span, "expected destructuring")
        .with_help("`ch.receive()` returns an `Option`, so use `let Some(v) = ch.receive()` to bind the value")
}

pub fn none_pattern_in_select_receive(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select case")
        .with_infer_code("none_pattern_in_select_receive")
        .with_span_label(&span, "expected match")
        .with_help(
            "To detect channel close, use `match ch.receive() { Some(v) => ..., None => ... }`",
        )
}

pub fn select_match_missing_arms(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_missing_arms")
        .with_span_label(&span, "missing `Some` and `None` arms")
        .with_help("Add a `Some(v) => ...` arm to handle received values and a `None => ...` arm to handle channel close, or simplify to `let Some(v) = ch.receive() => ...`")
}

pub fn select_match_missing_some_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_missing_some_arm")
        .with_span_label(&span, "missing `Some` arm")
        .with_help("Add a `Some(v) => ...` arm to handle received values. `None` only handles channel close")
}

pub fn select_match_missing_none_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_missing_none_arm")
        .with_span_label(&span, "missing `None` arm")
        .with_help("Add a `None => ...` arm to handle channel close, or simplify to `let Some(v) = ch.receive() => ...`. Matching on `ch.receive()` requires handling channel close")
}

pub fn select_match_duplicate_some_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_duplicate_some_arm")
        .with_span_label(&span, "duplicate")
        .with_help(
            "Remove the duplicate `Some` arm. If you need to, use a `match` inside the arm body",
        )
}

pub fn select_match_duplicate_none_arm(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_duplicate_none_arm")
        .with_span_label(&span, "duplicate")
        .with_help(
            "Remove the duplicate `None` arm. If you need to, use a `match` inside the arm body",
        )
}

pub fn select_match_guard_not_allowed(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_guard_not_allowed")
        .with_span_label(&span, "not supported")
        .with_help("Move the condition inside the arm body: `Some(v) => { if condition { ... } }`. Match arms inside `select` do not support guards")
}

pub fn select_match_invalid_pattern(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select match")
        .with_infer_code("select_match_invalid_pattern")
        .with_span_label(&span, "unsupported pattern")
        .with_help("Select match arms support only `Some(...)` and `None` patterns")
}

pub fn select_receive_refutable_pattern(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern in select receive might not match")
        .with_infer_code("select_receive_refutable_pattern")
        .with_span_label(&span, "may not match all received values")
        .with_help(
            "Use a regular `match` inside the arm body to filter values. \
             Select receive requires a binding that always matches, e.g. `Some(v)` or `Some(_)`",
        )
}

pub fn multiple_select_receives(first_span: Span, second_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select")
        .with_infer_code("multiple_select_receives")
        .with_span_label(&first_span, "first receive arm")
        .with_span_label(&second_span, "second receive arm")
        .with_help("Use `match ch.receive() { Some(v) => ..., None => ... }` to handle closes explicitly. Multiple shorthand receive arms can lead to unexpected behavior when a channel closes")
}

pub fn duplicate_map_keys(first_span: Span, duplicate_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate map key")
        .with_infer_code("duplicate_map_keys")
        .with_span_label(&first_span, "key for first entry")
        .with_span_label(&duplicate_span, "overwrites first")
        .with_help("Remove one of the two entries. `Map.from` keeps the last entry for a key, so the earlier entry never reaches the map")
}

pub fn duplicate_select_default(first_span: Span, second_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid select")
        .with_infer_code("duplicate_select_default")
        .with_span_label(&first_span, "first default arm")
        .with_span_label(&second_span, "duplicate default arm")
        .with_help(
            "Remove the duplicate. A select block can have at most one default arm (`_ => ...`).",
        )
}

pub fn non_exhaustive_select_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Non-exhaustive select expression")
        .with_infer_code("non_exhaustive_select_expression")
        .with_span_label(&span, "may not produce a value")
        .with_help(
            "To wait for a value, use a `match` receive arm with a `None` case: `match ch.receive() { Some(v) => v, None => ... }`. A default arm `_ => ...` makes the `select` non-blocking",
        )
}

pub fn type_must_be_known(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .with_infer_code("type_not_inferred")
        .with_span_label(&span, "cannot be inferred")
        .with_help("Add a type annotation to help the compiler infer the type")
}

pub fn closure_not_inferred(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .with_infer_code("type_not_inferred")
        .with_span_label(&span, "cannot be inferred")
        .with_help("Nothing gives the types of this closure. Add a type to each parameter, for example `|x: int, y: int| x * y`, or call the closure")
}

pub fn uninferred_binding(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferrable type")
        .with_infer_code("type_not_inferred")
        .with_span_label(&span, "cannot be inferred")
        .with_help(format!(
            "Add a type annotation. For example: `let {}: Slice<int> = ...`",
            name
        ))
}

pub fn unconstrained_type_param(
    param_name: &str,
    example: &str,
    in_signature: bool,
    span: Span,
) -> LisetteDiagnostic {
    let (label, help) = if in_signature {
        (
            format!("nothing here determines `{param_name}`"),
            format!("Supply the type argument explicitly: `{example}`"),
        )
    } else {
        (
            format!("`{param_name}` is not used in a parameter or return type"),
            format!(
                "Use `{param_name}` in a parameter or return type, or supply it explicitly: \
                 `{example}`. `{param_name}` can never be inferred from a call"
            ),
        )
    };
    LisetteDiagnostic::error("Unconstrained type parameter")
        .with_infer_code("unconstrained_type_param")
        .with_span_label(&span, label)
        .with_help(help)
}

pub fn growing_declaration_type_argument(
    parameter_name: &str,
    type_argument: &Type,
    target_type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Infinitely growing type dependency")
        .with_infer_code("instantiation_cycle")
        .with_span_label(&span, format!("`{parameter_name}` occurs inside `{type_argument}` in this recursive type dependency"))
        .with_help(format!("Break the recursive type dependency or keep its type arguments unchanged. It requires `{target_type_name}` at ever-larger type arguments"))
}

pub fn growing_call_type_argument(
    parameter_name: &str,
    type_argument: &Type,
    target_function_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Growing type argument")
        .with_infer_code("instantiation_cycle")
        .with_span_label(
            &span,
            format!(
                "`{}` becomes `{}` in this recursive call",
                parameter_name, type_argument
            ),
        )
        .with_help(format!(
            "Keep type arguments fixed across recursive calls. Each recursive call would need a new version of `{}` at a larger type, so compilation would never finish",
            target_function_name
        ))
}

pub fn slice_index_type_mismatch(index_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("slice_index_type_mismatch")
        .with_span_label(&span, format!("expected `int`, found `{}`", index_ty))
        .with_help(
            "Use an integer to index into a `Slice`. For key-value lookup, use a `Map<K, V>`",
        )
}

pub fn not_indexable(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not indexable")
        .with_infer_code("not_indexable")
        .with_span_label(
            &span,
            format!("expected `Array`, `Slice`, or `Map`, found `{}`", ty),
        )
        .with_help("Only `Array`, `Slice`, and `Map` can be indexed into")
}

pub fn string_not_indexable(span: Span, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot index into `string`")
        .with_infer_code("string_not_indexable")
        .with_span_label(&span, "not indexable")
        .with_help(format!(
            "Use `{receiver}.rune_at(i)` to get a `rune`, or `{receiver}.byte_at(i)` to get a `byte`"
        ))
}

pub fn string_not_sliceable(span: Span, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot slice into `string`")
        .with_infer_code("string_not_sliceable")
        .with_span_label(&span, "not sliceable")
        .with_help(format!(
            "Use `{receiver}.substring(a..b)` for a rune-indexed substring, or `{receiver}.bytes()[a..b]` for a range of bytes"
        ))
}

pub fn string_not_iterable(span: Span, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot iterate over `string`")
        .with_infer_code("string_not_iterable")
        .with_span_label(&span, "not iterable")
        .with_help(format!(
            "Use `for r in {receiver}.runes()` for code points, or `for b in {receiver}.bytes()` for bytes"
        ))
}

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
        .with_parse_code("colon_in_subscript")
        .with_span_label(&span, label)
        .with_help(help)
}

pub fn test_function_not_callable(span: Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is a test, not a callable function"))
        .with_infer_code("test_function_not_callable")
        .with_span_label(&span, "a `#[test]` function cannot be called or used as a value")
        .with_help(
            "Move shared logic into a separate function. A `#[test]` function is an entry point run by `lis test`",
        )
}

pub fn assert_without_test_context(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`assert` outside a test")
        .with_infer_code("assert_without_test_context")
        .with_span_label(&span, "no test context is in scope here")
        .with_help(
            "`assert` is only valid inside a `#[test]` function or a function that takes a `t: TestContext` parameter",
        )
}

pub fn not_callable(
    ty: &Type,
    names_type: bool,
    arg_name: Option<&str>,
    has_underlying_type: bool,
    span: Span,
) -> LisetteDiagnostic {
    let type_name = ty.display_name().map(|name| name.to_string());
    let is_cast_target = has_underlying_type || ty.as_simple().is_some();

    let help = if names_type && is_cast_target {
        let subject = arg_name.unwrap_or("value");
        format!(
            "Use `{} as {}` to convert between types",
            subject,
            type_name.unwrap_or_default()
        )
    } else {
        "Only functions can be called with `()`".to_string()
    };

    let label = if names_type {
        format!("`{}` is a type", ty)
    } else {
        format!("expected function, found `{}`", ty)
    };

    LisetteDiagnostic::error("Not callable")
        .with_infer_code("not_callable")
        .with_span_label(&span, label)
        .with_help(help)
}

pub fn type_conversion_arity(
    type_name: &str,
    actual_count: usize,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Wrong argument count")
        .with_infer_code("type_conversion_arity")
        .with_span_label(
            &span,
            format!("expected 1 argument, found {}", actual_count),
        )
        .with_help(format!(
            "Type conversion `{}(value)` takes exactly one argument, the value to convert",
            type_name
        ))
}

#[derive(Debug, Clone)]
pub struct InterfaceViolation {
    pub interface_name: String,
    pub parent_of: Option<String>,
    pub methods: Vec<InterfaceMethodViolation>,
}

#[derive(Debug, Clone)]
pub enum InterfaceMethodViolation {
    Missing(MissingMethod),
    Incompatible {
        name: String,
        expected: Type,
        actual: Type,
        impl_span: Option<Span>,
        through_type_parameter: bool,
    },
}

#[derive(Debug, Clone)]
pub struct MissingMethod {
    pub name: String,
    pub signature: Type,
    /// A private method that would satisfy this requirement if it were `pub`.
    pub private_candidate: Option<String>,
    pub private_to_package: Option<String>,
}

pub fn sealed_interface_not_satisfiable(
    interface_name: &str,
    type_name: &str,
    is_go_type: bool,
    span: Span,
) -> LisetteDiagnostic {
    let help = if is_go_type {
        format!(
            "`{type_name}` is a Go type, but Lisette cannot match its Go signatures to the method \
             of `{interface_name}` that only Go code in its own module can declare. If Go accepts \
             `{type_name}` here, Lisette does not support that pairing yet."
        )
    } else {
        format!(
            "Satisfy `{interface_name}` by embedding it, or by embedding a Go type that implements \
             it. `{interface_name}` has a method that only Go code in its own module can declare."
        )
    };
    LisetteDiagnostic::error(format!(
        "`{type_name}` cannot implement the sealed interface `{interface_name}`"
    ))
    .with_infer_code("sealed_interface")
    .with_span_label(
        &span,
        format!("`{interface_name}` is sealed and cannot be implemented here"),
    )
    .with_help(help)
}

struct LabelledMethod<'a> {
    interface: &'a str,
    name: &'a str,
    span: Span,
    expected: &'a Type,
    actual: &'a Type,
}

fn labelled_methods<'a>(
    violations: &'a [InterfaceViolation],
    file_id: u32,
) -> Option<Vec<LabelledMethod<'a>>> {
    let mut methods = Vec::new();
    for violation in violations {
        for method in &violation.methods {
            let InterfaceMethodViolation::Incompatible {
                name,
                expected,
                actual,
                impl_span,
                ..
            } = method
            else {
                return None;
            };
            let span = (*impl_span)?;
            if span.file_id != file_id {
                return None;
            }
            methods.push(LabelledMethod {
                interface: &violation.interface_name,
                name,
                span,
                expected,
                actual,
            });
        }
    }
    (!methods.is_empty() && methods.len() <= 2).then_some(methods)
}

fn ordinal(index: usize) -> String {
    match index {
        0 => "first".to_string(),
        1 => "second".to_string(),
        2 => "third".to_string(),
        3 => "fourth".to_string(),
        4 => "fifth".to_string(),
        other => format!("{}th", other + 1),
    }
}

fn count_word(count: usize) -> String {
    match count {
        1 => "One".to_string(),
        2 => "Two".to_string(),
        3 => "Three".to_string(),
        4 => "Four".to_string(),
        5 => "Five".to_string(),
        6 => "Six".to_string(),
        7 => "Seven".to_string(),
        8 => "Eight".to_string(),
        9 => "Nine".to_string(),
        other => other.to_string(),
    }
}

fn change_sentence(method: &LabelledMethod<'_>) -> String {
    let (Type::Function(expected), Type::Function(actual)) = (method.expected, method.actual)
    else {
        return format!("Change `{}` to `{}`", method.name, method.expected);
    };

    if expected.params.len() != actual.params.len() {
        let plural = if expected.params.len() == 1 { "" } else { "s" };
        return format!(
            "`{}` requires `{}` to take {} parameter{}, not {}",
            method.interface,
            method.name,
            expected.params.len(),
            plural,
            actual.params.len()
        );
    }

    let diverged: Vec<usize> = expected
        .params
        .iter()
        .zip(&actual.params)
        .enumerate()
        .filter(|(_, (expected, actual))| expected.ty != actual.ty)
        .map(|(index, _)| index)
        .collect();
    let return_diverged = expected.return_type != actual.return_type;

    match (diverged.as_slice(), return_diverged) {
        ([], true) => format!(
            "Change `{}` to return `{}`",
            method.name, expected.return_type
        ),
        ([index], false) => {
            let parameter = expected.params[*index].name.as_ref().map_or_else(
                || format!("{} parameter", ordinal(*index)),
                |name| format!("`{}` parameter", name),
            );
            let expected_ty = &expected.params[*index].ty;
            let actual_ty = &actual.params[*index].ty;
            if expected_ty.demoted() == actual_ty.demoted() {
                format!(
                    "Change the {} of `{}` to `{}`, or require `{}` in `{}`",
                    parameter, method.name, expected_ty, actual_ty, method.interface
                )
            } else {
                format!(
                    "Change the {} of `{}` to `{}`",
                    parameter, method.name, expected_ty
                )
            }
        }
        _ => format!("Change `{}` to `{}`", method.name, method.expected),
    }
}

fn declaration(name: &str, signature: &Type, receiver: Option<&str>) -> String {
    let Type::Function(function) = signature else {
        return format!("{}: {}", name, signature);
    };

    let mut params: Vec<String> = receiver
        .map(|receiver| format!("self: {}", receiver))
        .into_iter()
        .collect();
    for (index, param) in function.params.iter().enumerate() {
        let name = param
            .name
            .as_ref()
            .map_or_else(|| format!("arg{}", index + 1), ToString::to_string);
        params.push(format!("{}: {}", name, param.ty));
    }

    format!(
        "fn {}({}) -> {}",
        name,
        params.join(", "),
        function.return_type
    )
}

fn attribution(violation: &InterfaceViolation) -> String {
    match &violation.parent_of {
        Some(parent) => format!(
            "from `{}`, embedded in `{}`",
            violation.interface_name, parent
        ),
        None => format!("from `{}`", violation.interface_name),
    }
}

fn list_lead(
    interface_name: &str,
    type_name: &str,
    violations: &[InterfaceViolation],
    foreign_package: Option<&str>,
) -> String {
    let missing = violations
        .iter()
        .flat_map(|violation| &violation.methods)
        .filter(|method| matches!(method, InterfaceMethodViolation::Missing(_)))
        .count();
    let total: usize = violations
        .iter()
        .map(|violation| violation.methods.len())
        .sum();

    if let Some(package) = foreign_package {
        let noun = if missing > 0 { "missing" } else { "required" };
        let plural = if total == 1 { "" } else { "s" };
        return format!(
            "`{}` comes from `{}`, so methods cannot be added to it. Wrap it in a local struct \
             that embeds it and declares the {} method{}:",
            type_name, package, noun, plural
        );
    }

    let embedded: Vec<&str> = violations
        .iter()
        .filter(|violation| violation.interface_name != interface_name)
        .map(|violation| violation.interface_name.as_str())
        .collect();
    match embedded.as_slice() {
        [] => {
            let plural = if total == 1 { " does" } else { "s do" };
            format!(
                "{} method{} not satisfy `{}`:",
                count_word(total),
                plural,
                interface_name
            )
        }
        [single] => format!(
            "`{}` embeds `{}`, so both contracts apply:",
            interface_name, single
        ),
        _ => format!(
            "`{}` embeds other interfaces, so their requirements apply too:",
            interface_name
        ),
    }
}

pub fn interface_not_implemented(
    interface_name: &str,
    type_name: &str,
    violations: &[InterfaceViolation],
    foreign_package: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::error(format!(
        "`{}` does not implement `{}`",
        type_name, interface_name
    ))
    .with_infer_code("interface_not_implemented")
    .with_span_label(&span, format!("`{}` needed here", interface_name));

    if let Some(methods) = labelled_methods(violations, span.file_id) {
        let sentences: Vec<String> = methods.iter().map(change_sentence).collect();
        for method in &methods {
            diagnostic = diagnostic.with_span_label(
                &method.span,
                format!("`{}` requires `{}`", method.interface, method.expected),
            );
        }
        return diagnostic.with_help(sentences.join(". "));
    }

    let receiver = foreign_package.is_none().then_some(type_name);
    let attribute = violations
        .iter()
        .any(|violation| violation.interface_name != interface_name);

    let mut missing: Vec<(String, Option<String>, Option<String>)> = Vec::new();
    let mut incompatible: Vec<(String, Option<String>)> = Vec::new();
    for violation in violations {
        let attributed = attribute.then(|| attribution(violation));
        for method in &violation.methods {
            match method {
                InterfaceMethodViolation::Missing(method) => missing.push((
                    declaration(&method.name, &method.signature, receiver),
                    private_method_hint(method),
                    attributed.clone(),
                )),
                InterfaceMethodViolation::Incompatible {
                    name,
                    expected,
                    actual,
                    ..
                } => incompatible.push((
                    format!("{}: expected `{}`, found `{}`", name, expected, actual),
                    attributed.clone(),
                )),
            }
        }
    }

    let width = missing
        .iter()
        .map(|(row, _, _)| row.chars().count())
        .chain(incompatible.iter().map(|(row, _)| row.chars().count()))
        .max()
        .unwrap_or(0);
    let pad = |row: &str, attributed: &Option<String>| match attributed {
        Some(attributed) => format!("  {:<width$}  {}", row, attributed, width = width),
        None => format!("  {}", row),
    };

    let mut help = vec![list_lead(
        interface_name,
        type_name,
        violations,
        foreign_package,
    )];
    if !missing.is_empty() {
        help.push("Missing:".to_string());
        for (row, private_candidate, attributed) in &missing {
            help.push(pad(row, attributed));
            if let Some(hint) = private_candidate {
                help.push(format!("    ({})", hint));
            }
        }
    }
    if !incompatible.is_empty() {
        help.push("Incompatible:".to_string());
        for (row, attributed) in &incompatible {
            help.push(pad(row, attributed));
        }
    }

    diagnostic.with_help(help.join("\n"))
}

fn private_method_hint(method: &MissingMethod) -> Option<String> {
    let private = method.private_candidate.as_ref()?;
    Some(match &method.private_to_package {
        Some(package) => format!(
            "`{}` is private to package `{}`. Add `pub` to it to satisfy this",
            private, package
        ),
        None => format!(
            "add `pub` to the private method `{}` to satisfy this",
            private
        ),
    })
}

pub fn cannot_propagate_error(declared: &str, operand: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot propagate error")
        .with_infer_code("cannot_propagate_error")
        .with_expected_found_label(&span, declared, operand)
        .with_help(propagation_framing_help(declared, operand))
}

fn propagation_framing_help(declared: &str, operand: &str) -> String {
    format!(
        "Convert the error to `{declared}` with `.map_err(...)`. `?` cannot propagate `{operand}` as `{declared}`"
    )
}

#[derive(Debug, Clone, Copy)]
pub enum WrapperKind {
    Result,
    Option,
    Partial,
}

pub fn wrapper_does_not_implement_interface(
    interface_name: &str,
    wrapper: WrapperKind,
    wrapper_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    let help = match wrapper {
        WrapperKind::Result => "Unwrap the `Result` with `match` or `if let` first.",
        WrapperKind::Option => "Unwrap the `Option` with `match` or `if let` first.",
        WrapperKind::Partial => "Unwrap the `Partial` with `match` first.",
    };
    LisetteDiagnostic::error("Interface not implemented")
        .with_infer_code("interface_not_implemented")
        .with_span_label(
            &span,
            format!("`{}` does not implement `{}`", wrapper_ty, interface_name),
        )
        .with_help(help)
}

pub fn builtin_type_cannot_implement_interface(
    interface_name: &str,
    type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Interface not implemented")
        .with_infer_code("interface_not_implemented")
        .with_span_label(
            &span,
            format!("`{type_name}` cannot implement `{interface_name}`"),
        )
        .with_help(format!(
            "Wrap the value in a struct that implements `{interface_name}`. Built-in types \
             have no Go methods, so they cannot satisfy interfaces."
        ))
}

pub fn unknown_cannot_implement_interface(interface_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Interface not implemented")
        .with_infer_code("interface_not_implemented")
        .with_span_label(
            &span,
            format!("`Unknown` cannot implement `{interface_name}`"),
        )
        .with_help(format!(
            "`Unknown` has no methods. Use a type that implements `{interface_name}`"
        ))
}

pub fn unsupported_generic_go_interface(
    interface_name: &str,
    type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not supported yet")
        .with_infer_code("unsupported_generic_go_interface")
        .with_span_label(&span, "unsupported")
        .with_help(format!(
            "Lisette does not yet support using `{}` as the generic Go interface `{}`",
            type_name, interface_name
        ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceUse {
    Bound,
    Value,
}

pub fn unsupported_bound_argument(
    interface_name: &str,
    type_name: &str,
    interface_use: InterfaceUse,
    span: Span,
) -> LisetteDiagnostic {
    let help = match interface_use {
        InterfaceUse::Bound => format!(
            "Lisette does not yet support using `{}` where a generic requires `{}`",
            type_name, interface_name
        ),
        InterfaceUse::Value => format!(
            "Lisette does not yet support using `{}` as a `{}` value",
            type_name, interface_name
        ),
    };
    LisetteDiagnostic::error("Not supported yet")
        .with_infer_code("unsupported_bound_argument")
        .with_span_label(&span, "unsupported")
        .with_help(help)
}

pub struct BoundParameterHint<'a> {
    pub generic: &'a str,
    pub parameter: Option<&'a FunctionParameter>,
}

pub fn pointer_receiver_interface_mismatch(
    interface_name: &str,
    type_name: &str,
    methods: &[(String, bool)],
    span: Span,
    parameter_hint: Option<BoundParameterHint<'_>>,
) -> LisetteDiagnostic {
    let receiver = |writable: bool| {
        if writable {
            format!("mut Ref<{type_name}>")
        } else {
            format!("Ref<{type_name}>")
        }
    };
    let takes = methods
        .iter()
        .map(|(method, writable)| {
            format!(
                "`{type_name}.{method}` takes `self: {}`",
                receiver(*writable)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let reference = receiver(methods.iter().any(|(_, writable)| *writable));
    let help = match parameter_hint {
        Some(BoundParameterHint {
            generic,
            parameter: Some(parameter),
        }) => format!(
            "For a helper that only calls interface methods, change `{name}: {ty}` to `{name}: {generic}` so `{generic}` can be `{reference}` and keep passing the reference. `{generic}: {interface_name}` requires `{generic}` itself to implement `{interface_name}`.",
            name = parameter.name.as_deref().unwrap_or("_"),
            ty = parameter.ty,
        ),
        Some(BoundParameterHint {
            generic,
            parameter: None,
        }) => format!(
            "For a helper that only calls interface methods, change a `Ref<{generic}>` or `mut Ref<{generic}>` parameter to `{generic}` and pass the reference. `{generic}: {interface_name}` requires `{generic}` itself to implement `{interface_name}`, so to use the reference implementation, `{generic}` must be `{reference}`."
        ),
        None => format!(
            "Take a reference with `&` (for example `&{type_name} {{ ... }}`). {takes}, so `{interface_name}` is satisfied by a `{reference}`, not a value.",
        ),
    };
    LisetteDiagnostic::error("Interface not implemented")
        .with_infer_code("interface_not_implemented")
        .with_span_label(
            &span,
            format!("`{}` does not implement `{}`", type_name, interface_name),
        )
        .with_help(help)
}

pub fn interface_needs_writable_receiver(
    interface_name: &str,
    type_name: &str,
    methods: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let methods_str = methods
        .iter()
        .map(|m| format!("`{}.{}`", type_name, m))
        .collect::<Vec<_>>()
        .join(", ");
    let writes = if methods.len() == 1 {
        format!(
            "{} writes through `self: mut Ref<{}>`",
            methods_str, type_name
        )
    } else {
        format!(
            "{} write through `self: mut Ref<{}>`",
            methods_str, type_name
        )
    };
    LisetteDiagnostic::error("Missing write permission")
        .with_infer_code("needs_writable")
        .with_span_label(
            &span,
            format!(
                "expected `mut Ref<{}>`, found `Ref<{}>`",
                type_name, type_name
            ),
        )
        .with_help(format!(
            "Make the value writable where it is created, or take the reference from a \
             `let mut` binding. {}, so `{}` needs a writable reference",
            writes, interface_name
        ))
}

pub fn unknown_in_bound_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Unknown` bound")
        .with_infer_code("unknown_in_bound_position")
        .with_span_label(&span, "invalid bound")
        .with_help("`Unknown` cannot constrain a generic")
}

pub fn unknown_in_const_annotation(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Unknown` in `const` annotation")
        .with_infer_code("unknown_in_const_annotation")
        .with_span_label(&span, "invalid annotation")
        .with_help("`Unknown` cannot be used to annotate a constant")
}

pub fn unknown_as_map_key(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Unknown` cannot be used as a map key")
        .with_infer_code("unknown_as_map_key")
        .with_span_label(&span, "key resolves to `any`")
        .with_help("Use a concrete comparable key type. Go's `map[any]V` admits non-comparable runtime values that panic on insertion")
}

pub fn opaque_type_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Undefined type")
        .with_infer_code("undefined_type_outside_typedef")
        .with_span_label(&span, "needs a definition")
        .with_help("Use `type Point = ...` to define the type. Opaque declarations are only allowed in `.d.lis` files")
}

pub fn bodyless_function_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing function body")
        .with_infer_code("bodyless_function_outside_typedef")
        .with_span_label(&span, "needs a body")
        .with_help("Add a body: `fn greet() { ... }`. Bodyless declarations are only allowed in `.d.lis` files")
}

pub fn bodyless_impl_method(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing method body")
        .with_infer_code("bodyless_impl_method")
        .with_span_label(&span, "needs a body")
        .with_help(format!(
            "Add a body to `{name}`. A method in an `impl` block needs a body, except in a `.d.lis` file"
        ))
}

pub fn valueless_const_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing const value")
        .with_infer_code("valueless_const_outside_typedef")
        .with_span_label(&span, "needs a value")
        .with_help(
            "Ensure the constant has a value: `const MAX_SIZE: int = 100`. Valueless const declarations are only allowed in `.d.lis` files",
        )
}

pub fn valueless_const_missing_annotation(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing const annotation")
        .with_infer_code("valueless_const_missing_annotation")
        .with_span_label(&span, "needs a type annotation")
        .with_help("Valueless const declarations require a type annotation: `const MAX_SIZE: int`")
}

pub fn typedef_const_not_literal(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unsupported const value in typedef")
        .with_infer_code("typedef_const_not_literal")
        .with_span_label(&span, "expected a literal")
        .with_help(
            "A const in a typedef needs a literal value, such as `const MAX_SIZE: int = 100`. Write the value that Go computes",
        )
}

pub fn variable_declaration_outside_typedef(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid variable declaration")
        .with_infer_code("variable_declaration_outside_typedef")
        .with_span_label(&span, "`var` is not allowed here")
        .with_help(
            "Use `const` for a primitive, or a function that returns the value e.g. `fn origin() -> Point { ... }` for a composite",
        )
}

pub fn range_full_not_valid_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid expression")
        .with_infer_code("range_full_not_expression")
        .with_span_label(&span, "`..` can only be used in slice indexing")
        .with_help("Use `arr[..]` to get a full slice, or provide bounds, e.g. `0..10`")
}

pub fn range_not_iterable(range_type: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not iterable")
        .with_infer_code("range_not_iterable")
        .with_span_label(&span, format!("`{}` has no start bound", range_type))
        .with_help("Use a range with a start bound, e.g. `0..10` instead of `..10`")
}

pub fn taking_value_of_ufcs_method(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid method value")
        .with_infer_code("taking_value_of_ufcs_method")
        .with_span_label(&span, "taking value not allowed")
        .with_help(
            "Call the method directly: `obj.method(...)`. This method cannot be taken as a value",
        )
}

pub fn duplicate_definition(kind: &str, name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Duplicate {}", kind))
        .with_infer_code("duplicate_definition")
        .with_span_label(&span, "already defined")
        .with_help(format!(
            "Rename or remove this definition. `{}` is already defined in this package.",
            name
        ))
}

pub fn duplicate_impl_item(item_name: &str, type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate name in impl")
        .with_infer_code("duplicate_impl_item")
        .with_span_label(&span, "method name already taken")
        .with_help(format!(
            "Rename one of the methods. Method `{}` is already defined for type `{}`.",
            item_name, type_name
        ))
}

pub fn duplicate_method_across_specialized_impls(
    method_name: &str,
    type_name: &str,
    generics: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let params = generics.join(", ");
    LisetteDiagnostic::error("Duplicate method across specialized `impl` blocks")
        .with_infer_code("duplicate_method_across_specialized_impls")
        .with_span_label(&span, "already defined in another specialization")
        .with_help(format!(
            "Use different method names, or move `{method_name}` to a generic `impl<{params}> {type_name}<{params}> {{}}` block. \
             Specialized `impl` blocks for `{type_name}` share a method namespace."
        ))
}

pub fn method_shadows_field(type_name: &str, field_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Method shadows struct field")
        .with_infer_code("method_shadows_field")
        .with_span_label(&span, "same as field")
        .with_help(format!(
            "Rename either the field or the method. `{}` has a field `{}` and a method `{}`",
            type_name, field_name, field_name
        ))
}

pub fn non_int_range_not_iterable(element_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not iterable")
        .with_infer_code("non_int_range_not_iterable")
        .with_span_label(
            &span,
            format!("cannot iterate over `Range<{}>`", element_ty),
        )
        .with_help("Range iteration requires integer bounds")
}

pub fn only_slices_indexable_by_range(ty: &Type, span: Span) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("range_index_not_slice")
        .with_span_label(&span, format!("expected `Slice`, found `{}`", ty));

    if matches!(ty, Type::Array { .. }) {
        diagnostic.with_help(
            "Call `.to_slice()` to copy the elements into a new slice before range indexing",
        )
    } else {
        diagnostic.with_help("Range indexing only works on `Slice`")
    }
}

pub fn empty_body_return_mismatch(expected_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_span_label(
            &span,
            format!("promises `{}`, but returns `()`", expected_ty),
        )
        .with_help(
            "Return a value or change the return type annotation to `()`. An empty function body implicitly returns `()`",
        )
}

pub fn propagate_in_pipeline(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `?` in pipeline")
        .with_parse_code("propagate_in_pipeline")
        .with_span_label(&span, "propagate operator used here")
        .with_help("Extract the `?` operation to a `let` binding: `let result = (... |> parse)?`")
}

pub fn invalid_pipeline_target(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid pipeline")
        .with_parse_code("invalid_pipeline_target")
        .with_span_label(&span, "expected function")
        .with_help("Pipeline only supports functions (not lambdas)")
}

pub fn repeated_pipeline_placeholder(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Repeated `_` in pipeline")
        .with_parse_code("repeated_pipeline_placeholder")
        .with_span_label(&span, "second `_`")
        .with_help(
            "To use the value more than once, bind it with `let`. A pipeline passes one value, so `_` can appear only once",
        )
}

pub fn misplaced_pipeline_placeholder(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Misplaced `_` in pipeline")
        .with_parse_code("misplaced_pipeline_placeholder")
        .with_span_label(&span, "not a direct argument")
        .with_help(
            "`_` marks where the piped value goes, so it must be a direct argument of the call after `|>`, e.g. `x |> f(a, _)`",
        )
}

fn operator_verb(operator: &BinaryOperator) -> &'static str {
    match operator {
        BinaryOperator::Addition => "add",
        BinaryOperator::Subtraction => "subtract",
        BinaryOperator::Multiplication => "multiply",
        BinaryOperator::Division => "divide",
        BinaryOperator::Remainder => "get remainder of",
        BinaryOperator::BitwiseAnd
        | BinaryOperator::BitwiseOr
        | BinaryOperator::BitwiseXor
        | BinaryOperator::BitwiseAndNot => "apply bitwise operator to",
        BinaryOperator::ShiftLeft | BinaryOperator::ShiftRight => "shift",
        BinaryOperator::Equal | BinaryOperator::NotEqual => "compare",
        BinaryOperator::LessThan
        | BinaryOperator::LessThanOrEqual
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterThanOrEqual => "compare",
        BinaryOperator::And | BinaryOperator::Or => "apply logical operator to",
        BinaryOperator::Pipeline => "pipe",
    }
}

fn operator_help(op: &BinaryOperator) -> &'static str {
    match op {
        BinaryOperator::Addition => "requires both operands to have the same type",
        BinaryOperator::Subtraction | BinaryOperator::Multiplication | BinaryOperator::Division => {
            "requires both operands to have the same numeric type"
        }
        BinaryOperator::Remainder
        | BinaryOperator::BitwiseAnd
        | BinaryOperator::BitwiseOr
        | BinaryOperator::BitwiseXor
        | BinaryOperator::BitwiseAndNot => "requires both operands to have the same integer type",
        BinaryOperator::ShiftLeft | BinaryOperator::ShiftRight => {
            "requires integer operands (the result type comes from the left operand)"
        }
        BinaryOperator::Equal | BinaryOperator::NotEqual => {
            "requires both operands to have the same type"
        }
        BinaryOperator::LessThan
        | BinaryOperator::LessThanOrEqual
        | BinaryOperator::GreaterThan
        | BinaryOperator::GreaterThanOrEqual => "requires both operands to have the same type",
        BinaryOperator::And | BinaryOperator::Or => "requires both operands to be bool",
        BinaryOperator::Pipeline => "is handled before binary inference",
    }
}

pub fn task_in_expression_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `task`")
        .with_infer_code("task_in_expression_position")
        .with_span_label(&span, "produces no value")
        .with_help("Move `task` to its own statement")
}

pub fn defer_in_expression_position(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `defer`")
        .with_infer_code("defer_in_expression_position")
        .with_span_label(&span, "produces no value")
        .with_help("Move `defer` to its own statement")
}

pub fn non_addressable_expression(expression_kind: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Non-addressable expression")
        .with_infer_code("non_addressable_expression")
        .with_span_label(&span, format!("cannot take address of {}", expression_kind))
        .with_help("Assign the value to a variable first, then take its address")
}

pub fn non_addressable_const(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot take address of `const`")
        .with_infer_code("non_addressable_const")
        .with_span_label(&span, "not addressable")
        .with_help(
            "Copy the value into a local `let` first if you need a reference. `const` bindings are not addressable",
        )
}

pub fn non_addressable_assignment(expression_kind: &str, span: Span) -> LisetteDiagnostic {
    let help = if matches!(
        expression_kind,
        "map index expression" | "sub-slice expression"
    ) {
        "Modify a local copy, then assign it back into the collection. \
         Indexing yields a copy of the element"
    } else {
        "Assign the value to a variable first, then modify it"
    };
    LisetteDiagnostic::error("Cannot assign to non-addressable expression")
        .with_infer_code("non_addressable_assignment")
        .with_span_label(&span, format!("cannot assign to {}", expression_kind))
        .with_help(help)
}

pub fn newtype_field_assignment(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot assign to newtype field")
        .with_infer_code("newtype_field_assignment")
        .with_span_label(&span, "newtype fields are read-only")
        .with_help(format!(
            "Reconstruct the newtype: `variable = {type_name}(new_value)`"
        ))
}

pub fn interpolation_without_stringer(
    type_name: &str,
    span: Span,
    pointer_newtype: bool,
) -> LisetteDiagnostic {
    let help = if pointer_newtype {
        "Interpolate the inner value directly, or change the representation".to_string()
    } else {
        format!("Mark `{type_name}` with `#[display]`, or interpolate its fields directly.")
    };
    LisetteDiagnostic::error(format!("`{type_name}` cannot be interpolated"))
        .with_infer_code("interpolation_without_stringer")
        .with_span_label(&span, "has no display form")
        .with_help(help)
}

pub fn complex_select_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Complex expression in `select` arm")
        .with_infer_code("complex_select_expression")
        .with_span_label(&span, "expected simple expression")
        .with_help("Hoist to a `let` binding before the `select`")
}

pub fn ref_slice_growth(method: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot call `{method}` on `Ref<Slice>`"))
        .with_infer_code("ref_slice_growth")
        .with_span_label(&span, "dereference the ref first")
        .with_help(format!("Use `r.*.{method}(...)` to deref first"))
}

pub fn field_read_through_nested_ref(
    receiver: Option<&str>,
    extra_refs: usize,
    member: &str,
    span: Span,
) -> LisetteDiagnostic {
    let receiver = receiver.unwrap_or("value");
    let derefs = ".*".repeat(extra_refs);
    LisetteDiagnostic::error("Field access through nested reference")
        .with_infer_code("field_through_nested_ref")
        .with_span_label(&span, format!("`{member}` is behind more than one reference"))
        .with_help(format!(
            "Dereference the extra references first: `{receiver}{derefs}.{member}`. Go follows only one reference to reach a field"
        ))
}

pub fn map_field_chain_assignment(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot assign to field of map entry")
        .with_infer_code("map_field_chain_assignment")
        .with_span_label(&span, "assignment not allowed here")
        .with_help(
            "Extract, modify, and reinsert: `let mut entry = m[key]; entry.field = value; m[key] = entry`",
        )
}

pub fn enum_field_type_conflict(
    loc_a: &str,
    type_a: &str,
    loc_b: &str,
    type_b: &str,
    slot: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conflicting field types across enum variants")
        .with_infer_code("enum_field_type_conflict")
        .with_span_label(&span, "field type mismatch")
        .with_help(format!(
            "Rename one of the fields. `{loc_a}` is `{type_a}` but `{loc_b}` is `{type_b}`, and both become `{slot}` in Go",
        ))
}

pub fn enum_variant_spread(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Enum variant spread")
        .with_infer_code("enum_variant_spread")
        .with_span_label(&span, "a spread works only in struct literals")
        .with_help("Assign every field of the variant explicitly")
}

pub fn cannot_auto_address_receiver(
    receiver_kind: &str,
    method_name: &str,
    expected_ty: &Type,
    actual_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    let readable_kind = match receiver_kind {
        "map index expression" => "map lookup",
        "function call" => "function result",
        "literal" => "literal",
        "binary expression" => "expression result",
        "conditional expression" => "conditional result",
        "match expression" => "match result",
        "block expression" => "block result",
        "lambda" => "lambda",
        "tuple" => "tuple",
        "range expression" => "range expression",
        _ => "expression",
    };

    LisetteDiagnostic::error("Expression not modifiable")
        .with_infer_code("cannot_auto_address_receiver")
        .with_span_label(&span, "modifies its receiver")
        .with_help(format!(
            "Assign the {} to a variable first, then call the method. The receiver of `{}` is `{}`, not `{}`",
            readable_kind, method_name, expected_ty, actual_ty
        ))
}

pub fn break_value_in_non_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` with value in non-`loop` loop")
        .with_infer_code("break_value_in_non_loop")
        .with_span_label(&span, "`break` with value only allowed in `loop`")
        .with_help("In `for` and `while` loops, use `break` without a value. `break` with a value is only meaningful in `loop` expressions, which can return the value.")
}

pub fn loop_produces_no_value(span: &Span, keyword: &str, expected_ty: &str) -> LisetteDiagnostic {
    let keyword_span = Span::new(span.file_id, span.byte_offset, keyword.len() as u32);
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("loop_produces_no_value")
        .with_span_label(
            &keyword_span,
            format!("evaluates to `()`, but expected `{expected_ty}` here"),
        )
        .with_help(format!(
            "Use `loop` with `break <value>` to produce a value during iteration. `{keyword}` loops are for side effects and always evaluate to `()`."
        ))
}

pub fn defer_in_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`defer` inside loop")
        .with_infer_code("defer_in_loop")
        .with_span_label(&span, "not allowed inside loop")
        .with_help("Wrap the loop body in a helper function, e.g. `fn process(file: File) { defer file.close(); ... }` and call it in the loop: `for f in files { process(f); }`")
}

pub fn empty_range(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty range")
        .with_infer_code("empty_range")
        .with_span_label(span, "start is greater than end")
        .with_help("Swap the bounds.")
}

pub fn decimal_file_mode(span: &Span, value: u64) -> LisetteDiagnostic {
    LisetteDiagnostic::error("File permission written in decimal")
        .with_infer_code("decimal_file_mode")
        .with_span_label(span, format!("decimal {value} is octal 0o{value:o}"))
        .with_help(
            "Use a `0o` prefix (for example `0o644`) so the bits line up with the rwx triples. File permissions are conventionally written in octal.",
        )
}

pub fn empty_infinite_loop(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty infinite loop")
        .with_infer_code("empty_infinite_loop")
        .with_span_label(span, "busy-spins")
        .with_help(
            "Block on a channel, call `time.Sleep`, or add a `break`. An empty `loop` spins forever at 100% CPU.",
        )
}

pub fn empty_select_default(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty `select` default arm in a loop")
        .with_infer_code("empty_select_default")
        .with_span_label(span, "busy-spins")
        .with_help("Drop the `_ =>` arm to block, or do work in it.")
}

pub fn repeated_if_condition(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`if` condition repeated in `else if`")
        .with_infer_code("repeated_if_condition")
        .with_span_label(span, "same as prior condition")
        .with_help(
            "This branch is unreachable because its condition duplicates the preceding condition. Did you mean a different condition?",
        )
}

pub fn unchanging_loop_condition(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Loop condition never changes")
        .with_infer_code("unchanging_loop_condition")
        .with_span_label(span, "the loop either never runs or never ends")
        .with_help(
            "Nothing in the loop body changes this condition. Did you forget to update a variable, or mean to `break` out of the loop?",
        )
}

pub fn index_out_of_bounds(span: &Span, index_text: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Index out of bounds")
        .with_infer_code("index_out_of_bounds")
        .with_span_label(span, format!("no element at `{index_text}`"))
        .with_help(format!("Indexing at `{index_text}` will panic at runtime"))
}

pub fn negative_index(span: &Span, index_text: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Negative index")
        .with_infer_code("negative_index")
        .with_span_label(span, "index is negative")
        .with_help(format!(
            "`{index_text}` is negative, but indices must be zero or greater"
        ))
}

pub fn oversized_shift(
    span: &Span,
    type_name: &str,
    bit_width: u32,
    shift_amount: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Shift amount exceeds integer width")
        .with_infer_code("oversized_shift")
        .with_span_label(span, "shift exceeds width")
        .with_help(format!(
            "`{type_name}` is {bit_width} bits wide, so shifting by {shift_amount} discards every bit of the value."
        ))
}

pub fn constant_too_large(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Constant too large")
        .with_infer_code("constant_too_large")
        .with_span_label(&span, "this constant does not fit in 512 bits")
        .with_help("Go limits integer constants to 512 bits. Use a smaller value")
}

pub fn constant_shift_too_large(span: &Span, shift_amount: &str, limit: u32) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Shift amount too large")
        .with_infer_code("shift_amount_too_large")
        .with_span_label(span, format!("shifts a constant by {shift_amount}"))
        .with_help(format!(
            "A shift of a constant can be at most {limit}. Shift a variable for a larger count"
        ))
}

pub fn slice_bounds_swapped(span: &Span, low: &str, high: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Slice bounds out of order")
        .with_infer_code("slice_bounds_swapped")
        .with_span_label(span, format!("starts at {low} and ends at {high}"))
        .with_help("The start of a slice range must not be past its end")
}

pub fn negative_shift(span: &Span, shift_amount: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Negative shift amount")
        .with_infer_code("negative_shift")
        .with_span_label(span, format!("shifts by {shift_amount}"))
        .with_help("Shift the other way. A shift amount must be zero or greater")
}

pub fn shift_amount_too_large(span: &Span, shift_amount: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Shift amount too large")
        .with_infer_code("shift_amount_too_large")
        .with_span_label(span, format!("shifts by {shift_amount}"))
        .with_help(format!(
            "A shift amount must fit `uint`, so it cannot be more than {}",
            u64::MAX
        ))
}

pub fn impossible_comparison(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Impossible comparison")
        .with_infer_code("impossible_comparison")
        .with_span_label(span, "always `false`")
        .with_help(
            "Check the bounds, or did you mean `||`? No value satisfies both sides, so this `&&` is always `false`.",
        )
}

pub fn always_true_disjunction(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Always-true comparison")
        .with_infer_code("always_true_disjunction")
        .with_span_label(span, "always `true`")
        .with_help(
            "Check the bounds, or did you mean `&&`? Every value satisfies at least one side, so this `||` is always `true`.",
        )
}

pub fn nan_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::error("Comparison with NaN")
        .with_infer_code("nan_comparison")
        .with_span_label(span, format!("always {result}"))
        .with_help(
            "Use `math.IsNaN(x)` to test for NaN. NaN is unequal to every value including itself.",
        )
}

pub fn cast_nan_to_int(span: &Span, target: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conversion of `NaN` to integer")
        .with_infer_code("convert_nan_to_int")
        .with_span_label(span, format!("`NaN` has no `{target}` value"))
        .with_help(
            "Guard with `math.IsNaN(...)` before converting, or keep the value as a float. In Go, converting `NaN` to an integer produces an arbitrary, implementation-specific value rather than a meaningful one.",
        )
}

pub fn min_max(span: &Span, constant: i128) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Clamp always returns a constant")
        .with_infer_code("min_max")
        .with_span_label(span, format!("always `{constant}`"))
        .with_help(format!(
            "This clamp always returns `{constant}` regardless of its variable operand. Did you swap `min` and `max`?"
        ))
}

pub fn deferred_lock(span: Span, locked: &str, unlock: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Deferred `{locked}` instead of `{unlock}`"))
        .with_infer_code("deferred_lock")
        .with_span_label(&span, "re-locks at function exit")
        .with_help(format!(
            "Deferring `{locked}` re-acquires the lock when the function returns, deadlocking the next caller. Did you mean `{unlock}`?"
        ))
}

pub fn propagate_in_condition(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` cannot be used inside a condition")
        .with_infer_code("propagate_in_condition")
        .with_span_label(&span, "`?` inside condition")
        .with_help("Bind the result first: `let val = expression?; if val { ... }`")
}

pub fn propagate_in_assert(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`?` cannot be used inside `assert`")
        .with_infer_code("propagate_in_assert")
        .with_span_label(&span, "`?` inside `assert`")
        .with_help("Bind the result first: `let val = expression?; assert val`")
}

pub fn propagate_in_defer(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `?` in `defer`")
        .with_infer_code("propagate_in_defer")
        .with_span_label(&span, "`?` not allowed here")
        .with_help("Handle the error inside a `defer` block: `defer { if let Err(e) = file.close() { log(e); } }`. `defer` in combination with `?` is not allowed due to confusing semantics")
}

pub fn return_in_defer_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`return` in `defer` block")
        .with_infer_code("return_in_defer_block")
        .with_span_label(&span, "not allowed inside `defer` block")
        .with_help("Remove the `return` as it only exits the `defer` block")
}

pub fn break_in_defer_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`break` in `defer` block")
        .with_infer_code("break_in_defer_block")
        .with_span_label(&span, "not allowed inside `defer` block")
        .with_help("Remove the `break`, or move it inside a loop within the `defer` block")
}

pub fn continue_in_defer_block(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`continue` in `defer` block")
        .with_infer_code("continue_in_defer_block")
        .with_span_label(&span, "not allowed inside `defer` block")
        .with_help("Remove the `continue`, or move it inside a loop within the `defer` block")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvalidCastKind {
    Complex,
    RuneToByte,
    ByteToString,
    Other,
}

pub fn invalid_cast(
    source_ty: &Type,
    target_ty: &Type,
    kind: InvalidCastKind,
    span: Span,
) -> LisetteDiagnostic {
    let same_constructor_with_unresolved = source_ty
        .get_qualified_id()
        .zip(target_ty.get_qualified_id())
        .is_some_and(|(s, t)| s == t)
        && source_ty.has_unbound_variables();

    let help = if same_constructor_with_unresolved {
        format!(
            "Use a type annotation instead: `let x: {} = ...`",
            target_ty,
        )
    } else if source_ty.is_string() {
        "Use `strconv.Atoi()` to parse. Strings cannot be converted to numbers and require explicit parsing.".into()
    } else if kind == InvalidCastKind::Complex {
        "Use `real(c)` or `imaginary(c)` to extract components. Complex numbers cannot be converted directly.".into()
    } else if kind == InvalidCastKind::RuneToByte {
        "Use an intermediate variable to convert via int first: `let n = r as int; n as byte`. A rune (int32) is wider than a byte (uint8) and may not fit".into()
    } else if kind == InvalidCastKind::ByteToString {
        "Use `[b] as string` to preserve the byte (may be invalid UTF-8), or convert through a rune to encode as a codepoint: `let r = b as rune; r as string`. A byte has two readings as a string".into()
    } else {
        "Conversions are supported between numeric types, between string and byte/rune slices, from rune to string, and from concrete types to interfaces.".into()
    };

    LisetteDiagnostic::error("Invalid conversion")
        .with_infer_code("invalid_conversion")
        .with_span_label(
            &span,
            format!("cannot convert `{}` to `{}`", source_ty, target_ty),
        )
        .with_help(help)
}

pub fn chained_cast(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid conversion")
        .with_infer_code("chained_conversion")
        .with_span_label(&span, "chained conversion not allowed")
        .with_help("Use an intermediate variable if you need to convert through multiple types")
}

pub fn redundant_cast(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant conversion")
        .with_infer_code("redundant_conversion")
        .with_span_label(
            &span,
            format!("converting `{}` to itself has no effect", ty),
        )
        .with_help("Remove the unnecessary conversion")
}

pub fn redundant_assert_type(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant type assertion")
        .with_infer_code("redundant_assert_type")
        .with_span_label(&span, format!("already of type `{}`", ty))
        .with_help(format!(
            "`assert_type` narrows an `Unknown` value, but this value is already `{}`, so the assertion always succeeds",
            ty
        ))
}

pub fn integer_literal_overflow(
    target_ty: &str,
    min: i128,
    max: i128,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Integer literal overflow")
        .with_infer_code("integer_literal_overflow")
        .with_span_label(&span, format!("overflows `{}`", target_ty))
        .with_help(format!(
            "`{}` must be in range `{}` to `{}`",
            target_ty, min, max
        ))
}

pub fn constant_cast_overflow(
    span: &Span,
    target_ty: &str,
    value: &str,
    min: i128,
    max: i128,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Constant conversion overflow")
        .with_infer_code("constant_conversion_overflow")
        .with_span_label(span, format!("constant `{value}` overflows `{target_ty}`"))
        .with_help(format!(
            "This expression always evaluates to `{value}`, and `{target_ty}` must be in range `{min}` to `{max}`"
        ))
}

pub fn constant_overflow(
    span: &Span,
    ty: &str,
    value: &str,
    min: i128,
    max: i128,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Constant overflow")
        .with_infer_code("constant_overflow")
        .with_span_label(span, format!("constant `{value}` overflows `{ty}`"))
        .with_help(format!(
            "This expression always evaluates to `{value}`, and `{ty}` must be in range `{min}` to `{max}`"
        ))
}

pub fn float_literal_overflow(target_ty: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Float literal overflow")
        .with_infer_code("float_literal_overflow")
        .with_span_label(&span, format!("value overflows `{}`", target_ty))
        .with_help(format!(
            "Use `{}` for larger values, or ensure the value fits in `{}`",
            if target_ty == "complex64" {
                "complex128"
            } else {
                "float64"
            },
            target_ty
        ))
}

pub fn cannot_negate_unsigned(target_ty: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot negate unsigned type")
        .with_infer_code("cannot_negate_unsigned")
        .with_span_label(&span, format!("cannot negate `{}`", target_ty))
        .with_help("Unsigned types cannot represent negative values")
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

pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let b_len = b.len();

    if a.is_empty() {
        return b_len;
    }
    if b_len == 0 {
        return a.len();
    }

    let mut prev: Vec<usize> = (0..=b_len).collect();
    let mut curr = vec![0; b_len + 1];

    for (i, a_char) in a.chars().enumerate() {
        curr[0] = i + 1;
        for (j, b_char) in b.chars().enumerate() {
            let cost = if a_char == b_char { 0 } else { 1 };
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        mem::swap(&mut prev, &mut curr);
    }

    prev[b_len]
}

fn closest_by_distance<'a>(name: &str, candidates: &'a [String]) -> Option<(&'a String, usize)> {
    candidates
        .iter()
        .filter_map(|c| {
            let d = levenshtein_distance(name, c);
            (d <= 2).then_some((c, d))
        })
        .min_by_key(|(_, d)| *d)
}

/// Uses Levenshtein distance (threshold <= 2) and prefix matching
/// to catch abbreviations like `len` → `length`.
pub fn find_similar_name(name: &str, candidates: &[String]) -> Option<String> {
    let best_distance = closest_by_distance(name, candidates);

    let by_prefix = if name.len() >= 2 {
        candidates
            .iter()
            .filter(|c| c.starts_with(name) || name.starts_with(c.as_str()))
            .min_by_key(|c| c.len().abs_diff(name.len()))
    } else {
        None
    };

    match (best_distance, by_prefix) {
        (Some((d, dist)), Some(p)) => {
            // Prefer Levenshtein only if it's a very close match (distance 1),
            // otherwise prefer prefix which better handles abbreviations
            if dist <= 1 {
                Some(d.clone())
            } else {
                Some(p.clone())
            }
        }
        (Some((d, _)), None) => Some(d.clone()),
        (None, Some(p)) => Some(p.clone()),
        (None, None) => None,
    }
}

pub fn cannot_infer_type_argument(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing type argument")
        .with_infer_code("missing_type_argument")
        .with_span_label(&span, "expected type argument")
        .with_help("Supply a type argument for the call, e.g. `Channel.new<int>()`")
}

pub fn uninferable_generic_reference(
    function: &str,
    params: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let joined = format_list(params, |param| format!("`{param}`"));
    let noun = if params.len() == 1 {
        "type parameter"
    } else {
        "type parameters"
    };
    LisetteDiagnostic::error("Cannot infer type argument")
        .with_infer_code("uninferable_generic_reference")
        .with_span_label(
            &span,
            format!("cannot infer {joined} for `{function}` used as a value"),
        )
        .with_help(format!(
            "Give `{function}` a signature that uses {joined}, or remove the unused {noun}. A generic function used as a value cannot have its type arguments inferred."
        ))
}

pub fn cannot_infer_struct_type_argument(
    struct_name: &str,
    param_name: &str,
    bound: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer type argument")
        .with_infer_code("cannot_infer_struct_type_argument")
        .with_span_label(
            &span,
            format!("cannot infer `{param_name}` (bound by `{bound}`) for `{struct_name}`"),
        )
        .with_help(format!(
            "Annotate the binding so the type argument is known, e.g. `let x: {struct_name}<T> = ...`, where `T` satisfies `{bound}`"
        ))
}

pub fn cannot_infer_bounded_function_reference(
    function_name: &str,
    param_name: &str,
    bound: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer type argument")
        .with_infer_code("cannot_infer_bounded_function_reference")
        .with_span_label(
            &span,
            format!(
                "cannot infer `{param_name}` (bound by `{bound}`) for `{function_name}` used as a value"
            ),
        )
        .with_help(format!(
            "Use `{function_name}` in a way that determines `{param_name}`, or call it directly. The type argument would default to `any`, which does not satisfy `{bound}`."
        ))
}

pub fn empty_slice_no_element_type(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer the element type of this empty slice")
        .with_infer_code("empty_slice_no_element_type")
        .with_span_label(&span, "`[]` needs an element type from context")
        .with_help(
            "Annotate the enclosing binding, e.g. `let xs: Slice<int> = []`, or write `Slice.new<int>()`",
        )
}

fn format_list<T, F>(items: &[T], fmt: F) -> String
where
    F: Fn(&T) -> String,
{
    match items.len() {
        0 => String::new(),
        1 => fmt(&items[0]),
        2 => format!("{} and {}", fmt(&items[0]), fmt(&items[1])),
        _ => {
            let mut result = String::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    result.push_str(", ");
                }
                if i == items.len() - 1 {
                    result.push_str("and ");
                }
                result.push_str(&fmt(item));
            }
            result
        }
    }
}

pub fn non_comparable_map_key(key_ty: &Type, reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid map key type")
        .with_infer_code("non_comparable_map_key")
        .with_span_label(&span, format!("`{}` is not comparable", key_ty))
        .with_help(format!(
            "Map keys must be comparable in Go. {} cannot be used as map keys.",
            reason
        ))
}

pub fn missing_map_key_bound(parameter: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing map key bound")
        .with_infer_code("missing_map_key_bound")
        .with_span_label(
            &span,
            format!("`{parameter}` reaches this map key without `Comparable`"),
        )
        .with_help(format!(
            "Add the bound where `{parameter}` is declared: `<{parameter}: Comparable>`. \
             Map keys must be comparable"
        ))
}

pub fn ref_of_interface_type(inner_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid use of `Ref` with interface")
        .with_infer_code("ref_of_interface")
        .with_span_label(&span, "not allowed")
        .with_help(format!(
            "Use `{}` instead of `Ref<{}>`. Interfaces are already reference types in Go.",
            inner_ty, inner_ty
        ))
}

pub fn ref_of_interface_value(inner_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid use of `&` with interface")
        .with_infer_code("ref_of_interface")
        .with_span_label(
            &span,
            format!("cannot take a reference to a `{inner_ty}` value"),
        )
        .with_help(
            "Use the value directly, without `&`. Interfaces are already reference types in Go.",
        )
}

pub fn ref_to_interface_does_not_implement(
    interface_name: &str,
    ref_ty: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid use of `Ref` with interface")
        .with_infer_code("ref_of_interface")
        .with_span_label(
            &span,
            format!("`{ref_ty}` does not implement `{interface_name}`"),
        )
        .with_help(
            "Dereference with `.*` until reaching the interface value. A reference to an interface does not implement the interface.",
        )
}

pub fn modulo_not_supported(is_complex: bool, span: Span) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Invalid operation").with_infer_code("float_modulo");
    if is_complex {
        diagnostic
            .with_span_label(&span, "`%` is not supported on complex types")
            .with_help("Use `%` only on integer types")
    } else {
        diagnostic
            .with_span_label(&span, "`%` is not supported on floating-point types")
            .with_help("Use `math.Mod(x, y)` for floating-point modulo")
    }
}

pub fn recursive_type(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Recursive type has infinite size")
        .with_infer_code("recursive_type")
        .with_span_label(
            &span,
            format!("`{}` contains itself without indirection", type_name),
        )
        .with_help(format!(
            "Use `Ref<{}>` for indirection. For example: `next: Option<Ref<{}>>`",
            type_name, type_name
        ))
}

pub fn recursive_newtype(type_name: &str, field_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Recursive newtype")
        .with_infer_code("recursive_newtype")
        .with_span_label(&span, format!("`{}` contains itself", type_name))
        .with_help(format!(
            "A newtype cannot contain itself. Use a struct with a named field instead: `struct {} {{ value: {} }}`",
            type_name, field_ty
        ))
}

pub fn interface_self_embedding(interface_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Recursive interface embedding")
        .with_infer_code("interface_cycle")
        .with_span_label(&span, format!("`{}` embeds itself", interface_name))
        .with_help("Remove the self-referencing `impl`. An interface cannot embed itself.")
}

pub fn interface_embedding_cycle(cycle: &[String], span: Span) -> LisetteDiagnostic {
    let cycle_str = cycle.join(" → ");
    LisetteDiagnostic::error("Recursive interface embedding")
        .with_infer_code("interface_cycle")
        .with_span_label(&span, "creates a cycle")
        .with_help(format!(
            "Break the cycle by removing one of the embeddings. Interface embedding cycle detected: {}.",
            cycle_str
        ))
}

pub fn interface_method_conflict(
    interface_name: &str,
    method_name: &str,
    parent1: &str,
    parent2: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conflicting method signatures")
        .with_infer_code("interface_method_conflict")
        .with_span_label(&span, format!("duplicate method `{}`", method_name))
        .with_help(format!(
            "Rename one of the methods or remove one of the embeddings. \
             Interface `{}` inherits conflicting definitions of `{}` from `{}` and `{}`.",
            interface_name, method_name, parent1, parent2
        ))
}

pub fn impl_on_foreign_type(type_name: &str, package_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot implement methods on foreign type")
        .with_infer_code("impl_on_foreign_type")
        .with_span_label(
            &span,
            format!("`{}` is defined in package `{}`", type_name, package_name),
        )
        .with_help(format!(
            "Use a standalone function: `fn my_method(w: {}) {{ ... }}`. \
             Methods can only be defined on types in the same package",
            type_name
        ))
}

pub fn impl_bound_strengthens_type(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`impl` cannot strengthen receiver bounds")
        .with_infer_code("impl_bound_strengthens_type")
        .with_span_label(
            &span,
            format!("this bound is not guaranteed by `{type_name}`'s declaration"),
        )
        .with_help(format!(
            "Declare this bound on `{type_name}`, or remove it from the `impl`"
        ))
}

pub fn impl_on_type_alias(_type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot implement methods on type alias")
        .with_infer_code("impl_on_type_alias")
        .with_span_label(&span, "not a distinct type")
        .with_help(
            "Add methods to the underlying type directly, or define a tuple struct. \
             A type alias cannot carry its own methods",
        )
}

pub fn impl_on_interface(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot implement methods on an interface")
        .with_infer_code("impl_on_interface")
        .with_span_label(&span, "an interface cannot have methods with bodies")
        .with_help(format!(
            "Write a function that takes the interface instead: `fn my_function(value: {type_name}) {{ ... }}`"
        ))
}

pub fn test_impl_on_production_type(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot implement methods on a production type from a test file")
        .with_infer_code("test_impl_on_production_type")
        .with_span_label(
            &span,
            format!("`{}` is not declared in a test file", type_name),
        )
        .with_help(
            "Move the method onto the production type, or define a test-only type to carry \
             it. A test file may only add methods to types it declares",
        )
}

pub fn prelude_type_shadowed(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot shadow built-in type")
        .with_infer_code("prelude_type_shadowed")
        .with_span_label(&span, format!("`{}` is a built-in type", name))
        .with_help(format!(
            "Choose a different name. `{}` is built in and cannot be redefined",
            name
        ))
}

pub fn prelude_function_shadowed(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot shadow prelude function")
        .with_infer_code("prelude_function_shadowed")
        .with_span_label(&span, format!("`{}` is a prelude function", name))
        .with_help(format!(
            "Choose a different name. `{}` is defined in the prelude and cannot be redefined",
            name
        ))
}

pub fn pub_type_not_exportable(name: &str, suggested: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Public type is not exportable")
        .with_infer_code("pub_type_not_exportable")
        .with_span_label(&span, format!("`{}` cannot be exported from Go", name))
        .with_help(format!(
            "Rename to `{}`. Public types become exported Go identifiers, which must start with an uppercase letter",
            suggested
        ))
}

pub fn non_pub_interface_with_pub_impl(
    interface_name: &str,
    struct_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Visibility mismatch in interface implementation")
        .with_infer_code("non_pub_interface_pub_impl")
        .with_span_label(
            &span,
            "has public methods, but interface is private",
        )
        .with_help(format!(
            "Make the interface `pub`, or remove `pub` from the struct methods. `{}` implements public methods for the private interface `{}`",
            struct_name, interface_name
        ))
}

pub fn missing_constraint_on_generic_return_type(
    fn_name: &str,
    param_name: &str,
    constraint: &Type,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Missing constraint on generic return type")
        .with_infer_code("missing_constraint_on_return_type")
        .with_span_label(
            &span,
            format!("expected `{}` to be constrained", param_name),
        )
        .with_help(
            format!(
                "Constrain the generic: `{}<{}: {}>()`",
                fn_name, param_name, constraint
            ) + ". The function returns a type that requires this constraint",
        )
}

pub fn specialized_impl_cannot_satisfy_interface(
    struct_name: &str,
    interface_name: &str,
    method_name: &str,
    generics: &[String],
    span: Span,
) -> LisetteDiagnostic {
    let params = generics.join(", ");
    LisetteDiagnostic::error("Specialized impl cannot satisfy interface")
        .with_infer_code("specialized_impl_cannot_satisfy_interface")
        .with_span_label(
            &span,
            format!(
                "`{}` on `{}` cannot satisfy `{}`",
                method_name, struct_name, interface_name
            ),
        )
        .with_help(format!(
            "Move `{}` to a generic `impl` block: `impl<{params}> {}<{params}> {{}}`. \
             Methods in specialized `impl` blocks cannot satisfy interfaces",
            method_name, struct_name
        ))
}

pub enum NativeMethodForm {
    Instance,
    Static,
}

pub fn native_method_value(method: &str, form: NativeMethodForm, span: Span) -> LisetteDiagnostic {
    let help = match form {
        NativeMethodForm::Instance => format!(
            "Call it directly: `receiver.{method}()`. To use it as a value, wrap in a closure: `|args| receiver.{method}(args)`"
        ),
        NativeMethodForm::Static => {
            format!("Use a closure instead: `|args| receiver.{method}(args)`")
        }
    };
    LisetteDiagnostic::error("Cannot use native method as a value")
        .with_infer_code("native_method_value")
        .with_span_label(&span, "native methods must be called directly")
        .with_help(help)
}

pub fn native_constructor_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use native constructor as a value")
        .with_infer_code("native_constructor_value")
        .with_span_label(&span, "native constructors must be called directly")
        .with_help(format!("Use a closure instead: `|args| {name}(args)`"))
}

pub fn go_builtin_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot use `{name}` as a value"))
        .with_infer_code("go_builtin_value")
        .with_span_label(&span, format!("`{name}` must be called directly"))
        .with_help(format!("Use a closure instead: `|a, b| {name}(a, b)`"))
}

pub fn spread_into_go_builtin(name: &str, span: Span) -> LisetteDiagnostic {
    let go_function = if name == "min" { "Min" } else { "Max" };
    LisetteDiagnostic::error(format!("Cannot spread a slice into `{name}`"))
        .with_infer_code("spread_into_go_builtin")
        .with_span_label(&span, format!("`{name}` takes a fixed list of arguments"))
        .with_help(format!(
            "Use `slices.{go_function}` from `import \"go:slices\"`, or a loop"
        ))
}

pub fn enum_variant_constructor_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use enum variant as value")
        .with_infer_code("enum_variant_constructor_value")
        .with_span_label(&span, "used as value")
        .with_help(format!(
            "Instantiate the variant: `{name} {{ field: value, ... }}`"
        ))
}

pub fn record_struct_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use struct type as a value")
        .with_infer_code("record_struct_value")
        .with_span_label(&span, "struct types cannot be used as expressions")
        .with_help(format!(
            "Use a struct literal instead: `{name} {{ field: value, ... }}`"
        ))
}

pub fn type_used_as_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use a type as a value")
        .with_infer_code("type_used_as_value")
        .with_span_label(&span, "type names are not runtime values")
        .with_help(format!("`{name}` refers to a type, not a value"))
}

pub fn namespace_alias_used_as_value(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use a package or enum-type alias as a value")
        .with_infer_code("namespace_alias_used_as_value")
        .with_span_label(
            &span,
            "this alias refers to a type or package, not a runtime value",
        )
        .with_help("Access a member instead, e.g. `alias.VariantName`")
}

pub fn package_namespace_used_as_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use a package namespace as a value")
        .with_infer_code("package_namespace_used_as_value")
        .with_span_label(&span, "package namespaces are not runtime values")
        .with_help(format!("Access a member instead, e.g. `{name}.Member`"))
}

pub fn let_binding_enum_type(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot bind an enum type to a variable")
        .with_infer_code("let_binding_enum_type")
        .with_span_label(&span, "enum types are not runtime values")
        .with_help(format!(
            "Use a type alias instead: `type Alias = {type_name}`"
        ))
}

pub fn private_method_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use private method as a value")
        .with_infer_code("private_method_expression")
        .with_span_label(&span, "private methods must be called directly")
        .with_help("Use a closure instead: `|self_, args| self_.method(args)`")
}

pub fn float_literal_int_cast(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot convert float literal to integer directly")
        .with_infer_code("float_literal_int_conversion")
        .with_span_label(&span, "unsupported conversion")
        .with_help("Bind to a variable first: `let f = 1.0; f as int`")
}

pub fn fractional_float_constant_int_cast(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot convert a float constant with a fraction to an integer")
        .with_infer_code("float_literal_int_conversion")
        .with_span_label(
            &span,
            "Go rejects a constant conversion that loses the fraction",
        )
        .with_help("Bind to a variable first: `let f = F; f as int`")
}

pub fn const_before_declaration(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot use `{name}` before its declaration"))
        .with_infer_code("const_before_declaration")
        .with_span_label(&span, "local constant is not initialized yet")
        .with_help("Move the constant declaration before this use")
}

pub fn const_requires_simple_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`const` requires a simple expression")
        .with_infer_code("const_requires_simple_expression")
        .with_span_label(&span, "expected literal or simple expression")
        .with_help("Use `let` for computed values")
}

pub fn complex_sub_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Complex expression used as sub-expression")
        .with_infer_code("complex_sub_expression")
        .with_span_label(&span, "expected simple expression")
        .with_help("Hoist to a `let` binding")
}

pub fn reference_through_newtype(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot take reference through newtype boundary")
        .with_infer_code("reference_through_newtype")
        .with_span_label(&span, "newtype `.0` inside `&`")
        .with_help("Bind the inner value first: `let inner = val.0; &inner`")
}

pub fn failure_propagation_in_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Failure propagation in expression position")
        .with_infer_code("failure_propagation_in_expression")
        .with_span_label(
            &span,
            "`Err(..)?` and `None?` always early-return and never produce a value",
        )
        .with_help("Use `return Err(..)` or `return None` instead")
}

pub fn never_call_in_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Never-returning call in expression position")
        .with_infer_code("never_call_in_expression")
        .with_span_label(&span, "this call never returns")
        .with_help("A call that never returns has no value to pass on. Make the call a statement")
}

pub fn defer_never_returns(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Deferred call never returns")
        .with_infer_code("defer_never_returns")
        .with_span_label(&span, "never returns")
        .with_help(
            "A deferred call runs as the function exits, and this call stops that exit. \
             Call it as a statement where the function must stop",
        )
}

pub fn assert_type_without_values(target: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type assertion never matches")
        .with_infer_code("assert_type_without_values")
        .with_span_label(&span, "always gives `None`")
        .with_help(format!(
            "No value has the type `{target}`, so the assertion cannot match. Remove it"
        ))
}

pub fn go_type_argument_without_values(
    target: &Type,
    callee: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type with no values")
        .with_infer_code("go_type_argument_without_values")
        .with_span_label(&span, format!("`{target}` has no values"))
        .with_help(format!(
            "{callee} can make a zero value of `{target}`, but no value of `{target}` exists. \
             Call it with a type that has values"
        ))
}

pub fn never_callback_result(method: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Callback never returns")
        .with_infer_code("never_callback_result")
        .with_span_label(&span, format!("`{method}` needs a value from the callback"))
        .with_help(format!(
            "The callback never returns, so `{method}` has no value to wrap. \
             Call the function in a `match` arm instead"
        ))
}

pub enum NeverLetExit {
    ReturnOnly,
    ReturnAfterWork,
    BareReturn,
    Break,
    Continue,
    LoopWithoutBreak,
    NeverCall(Option<String>),
    EveryArm,
    EveryBranch,
    Other,
}

pub fn never_let_value(exit: NeverLetExit, span: Span) -> LisetteDiagnostic {
    let (label, help) = match exit {
        NeverLetExit::ReturnOnly => (
            "exits the function, not the block".to_string(),
            "Bind the value directly, without the block".to_string(),
        ),
        NeverLetExit::ReturnAfterWork => (
            "exits the function, not the block".to_string(),
            "End the block with the value, without `return`".to_string(),
        ),
        NeverLetExit::BareReturn => (
            "exits the function, not the block".to_string(),
            "Use `return` as a statement, outside the `let`".to_string(),
        ),
        NeverLetExit::Break => (
            "exits the loop, not the block".to_string(),
            "Use `break` as a statement, outside the `let`".to_string(),
        ),
        NeverLetExit::Continue => (
            "starts the next loop iteration".to_string(),
            "Use `continue` as a statement, outside the `let`".to_string(),
        ),
        NeverLetExit::LoopWithoutBreak => (
            "this loop has no `break`".to_string(),
            "End the loop with `break` and the value".to_string(),
        ),
        NeverLetExit::NeverCall(Some(name)) => (
            format!("`{name}` never returns"),
            format!("Call `{name}` as a statement, without the `let`"),
        ),
        NeverLetExit::NeverCall(None) => (
            "this call never returns".to_string(),
            "Make the call a statement, without the `let`".to_string(),
        ),
        NeverLetExit::EveryArm => (
            "every arm exits".to_string(),
            "End at least one arm with a value".to_string(),
        ),
        NeverLetExit::EveryBranch => (
            "every branch exits".to_string(),
            "End at least one branch with a value".to_string(),
        ),
        NeverLetExit::Other => (
            "never produces a value".to_string(),
            "Remove the `let` and keep the code as a statement".to_string(),
        ),
    };
    LisetteDiagnostic::error("No value to bind")
        .with_infer_code("never_let_value")
        .with_span_label(&span, label)
        .with_help(help)
}

pub fn invalid_main_signature(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid main signature")
        .with_infer_code("invalid_main_signature")
        .with_span_label(
            &span,
            "`main` must have no parameters, no return type and no type parameters, and must not be `pub`",
        )
        .with_help(
            "Use `fn main() { ... }`. To handle errors, use `match` or `if let` \
             inside main instead of returning `Result`.",
        )
}

pub fn missing_main_function(display_path: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{display_path}` has no `main` function"))
        .with_infer_code("missing_main_function")
        .with_file_location(display_path)
        .with_help(
            "Add `fn main() { ... }` at the top level of the file. A program starts at `main`, \
             and a method named `main` does not count",
        )
}

pub fn parenthesized_qualifier(path: &str, member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unnecessary parentheses around qualifier")
        .with_infer_code("parenthesized_qualifier")
        .with_span_label(&span, "parenthesized qualifier")
        .with_help(format!("Remove the parentheses: `{}.{}`", path, member))
}

pub fn type_alias_as_qualifier(
    alias: &str,
    underlying: &str,
    member: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use generic type alias as qualifier")
        .with_infer_code("type_alias_as_qualifier")
        .with_span_label(
            &span,
            format!("`{}` aliases `{}`", alias, underlying),
        )
        .with_help(format!(
            "Use the original type directly: `{}.{}`. Aliases for types with generic parameters are not supported as qualifiers",
            underlying, member
        ))
}

pub fn ref_qualifier(member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Ref` construction")
        .with_infer_code("ref_qualifier")
        .with_span_label(&span, format!("`Ref` has no `{}`", member))
        .with_help("To take a reference, use `&value`")
}

pub fn unknown_native_static(type_name: &str, member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{type_name}` has no `{member}`"))
        .with_infer_code("unknown_native_static")
        .with_span_label(
            &span,
            format!("no static method `{member}` on `{type_name}`"),
        )
        .with_help(format!(
            "Run `lis doc {type_name}` to list its constructors and methods. \
             A native type offers only its own constructors and methods"
        ))
}

pub fn control_flow_in_expression(keyword: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!(
        "`{}` cannot be used in expression position",
        keyword
    ))
    .with_infer_code("control_flow_in_expression")
    .with_span_label(
        &span,
        format!("`{}` is a statement and cannot produce a value", keyword),
    )
    .with_help(format!(
        "Use `{}` as a standalone statement instead",
        keyword
    ))
}

pub fn variadic_param_not_last(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Variadic parameter must be last")
        .with_infer_code("variadic_param_not_last")
        .with_span_label(&span, "a `VarArgs<T>` must be the last function parameter")
        .with_help("Move this `VarArgs<T>` parameter to the end of the parameter list")
}

pub fn variadic_type_not_allowed(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Variadic type not allowed here")
        .with_infer_code("variadic_type_not_allowed")
        .with_span_label(
            &span,
            "`VarArgs<T>` is only valid as a function's final parameter",
        )
        .with_help("Use `Slice<T>` to hold a collection of values")
}

pub fn array_type_arity(actual: usize, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Array` takes exactly two type arguments")
        .with_infer_code("array_type_arity")
        .with_span_label(
            &span,
            format!("expected `Array<T, N>`, found {actual} argument(s)"),
        )
        .with_help("Write `Array<ElementType, Length>`, e.g. `Array<int, 3>`")
}

pub fn array_size_not_literal(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array size must be an integer literal")
        .with_infer_code("array_size_not_literal")
        .with_span_label(&span, "expected an integer literal here")
        .with_help(
            "Array sizes are part of the type and must be constant, \
             e.g. `Array<int, 3>` or `Array<int, SIZE>`",
        )
}

pub fn array_size_unknown_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot find constant `{name}`"))
        .with_infer_code("array_size_unknown_constant")
        .with_span_label(&span, "not found in this scope")
        .with_help("An array size is an integer literal or the name of an integer constant")
}

pub fn array_size_not_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not a constant"))
        .with_infer_code("array_size_not_constant")
        .with_span_label(&span, "expected a constant here")
        .with_help("An array size is part of the type, so it cannot come from a runtime value")
}

pub fn array_size_local_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not a package-level constant"))
        .with_infer_code("array_size_local_constant")
        .with_span_label(&span, "declared inside a function")
        .with_help(format!(
            "Move `{name}` out of the function body to use it as an array size"
        ))
}

pub fn array_size_not_integer_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not an integer constant"))
        .with_infer_code("array_size_not_integer_constant")
        .with_span_label(&span, "expected an integer constant here")
        .with_help("An array size must be a whole number, e.g. `const SIZE = 3`")
}

pub fn array_size_computed_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is not a literal constant"))
        .with_infer_code("array_size_computed_constant")
        .with_span_label(&span, "its initializer is computed, not a literal")
        .with_help(format!(
            "An array size reads the constant's literal value, so `{name}` must be \
             written as a single integer literal"
        ))
}

pub fn array_size_negative_constant(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{name}` is negative"))
        .with_infer_code("array_size_negative_constant")
        .with_span_label(&span, "an array size cannot be negative")
        .with_help("Array sizes count elements, so they start at zero")
}

pub fn array_size_too_large(size: u64, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array size too large")
        .with_infer_code("array_size_too_large")
        .with_span_label(&span, "size exceeds the maximum")
        .with_help(format!(
            "An array size must fit in Go's `int` type, at most {}, but found {size}",
            i64::MAX
        ))
}

pub fn array_length_mismatch(expected: u64, actual: u64, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array length mismatch")
        .with_infer_code("array_length_mismatch")
        .with_span_label(
            &span,
            format!("expected an array of length {expected}, found length {actual}"),
        )
        .with_help("Fixed-size arrays of different lengths are distinct types")
}

pub fn array_pattern_length_mismatch(
    expected: u64,
    actual: usize,
    has_rest: bool,
    span: Span,
) -> LisetteDiagnostic {
    let label = if has_rest {
        format!("found {actual} elements, expected at most {expected}")
    } else {
        format!("found {actual} elements, expected {expected}")
    };
    LisetteDiagnostic::error("Array pattern length mismatch")
        .with_infer_code("array_pattern_length_mismatch")
        .with_span_label(&span, label)
        .with_help("Bind every element in the array, or use `..` to ignore the rest")
}

pub fn array_literal_length_mismatch(
    expected: u64,
    actual: usize,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Array literal has the wrong number of elements")
        .with_infer_code("array_literal_length_mismatch")
        .with_span_label(
            &span,
            format!("expected {expected} element(s), found {actual}"),
        )
        .with_help("An `Array<T, N>` literal must list exactly `N` elements")
}

pub fn array_new_cannot_infer_size(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer the array element type and length")
        .with_infer_code("array_new_cannot_infer_size")
        .with_span_label(&span, "`Array.new` needs an element type and a length here")
        .with_help("Write the type arguments, e.g. `Array.new<int, 3>()`, or annotate the binding")
}

pub fn array_from_cannot_infer_size(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer the array element type and length")
        .with_infer_code("array_from_cannot_infer_size")
        .with_span_label(
            &span,
            "`Array.from` needs an element type and a length here",
        )
        .with_help(
            "Write the type arguments, e.g. `Array.from<int, 3>(xs)`, or annotate the binding \
             as `Option<Array<int, 3>>`",
        )
}

pub fn array_new_no_zero(
    element: &dyn Display,
    unbounded_parameter: bool,
    span: Span,
) -> LisetteDiagnostic {
    let help = if unbounded_parameter {
        format!("Add the bound `<{element}: Zeroable>`, or build the array from a list literal.")
    } else {
        "Build the array from a list literal instead, e.g. `let xs: Array<int, 3> = [1, 2, 3]`"
            .to_string()
    };
    LisetteDiagnostic::error(format!("`{element}` has no zero value"))
        .with_infer_code("array_new_no_zero")
        .with_span_label(
            &span,
            format!("`Array.new` zero-fills every element, but `{element}` has none"),
        )
        .with_help(help)
}

pub fn negative_size_literal(what: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Negative {what}"))
        .with_infer_code("negative_size_literal")
        .with_span_label(&span, format!("a {what} cannot be negative"))
        .with_help("This would always fail at runtime, so it is rejected here")
}

pub fn map_no_make_constructor(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Map` has no `make` constructor")
        .with_infer_code("no_make_constructor")
        .with_span_label(&span, "`Map` has no capacity-taking constructor")
        .with_help(
            "Use `Map.new<K, V>()`. Go's map size hint only pre-sizes the initial allocation",
        )
}

pub fn channel_no_make_constructor(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Channel` has no `make` constructor")
        .with_infer_code("no_make_constructor")
        .with_span_label(&span, "a channel's only size is its buffer")
        .with_help("Use `Channel.new<T>()` for an unbuffered channel, or `Channel.buffered<T>(n)` for a buffered one")
}

pub fn slice_make_no_zero(
    element: &dyn Display,
    hidden_go_state: Option<&str>,
    unbounded_parameter: bool,
    span: Span,
) -> LisetteDiagnostic {
    let help = match hidden_go_state {
        Some(go_type) => format!(
            "Build the slice from a list literal of values obtained from the documented Go \
             constructor of `{go_type}`. `{go_type}` has Go-side state hidden from Lisette, so it \
             has no zero value."
        ),
        None if unbounded_parameter => format!(
            "Add the bound `<{element}: Zeroable>`, or build the slice from a list literal."
        ),
        None => {
            "Build the slice from a list literal instead, e.g. `let xs = [a, b, c]`".to_string()
        }
    };
    LisetteDiagnostic::error(format!("`{element}` has no zero value"))
        .with_infer_code("slice_make_no_zero")
        .with_span_label(
            &span,
            format!("`Slice.make` zero-fills every element, but `{element}` has none"),
        )
        .with_help(help)
}

pub enum NotZeroableCause<'a> {
    Type,
    /// A map field inside a struct, which autofill can build and generic code cannot.
    NilMapField {
        struct_name: &'a str,
    },
    EnumWithoutDefault,
    PrivateField {
        struct_name: &'a str,
        field: &'a str,
        owning_package: &'a str,
    },
    HiddenGoState {
        go_type: &'a str,
    },
}

pub fn zero_has_no_effect(keyword: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Nothing to run")
        .with_infer_code("zero_has_no_effect")
        .with_span_label(
            &span,
            format!("`zero` only produces a value, so `{keyword}` has nothing to run"),
        )
        .with_help(format!(
            "Remove the `{keyword}`, or {keyword} the function that uses the value"
        ))
}

pub fn not_zeroable_bound(
    leaf: &dyn Display,
    chain: &[&str],
    cause: NotZeroableCause<'_>,
    span: Span,
) -> LisetteDiagnostic {
    let at = if chain.is_empty() {
        String::new()
    } else {
        format!(" at `{}`", chain.join("."))
    };
    let help = match cause {
        NotZeroableCause::HiddenGoState { go_type } => format!(
            "Create `{go_type}`{at} with a constructor function from its Go package. It keeps \
             its state in fields that Lisette cannot see, so there is no safe empty value."
        ),
        NotZeroableCause::NilMapField { struct_name } => format!(
            "`{leaf}`{at} is a map, whose Go zero is nil. `{struct_name} {{ .. }}` creates the \
             map, but generic code cannot, so `{struct_name}` is not `Zeroable`."
        ),
        NotZeroableCause::EnumWithoutDefault => format!(
            "Mark the variant that should be the zero with `#[default]`, or build the value \
             explicitly. `{leaf}`{at} is an enum with no variant marked `#[default]`, so it has \
             no zero value."
        ),
        NotZeroableCause::PrivateField {
            struct_name,
            field,
            owning_package,
        } => format!(
            "Build the value through a constructor that `{owning_package}` exposes. \
             `{struct_name}.{field}` is private to package `{owning_package}`, so Lisette \
             cannot produce a zero for it."
        ),
        NotZeroableCause::Type => format!(
            "Build this value explicitly, e.g. `Map.new<K, V>()` for a map or \
             `Channel.new<T>()` for a channel. `Zeroable` admits only types whose zero value \
             Lisette can produce, and `{leaf}`{at} has none"
        ),
    };
    // The leaf of a private field has a zero, so name the struct instead.
    let subject = match cause {
        NotZeroableCause::PrivateField { struct_name, .. } => struct_name.to_string(),
        _ => leaf.to_string(),
    };
    LisetteDiagnostic::error(format!("`{subject}` has no zero value"))
        .with_infer_code("not_zeroable_bound")
        .with_span_label(&span, format!("`{subject}` does not satisfy `Zeroable`"))
        .with_help(help)
}

pub fn hidden_state_no_zero(type_name: &dyn Display, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{type_name}` has no zero value"))
        .with_infer_code("hidden_state_no_zero")
        .with_span_label(&span, "no zero available")
        .with_help(format!(
            "Construct it through its documented Go constructor. `{type_name}` has Go-side \
             state hidden from Lisette whose zero value is not safe to use directly."
        ))
}

pub fn array_new_takes_no_arguments(actual: usize, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Array.new` takes no value arguments")
        .with_infer_code("array_new_takes_no_arguments")
        .with_span_label(&span, format!("found {actual} argument(s)"))
        .with_help("The element type and length are type arguments: `Array.new<int, 3>()`")
}

pub fn array_from_takes_one_argument(actual: usize, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Array.from` takes exactly one value argument")
        .with_infer_code("array_from_takes_one_argument")
        .with_span_label(&span, format!("found {actual} argument(s)"))
        .with_help("Pass the source slice: `Array.from<int, 3>(xs)`")
}

pub fn spread_on_non_variadic(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid spread argument")
        .with_infer_code("spread_on_non_variadic")
        .with_span_label(&span, "this function does not accept variadic arguments")
        .with_help("Only functions with a `VarArgs<T>` parameter accept a `xs...` spread")
}

pub fn range_to_for_variadic(span: Span, var_name: Option<&str>) -> LisetteDiagnostic {
    let suggestion = match var_name {
        Some(name) => format!("Use postfix: `{}...`", name),
        None => "Use postfix `...` for variadic spread".to_string(),
    };
    LisetteDiagnostic::error("Invalid range argument")
        .with_infer_code("range_to_for_variadic")
        .with_span_label(&span, "this is a range, not a spread")
        .with_help(suggestion)
}

pub fn reference_aliases_sibling(
    ref_span: Span,
    read_span: Span,
    reference_name: &str,
    read_name: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Reference may mutate a value read in the same expression")
        .with_infer_code("reference_aliases_sibling")
        .with_span_label(&ref_span, format!("may mutate `{}`", reference_name))
        .with_span_label(&read_span, "may see the mutated value")
        .with_help(format!(
            "Make evaluation order explicit: to read the value before `&{0}` runs, copy it first \
             with `let before = {1}`, and to read the value after, bind the reference-taking \
             operand to a variable first",
            reference_name, read_name
        ))
}

pub fn never_function_value(expected: &str, found: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_expected_found_label(&span, expected, found)
        .with_help("A function that returns `Never` fits only where a function that returns `Never` is expected. Wrap the call in a closure, for example `|| fail()`")
}

pub fn no_go_conversion(expected: &str, found: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .with_infer_code("type_mismatch")
        .with_expected_found_label(&span, expected, found)
        .with_help("Go cannot convert the value to the expected type here. Change the value or the expected type so that both are the same type")
}

pub fn unchecked_value_use(reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Internal compiler error")
        .with_infer_code("unchecked_value_use")
        .with_span_primary_label(&span, reason)
        .with_help("The checker should have decided how this value goes into its slot. Please report it as a bug")
}
