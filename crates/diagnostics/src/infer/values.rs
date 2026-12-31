use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn self_reference_in_assignment(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot reassign variable while taking its reference")
        .infer_code("self_reference_in_assignment")
        .label(&span, "disallowed")
        .help("Separate the reassignment from reference taking, or use a different variable")
}

pub fn non_addressable_expression(expression_kind: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Non-addressable expression")
        .infer_code("non_addressable_expression")
        .label(&span, format!("cannot take address of {}", expression_kind))
        .help("Assign the value to a variable first, then take its address")
}

pub fn converted_go_slot_reference(kind: &str, name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot reference Go {kind}"))
        .infer_code("converted_go_slot_reference")
        .label(&span, format!("Go stores `{name}` in another form"))
        .help(format!(
            "A reference to `{name}` points to a converted copy, so a write through it does not reach the {kind}. \
             Copy `{name}` into a local, change the local, and assign the local back to `{name}`"
        ))
}

pub fn non_addressable_const(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot take address of `const`")
        .infer_code("non_addressable_const")
        .label(&span, "not addressable")
        .help(
            "Copy the value into a local `let` first if you need a reference. `const` bindings are not addressable",
        )
}

pub fn non_addressable_assignment(expression_kind: &str, span: Span) -> LisetteDiagnostic {
    let help = if expression_kind == "map index expression" {
        "Modify a local copy, then assign it back into the collection. \
         Indexing yields a copy of the element"
    } else if expression_kind == "sub-slice expression" {
        "A sub-slice is a new slice value. Assign to its elements instead, for example `xs[1..][0] = v`"
    } else if expression_kind == "method" || expression_kind == "function" {
        "A declared function cannot be replaced. To swap behavior at runtime, store a function in a field or variable and assign to that"
    } else if expression_kind == "enum variant" {
        "An enum variant is fixed. Assign the variant to a variable or field instead"
    } else if expression_kind == "type" {
        "A type is not a value. Assign to a variable or field instead"
    } else {
        "Assign the value to a variable first, then modify it"
    };
    LisetteDiagnostic::error("Cannot assign to non-addressable expression")
        .infer_code("non_addressable_assignment")
        .label(&span, format!("cannot assign to {}", expression_kind))
        .help(help)
}

pub fn enum_variant_constructor_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use enum variant as value")
        .infer_code("enum_variant_constructor_value")
        .label(&span, "used as value")
        .help(format!(
            "Instantiate the variant: `{name} {{ field: value, ... }}`"
        ))
}

pub fn record_struct_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use struct type as a value")
        .infer_code("record_struct_value")
        .label(&span, "struct types cannot be used as expressions")
        .help(format!(
            "Use a struct literal instead: `{name} {{ field: value, ... }}`"
        ))
}

pub fn type_used_as_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use a type as a value")
        .infer_code("type_used_as_value")
        .label(&span, "type names are not runtime values")
        .help(format!("`{name}` refers to a type, not a value"))
}

pub fn package_namespace_used_as_value(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use a package namespace as a value")
        .infer_code("package_namespace_used_as_value")
        .label(&span, "package namespaces are not runtime values")
        .help(format!("Access a member instead, e.g. `{name}.Member`"))
}

pub fn reference_through_newtype(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot take reference through newtype boundary")
        .infer_code("reference_through_newtype")
        .label(&span, "newtype `.0` inside `&`")
        .help("Bind the inner value first: `let inner = val.0; &inner`")
}

pub fn parenthesized_qualifier(path: &str, member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unnecessary parentheses around qualifier")
        .infer_code("parenthesized_qualifier")
        .label(&span, "parenthesized qualifier")
        .help(format!("Remove the parentheses: `{}.{}`", path, member))
}

pub fn type_alias_as_qualifier(
    alias: &str,
    underlying: &str,
    member: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot use generic type alias as qualifier")
        .infer_code("type_alias_as_qualifier")
        .label(
            &span,
            format!("`{}` aliases `{}`", alias, underlying),
        )
        .help(format!(
            "Use the original type directly: `{}.{}`. Aliases for types with generic parameters are not supported as qualifiers",
            underlying, member
        ))
}

pub fn owner_instantiation_mismatch(
    owner: &str,
    owner_ty: &str,
    expected: &str,
    suggestion: &str,
    span: Span,
) -> LisetteDiagnostic {
    let owner_span = Span::new(span.file_id, span.byte_offset, owner.len() as u32);
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("owner_instantiation_mismatch")
        .label(
            &owner_span,
            format!("expected `{expected}`, found `{owner}` (`{owner_ty}`)"),
        )
        .help(format!(
            "`{owner}` means `{owner_ty}` here. Use the type name instead: `{suggestion}`"
        ))
}

pub fn ref_qualifier(member: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Ref` construction")
        .infer_code("ref_qualifier")
        .label(&span, format!("`Ref` has no `{}`", member))
        .help("To take a reference, use `&value`")
}

pub fn unchecked_value_use(reason: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Internal compiler error")
        .infer_code("unchecked_value_use")
        .primary_label(&span, reason)
        .help("The checker should have decided how this value goes into its slot. Please report it as a bug")
}
