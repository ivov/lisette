use crate::LisetteDiagnostic;
use syntax::ast::Span;

pub fn unknown_go_hint(attribute_span: &Span, hint: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Unknown go hint `{}`", hint))
        .with_attribute_code("unknown")
        .with_span_label(attribute_span, "not one of the hints `lis add` emits")
        .with_help(
            "Regenerate this typedef by re-running `lis add`. The hint in this attribute is not recognized",
        )
}

pub fn go_hint_outside_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Go hint outside typedef")
        .with_attribute_code("go_hint_outside_typedef")
        .with_span_label(attribute_span, "allowed only in a `.d.lis` typedef")
        .with_help(
            "`lis add` writes this attribute into typedefs to describe Go code. Remove the attribute",
        )
}

pub fn field_attribute_without_struct_attribute(
    field_span: &Span,
    attribute_name: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Orphan field attribute")
        .with_attribute_code("orphan_field_attribute")
        .with_span_label(field_span, "field has attribute but struct does not")
        .with_help(format!(
            "Add `#[{}]` atop the struct definition to enable field-level attributes",
            attribute_name
        ))
}

pub fn duplicate_tag_key(span: &Span, key: &str, first_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate tag")
        .with_attribute_code("duplicate_tag")
        .with_span_label(span, format!("`{}` is already set", key))
        .with_span_label(first_span, "first occurrence")
        .with_help(format!(
            "Remove one of the `{}` attributes - each tag key may appear only once per field",
            key
        ))
}

pub fn conflicting_case_transforms(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conflicting case transforms")
        .with_attribute_code("conflicting_case_transforms")
        .with_span_label(span, "only one case transform per tag")
        .with_help("Choose either `snake_case` or `camel_case`, not both")
}

pub fn iterate_non_unit_variant(attribute_span: &Span, variant_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` on enum with payload variant")
        .with_attribute_code("iterate_non_unit_variant")
        .with_span_label(attribute_span, "disallowed if a variant has a payload")
        .with_span_label(variant_span, "this variant has a payload")
        .with_help("Remove the payload, or drop `#[iterate]`")
}

pub fn attribute_not_on_enum_variant(name: &str, attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`#[{name}]` not on an enum variant"))
        .with_attribute_code("attribute_not_on_enum_variant")
        .with_span_label(attribute_span, "an enum variant does not accept this")
        .with_help("Move it to the declaration it describes, or remove it")
}

pub fn default_not_on_enum_variant(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` not on an enum variant")
        .with_attribute_code("default_not_on_enum_variant")
        .with_span_label(attribute_span, "expected on a variant")
        .with_help("Place `#[default]` on the variant that is the enum's zero value")
}

pub fn default_variant_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` in a typedef")
        .with_attribute_code("default_variant_in_typedef")
        .with_span_label(
            attribute_span,
            "a generated declaration cannot claim a zero",
        )
        .with_help("A Go type's zero value comes from Go, so Lisette does not choose one")
}

pub fn default_variant_with_payload(variant_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` on a variant with a payload")
        .with_attribute_code("default_variant_with_payload")
        .with_span_label(variant_span, "this variant has a payload")
        .with_help("`#[default]` is allowed only on a payload-less variant")
}

pub fn duplicate_default_variant(attribute_span: &Span, first_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate default variants")
        .with_attribute_code("duplicate_default_variant")
        .with_span_label(first_span, "first")
        .with_span_label(attribute_span, "second")
        .with_help("Mark a single variant with `#[default]`")
}

pub fn default_takes_no_arguments(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` takes no arguments")
        .with_attribute_code("default_takes_no_arguments")
        .with_span_label(attribute_span, "disallowed")
        .with_help("Write `#[default]` without passing any arguments")
}

pub fn iterate_generic_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` on generic enum")
        .with_attribute_code("iterate_generic_enum")
        .with_span_label(attribute_span, "disallowed if enum has generics")
        .with_help("Remove the generic type parameters, or drop `#[iterate]`")
}

pub fn iterate_not_an_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` not on enum")
        .with_attribute_code("iterate_not_an_enum")
        .with_span_label(attribute_span, "no variants to iterate here")
        .with_help("Only an enum can be marked `#[iterate]`")
}

pub fn iterate_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` in a typedef")
        .with_attribute_code("iterate_in_typedef")
        .with_span_label(attribute_span, "disallowed in a `.d.lis` typedef")
        .with_help("Only enums in `.lis` source can be marked `#[iterate]`")
}

pub fn display_not_a_struct_or_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` not on a struct or enum")
        .with_attribute_code("display_not_a_struct_or_enum")
        .with_span_label(attribute_span, "no fields or variants to print here")
        .with_help("Only a struct or enum can be marked `#[display]`")
}

pub fn display_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` in a typedef")
        .with_attribute_code("display_in_typedef")
        .with_span_label(attribute_span, "disallowed in a `.d.lis` typedef")
        .with_help("Only structs or enums in `.lis` source can be marked `#[display]`")
}

pub fn display_with_arguments(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` takes no arguments")
        .with_attribute_code("display_with_arguments")
        .with_span_label(attribute_span, "remove the arguments")
        .with_help("Write `#[display]` with no arguments")
}

pub fn display_on_pointer_newtype(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` on a pointer-backed newtype")
        .with_attribute_code("display_on_pointer_newtype")
        .with_span_label(attribute_span, "a `Ref` has no display form")
        .with_help("Give the type named fields, or drop `#[display]`")
}

pub fn display_specialized_to_string(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` conflicts with your `to_string`")
        .with_attribute_code("display_specialized_to_string")
        .with_span_label(attribute_span, "adds a `to_string` of its own")
        .with_help(
            "Write `to_string` as a plain `fn to_string(self) -> string` on the type, or remove `#[display]`.",
        )
}

pub fn equality_not_a_struct_or_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` not on a struct or enum")
        .with_attribute_code("equality_not_a_struct_or_enum")
        .with_span_label(attribute_span, "no fields or variants to compare here")
        .with_help("Only a struct or enum can be marked `#[equality]`")
}

pub fn equality_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` in a typedef")
        .with_attribute_code("equality_in_typedef")
        .with_span_label(attribute_span, "disallowed in a `.d.lis` typedef")
        .with_help("Only structs or enums in `.lis` source can be marked `#[equality]`")
}

pub fn equality_with_arguments(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` takes no arguments")
        .with_attribute_code("equality_with_arguments")
        .with_span_label(attribute_span, "remove the arguments")
        .with_help("Write `#[equality]` with no arguments")
}

pub fn test_not_on_function(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[test]` not on a function")
        .with_attribute_code("test_not_on_function")
        .with_span_label(attribute_span, "not on a function")
        .with_help("Only a free function can be marked `#[test]`")
}

pub fn test_outside_test_file(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[test]` outside a test file")
        .with_attribute_code("test_outside_test_file")
        .with_span_label(attribute_span, "only allowed in a `.test.lis` file")
        .with_help("Move this function into a `.test.lis` file")
}

pub fn test_invalid_argument(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[test]` takes at most one string title")
        .with_attribute_code("test_invalid_argument")
        .with_span_label(attribute_span, "write `#[test]` or `#[test(\"title\")]`")
        .with_help("Give a single string title, or no argument")
}

pub fn test_unsupported_signature(name_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unsupported test function signature")
        .with_attribute_code("test_unsupported_signature")
        .with_span_label(name_span, "this test signature is not supported")
        .with_help(
            "A test is `fn name()`, `fn name(t)`, or `fn name(t: TestContext)`, optionally returning `Result<(), error>`.",
        )
}

pub fn equality_on_tuple_struct(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` on a tuple struct")
        .with_attribute_code("equality_on_tuple_struct")
        .with_span_label(
            attribute_span,
            "tuple structs and newtypes are not supported",
        )
        .with_help("Give the type named fields, or hand-write an `equals` method")
}

pub fn equality_specialized_equals(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` conflicts with a specialized `equals`")
        .with_attribute_code("equality_specialized_equals")
        .with_span_label(attribute_span, "would synthesize an `equals` of its own")
        .with_help(
            "Write `equals` as a plain `fn equals(self, other: Self) -> bool` over the whole type, or remove `#[equality]`. An `equals` over a partial or concrete receiver (`impl Box<int>`, `impl<T> Pair<T, T>`), or one with extra type parameters (`fn equals<U>`, `impl<T, U> Box<T>`), is emitted as a free function and cannot satisfy `#[equality]`.",
        )
}

pub fn equality_conflicting_equals(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` conflicts with your `equals`")
        .with_attribute_code("equality_conflicting_equals")
        .with_span_label(attribute_span, "would synthesize an `equals` of its own")
        .with_help(
            "Write `equals` as a plain `fn equals(self, other: Self) -> bool`, or remove `#[equality]`.",
        )
}

pub fn cannot_derive_equality(
    type_name: &str,
    field_name: &str,
    field_span: &Span,
    reason: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot derive equality")
        .with_attribute_code("cannot_derive_equality")
        .with_span_label(field_span, format!("`{field_name}` cannot be compared"))
        .with_help(format!(
            "Give `{type_name}` a hand-written `equals` method, mark the field's type `#[equality]`, or remove the field. `#[equality]` cannot compare {reason}"
        ))
}

pub fn cannot_derive_equality_unbound(
    type_name: &str,
    field_name: &str,
    field_span: &Span,
    parameter: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot derive equality")
        .with_attribute_code("cannot_derive_equality")
        .with_span_label(field_span, format!("`{field_name}` cannot be compared"))
        .with_help(format!(
            "Bound `{parameter}` by `Comparable`, `Ordered`, or an interface that declares `equals`, or give `{type_name}` a hand-written `equals` method. `{parameter}` has no bound that supports comparison"
        ))
}

pub fn iterate_variants_conflict(
    attribute_span: &Span,
    existing_span: Option<&Span>,
) -> LisetteDiagnostic {
    let mut diagnostic =
        LisetteDiagnostic::error("`#[iterate]` conflicts with existing `variants`")
            .with_attribute_code("iterate_variants_conflict")
            .with_span_label(attribute_span, "would synthesize `variants`");
    if let Some(span) = existing_span {
        diagnostic = diagnostic.with_span_label(span, "`variants` already defined here");
    }
    diagnostic.with_help("Rename the existing `variants`, or drop `#[iterate]`")
}

pub fn invalid_go_type_terms(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid Go type terms")
        .with_attribute_code("invalid_go_type_terms")
        .with_span_label(
            span,
            "expected `Name: ~int | string`, with `;` between parameters",
        )
        .with_help("Regenerate this typedef by re-running `lis add`")
}

pub fn invalid_go_type_recipe(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid Go type parameter recipe")
        .with_attribute_code("invalid_go_type_recipe")
        .with_span_label(
            span,
            "expected parameters, Slice<T>, Map<K, V>, or Array<T, N>",
        )
        .with_help("Regenerate this typedef by re-running `lis add`")
}
