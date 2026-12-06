use crate::LisetteDiagnostic;
use crate::resolve::VALUE_AND_BOOL_HELP;
use crate::text::find_similar_name;
use syntax::ast::Span;
use syntax::types::{SimpleKind, Type};

pub fn static_method_on_instance(
    method_name: &str,
    type_name: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Static method called on instance")
        .infer_code("static_method_on_instance")
        .label(&span, format!("`{}` is a static method", method_name))
        .help(format!(
            "Call it as `{}.{}(...)` on the type, not on an instance",
            type_name, method_name
        ))
}

pub fn variant_through_value(enum_name: &str, variant_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Enum variant reached through a value")
        .infer_code("variant_through_value")
        .label(
            &span,
            format!("`{variant_name}` is a variant of `{enum_name}`"),
        )
        .help(format!(
            "Name the variant through its enum: `{enum_name}.{variant_name}`"
        ))
}

pub fn receiver_type_mismatch(
    impl_type: &str,
    receiver_type: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("receiver_type_mismatch")
        .label(
            &span,
            format!(
                "expected `{}`, `Ref<{}>`, or `mut Ref<{}>`, found `{}`",
                impl_type, impl_type, impl_type, receiver_type
            ),
        )
        .help(format!(
            "Change the receiver type to `{}` for a copy, `Ref<{}>` to point at it, \
             or `mut Ref<{}>` to write through it",
            impl_type, impl_type, impl_type
        ))
}

pub fn receiver_not_self(actual_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid receiver name")
        .infer_code("receiver_not_self")
        .label(&span, "expected `self`")
        .help(format!(
            "Rename `{}` to `self`. In an instance method definition, Lisette expects the first parameter to be named `self`",
            actual_name
        ))
}

pub fn option_member_on_value_and_bool(ty: &Type, member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Member not found")
        .infer_code("member_not_found")
        .label(
            &span,
            format!(
                "`{}` is an `Option` method, but the value is `{}`",
                member, ty
            ),
        )
        .help(VALUE_AND_BOOL_HELP)
}

pub fn missing_struct_fields(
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
        .infer_code("missing_struct_fields")
        .label(&name_span, format!("missing fields: {}", fields_list))
        .help("Initialize all fields, or add `..` to autofill the rest")
}

pub fn unresolved_receiver_type(member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot infer receiver type")
        .infer_code("unresolved_receiver_type")
        .label(
            &span,
            format!(
                "cannot resolve `.{}` because the receiver type is unknown",
                member
            ),
        )
        .help(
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
        .infer_code("member_not_found")
        .label(&span, format!("no member `{}` on type `{}`", field, ty));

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
        diagnostic = diagnostic.help(help);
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
        diagnostic = diagnostic.help(format!(
            "Unwrap the `{}` to extract the `{}` value, then {}, e.g. `{}`",
            wrapper_name, hint.inner_ty, action, pattern
        ));
        return diagnostic;
    }

    if let Some(help) = common_method_help(ty, field) {
        return diagnostic.help(help);
    }

    let suggestion = available_fields.and_then(|fields| find_similar_name(field, fields));

    if let Some(suggestion) = suggestion {
        let rendered = if is_call_target {
            format!("{}()", suggestion)
        } else {
            suggestion
        };
        diagnostic = diagnostic.help(format!("Did you mean `{}`?", rendered));
    } else {
        diagnostic = diagnostic.help("Ensure the field or method is defined on this type");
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
        .infer_code("ambiguous_selector")
        .label(
            &span,
            format!("`{}` is promoted from more than one embed", member),
        )
        .help(format!(
            "Reach `{}` through the embedded field that declares the one you want. \
             `{}` is promoted into `{}` from `{}`, so the selection is ambiguous.",
            member, member, ty, from
        ))
}

pub fn method_not_promoted(
    ty: &Type,
    member: &str,
    embedded_ty: &Type,
    field_path: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Method not promoted")
        .infer_code("method_not_promoted")
        .label(&span, format!("not promoted from embedded `{field_path}`"))
        .help(format!(
            "Go cannot promote `{member}` of `{embedded_ty}` to `{ty}`. \
             Call it through the embedded field `{field_path}`"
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

pub fn taking_value_of_ufcs_method(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid method value")
        .infer_code("taking_value_of_ufcs_method")
        .label(&span, "taking value not allowed")
        .help("Call the method directly: `obj.method(...)`. This method cannot be taken as a value")
}

pub fn method_shadows_field(type_name: &str, field_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Method shadows struct field")
        .infer_code("method_shadows_field")
        .label(&span, "same as field")
        .help(format!(
            "Rename either the field or the method. `{}` has a field `{}` and a method `{}`",
            type_name, field_name, field_name
        ))
}

pub fn newtype_field_assignment(type_name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot assign to newtype field")
        .infer_code("newtype_field_assignment")
        .label(&span, "newtype fields are read-only")
        .help(format!(
            "Reconstruct the newtype: `variable = {type_name}(new_value)`"
        ))
}

pub fn field_through_nested_ref(
    receiver: Option<&str>,
    extra_refs: usize,
    member: &str,
    span: Span,
) -> LisetteDiagnostic {
    let receiver = receiver.unwrap_or("value");
    let derefs = ".*".repeat(extra_refs);
    LisetteDiagnostic::error("Field access through nested reference")
        .infer_code("field_through_nested_ref")
        .label(&span, format!("`{member}` is behind more than one reference"))
        .help(format!(
            "Dereference the extra references first: `{receiver}{derefs}.{member}`. Go follows only one reference to reach a field"
        ))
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
        .infer_code("enum_field_type_conflict")
        .label(&span, "field type mismatch")
        .help(format!(
            "Rename one of the fields. `{loc_a}` is `{type_a}` but `{loc_b}` is `{type_b}`, and both become `{slot}` in Go",
        ))
}

pub fn enum_variant_spread(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Enum variant spread")
        .infer_code("enum_variant_spread")
        .label(&span, "a spread works only in struct literals")
        .help("Assign every field of the variant explicitly")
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
        .infer_code("cannot_auto_address_receiver")
        .label(&span, "modifies its receiver")
        .help(format!(
            "Assign the {} to a variable first, then call the method. The receiver of `{}` is `{}`, not `{}`",
            readable_kind, method_name, expected_ty, actual_ty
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
        .infer_code("native_method_value")
        .label(&span, "native methods must be called directly")
        .help(help)
}

pub fn native_constructor_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use native constructor as a value")
        .infer_code("native_constructor_value")
        .label(&span, "native constructors must be called directly")
        .help(format!("Use a closure instead: `|args| {name}(args)`"))
}

pub fn private_method_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use private method as a value")
        .infer_code("private_method_expression")
        .label(&span, "private methods must be called directly")
        .help("Use a closure instead: `|self_, args| self_.method(args)`")
}

pub fn unknown_native_static(type_name: &str, member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{type_name}` has no `{member}`"))
        .infer_code("unknown_native_static")
        .label(
            &span,
            format!("no static method `{member}` on `{type_name}`"),
        )
        .help(format!(
            "Run `lis doc {type_name}` to list its constructors and methods. \
             A native type offers only its own constructors and methods"
        ))
}
