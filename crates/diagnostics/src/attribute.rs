use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::struct_tags::TagOption;

pub fn unknown_go_hint(attribute_span: &Span, hint: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Unknown go hint `{}`", hint))
        .attribute_code("unknown_go_hint")
        .label(attribute_span, "not one of the hints `lis add` emits")
        .help(
            "Regenerate this typedef by re-running `lis add`. The hint in this attribute is not recognized",
        )
}

pub fn go_hint_outside_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Go hint outside typedef")
        .attribute_code("go_hint_outside_typedef")
        .label(attribute_span, "allowed only in a `.d.lis` typedef")
        .help(
            "`lis add` writes this attribute into typedefs to describe Go code. Remove the attribute",
        )
}

pub fn orphan_field_attribute(field_span: &Span, attribute_name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Orphan field attribute")
        .attribute_code("orphan_field_attribute")
        .label(field_span, "field has attribute but struct does not")
        .help(format!(
            "Add `#[{}]` atop the struct definition to enable field-level attributes",
            attribute_name
        ))
}

pub fn duplicate_tag(span: &Span, key: &str, first_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate tag")
        .attribute_code("duplicate_tag")
        .label(span, format!("`{}` is already set", key))
        .label(first_span, "first occurrence")
        .help(format!(
            "Remove one of the `{}` attributes - each tag key may appear only once per field",
            key
        ))
}

pub fn omitempty_drops_variant(
    span: &Span,
    set_by: Option<&Span>,
    variant: &str,
) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("`omitempty` drops a variant")
        .attribute_code("omitempty_drops_variant")
        .label(span, format!("drops `{variant}` from the JSON output"));
    let diagnostic = match set_by {
        Some(set_by) => diagnostic.label(set_by, "`omitempty` set here"),
        None => diagnostic,
    };
    diagnostic.help(format!(
        "`{variant}` is the zero value, and Go omits a zero value with `omitempty`. Remove `omitempty` to keep the field, or write `omitzero` to omit `{variant}` on purpose"
    ))
}

pub fn tag_option_on_struct(
    span: &Span,
    option: TagOption,
    field_attribute: &str,
) -> LisetteDiagnostic {
    let help = if option == TagOption::Skip {
        format!(
            "`skip` on a struct leaves out every field. Put `{field_attribute}` on each field to leave out"
        )
    } else {
        format!(
            "`string` works only on number, bool and string fields. Put `{field_attribute}` on each field that needs it"
        )
    };
    LisetteDiagnostic::error("Tag option on struct")
        .attribute_code("tag_option_on_struct")
        .label(span, format!("`{}` applies to one field", option.name()))
        .help(help)
}

pub fn conflicting_case_transforms(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Conflicting case transforms")
        .attribute_code("conflicting_case_transforms")
        .label(span, "only one case transform per tag")
        .help("Choose either `snake_case` or `camel_case`, not both")
}

pub fn iterate_non_unit_variant(attribute_span: &Span, variant_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` on enum with payload variant")
        .attribute_code("iterate_non_unit_variant")
        .label(attribute_span, "disallowed if a variant has a payload")
        .label(variant_span, "this variant has a payload")
        .help("Remove the payload, or drop `#[iterate]`")
}

pub fn attribute_not_on_enum_variant(name: &str, attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`#[{name}]` not on an enum variant"))
        .attribute_code("attribute_not_on_enum_variant")
        .label(attribute_span, "an enum variant does not accept this")
        .help("Move it to the declaration it describes, or remove it")
}

pub fn default_not_on_enum_variant(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` not on an enum variant")
        .attribute_code("default_not_on_enum_variant")
        .label(attribute_span, "expected on a variant")
        .help("Place `#[default]` on the variant that is the enum's zero value")
}

pub fn default_variant_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` in a typedef")
        .attribute_code("default_variant_in_typedef")
        .label(
            attribute_span,
            "a generated declaration cannot claim a zero",
        )
        .help("A Go type's zero value comes from Go, so Lisette does not choose one")
}

pub fn default_variant_with_payload(variant_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` on a variant with a payload")
        .attribute_code("default_variant_with_payload")
        .label(variant_span, "this variant has a payload")
        .help("`#[default]` is allowed only on a payload-less variant")
}

pub fn duplicate_default_variant(attribute_span: &Span, first_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate default variants")
        .attribute_code("duplicate_default_variant")
        .label(first_span, "first")
        .label(attribute_span, "second")
        .help("Mark a single variant with `#[default]`")
}

pub fn default_takes_no_arguments(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[default]` takes no arguments")
        .attribute_code("default_takes_no_arguments")
        .label(attribute_span, "disallowed")
        .help("Write `#[default]` without passing any arguments")
}

pub fn iterate_generic_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` on generic enum")
        .attribute_code("iterate_generic_enum")
        .label(attribute_span, "disallowed if enum has generics")
        .help("Remove the generic type parameters, or drop `#[iterate]`")
}

pub fn iterate_not_an_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` not on enum")
        .attribute_code("iterate_not_an_enum")
        .label(attribute_span, "no variants to iterate here")
        .help("Only an enum can be marked `#[iterate]`")
}

pub fn iterate_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[iterate]` in a typedef")
        .attribute_code("iterate_in_typedef")
        .label(attribute_span, "disallowed in a `.d.lis` typedef")
        .help("Only enums in `.lis` source can be marked `#[iterate]`")
}

pub fn display_not_a_struct_or_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` not on a struct or enum")
        .attribute_code("display_not_a_struct_or_enum")
        .label(attribute_span, "no fields or variants to print here")
        .help("Only a struct or enum can be marked `#[display]`")
}

pub fn display_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` in a typedef")
        .attribute_code("display_in_typedef")
        .label(attribute_span, "disallowed in a `.d.lis` typedef")
        .help("Only structs or enums in `.lis` source can be marked `#[display]`")
}

pub fn display_with_arguments(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` takes no arguments")
        .attribute_code("display_with_arguments")
        .label(attribute_span, "remove the arguments")
        .help("Write `#[display]` with no arguments")
}

pub fn display_on_pointer_newtype(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` on a pointer-backed newtype")
        .attribute_code("display_on_pointer_newtype")
        .label(attribute_span, "a `Ref` has no display form")
        .help("Give the type named fields, or drop `#[display]`")
}

pub fn display_specialized_to_string(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[display]` conflicts with your `to_string`")
        .attribute_code("display_specialized_to_string")
        .label(attribute_span, "adds a `to_string` of its own")
        .help(
            "Write `to_string` as a plain `fn to_string(self) -> string` on the type, or remove `#[display]`.",
        )
}

pub fn equality_not_a_struct_or_enum(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` not on a struct or enum")
        .attribute_code("equality_not_a_struct_or_enum")
        .label(attribute_span, "no fields or variants to compare here")
        .help("Only a struct or enum can be marked `#[equality]`")
}

pub fn equality_in_typedef(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` in a typedef")
        .attribute_code("equality_in_typedef")
        .label(attribute_span, "disallowed in a `.d.lis` typedef")
        .help("Only structs or enums in `.lis` source can be marked `#[equality]`")
}

pub fn equality_with_arguments(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` takes no arguments")
        .attribute_code("equality_with_arguments")
        .label(attribute_span, "remove the arguments")
        .help("Write `#[equality]` with no arguments")
}

pub fn test_not_on_function(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[test]` not on a function")
        .attribute_code("test_not_on_function")
        .label(attribute_span, "not on a function")
        .help("Only a free function can be marked `#[test]`")
}

pub fn test_outside_test_file(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[test]` outside a test file")
        .attribute_code("test_outside_test_file")
        .label(attribute_span, "only allowed in a `.test.lis` file")
        .help("Move this function into a `.test.lis` file")
}

pub fn test_invalid_argument(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[test]` takes at most one string title")
        .attribute_code("test_invalid_argument")
        .label(attribute_span, "write `#[test]` or `#[test(\"title\")]`")
        .help("Give a single string title, or no argument")
}

pub fn test_unsupported_signature(name_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unsupported test function signature")
        .attribute_code("test_unsupported_signature")
        .label(name_span, "this test signature is not supported")
        .help(
            "A test is `fn name()`, `fn name(t)`, or `fn name(t: TestContext)`, optionally returning `Result<(), error>`.",
        )
}

pub fn equality_on_tuple_struct(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` on a tuple struct")
        .attribute_code("equality_on_tuple_struct")
        .label(
            attribute_span,
            "tuple structs and newtypes are not supported",
        )
        .help("Give the type named fields, or hand-write an `equals` method")
}

pub fn equality_specialized_equals(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` conflicts with a specialized `equals`")
        .attribute_code("equality_specialized_equals")
        .label(attribute_span, "would synthesize an `equals` of its own")
        .help(
            "Write `equals` as a plain `fn equals(self, other: Self) -> bool` over the whole type, or remove `#[equality]`. An `equals` over a partial or concrete receiver (`impl Box<int>`, `impl<T> Pair<T, T>`), or one with extra type parameters (`fn equals<U>`, `impl<T, U> Box<T>`), is emitted as a free function and cannot satisfy `#[equality]`.",
        )
}

pub fn equality_conflicting_equals(attribute_span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`#[equality]` conflicts with your `equals`")
        .attribute_code("equality_conflicting_equals")
        .label(attribute_span, "would synthesize an `equals` of its own")
        .help(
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
        .attribute_code("cannot_derive_equality")
        .label(field_span, format!("`{field_name}` cannot be compared"))
        .help(format!(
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
        .attribute_code("cannot_derive_equality")
        .label(field_span, format!("`{field_name}` cannot be compared"))
        .help(format!(
            "Bound `{parameter}` by `Comparable`, `Ordered`, or an interface that declares `equals`, or give `{type_name}` a hand-written `equals` method. `{parameter}` has no bound that supports comparison"
        ))
}

pub fn iterate_variants_conflict(
    attribute_span: &Span,
    existing_span: Option<&Span>,
) -> LisetteDiagnostic {
    let mut diagnostic =
        LisetteDiagnostic::error("`#[iterate]` conflicts with existing `variants`")
            .attribute_code("iterate_variants_conflict")
            .label(attribute_span, "would synthesize `variants`");
    if let Some(span) = existing_span {
        diagnostic = diagnostic.label(span, "`variants` already defined here");
    }
    diagnostic.help("Rename the existing `variants`, or drop `#[iterate]`")
}

pub fn invalid_go_type_terms(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid Go type terms")
        .attribute_code("invalid_go_type_terms")
        .label(
            span,
            "expected `Name: ~int | string`, with `;` between parameters",
        )
        .help("Regenerate this typedef by re-running `lis add`")
}

pub fn invalid_go_type_recipe(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid Go type parameter recipe")
        .attribute_code("invalid_go_type_recipe")
        .label(
            span,
            "expected parameters, Slice<T>, Map<K, V>, or Array<T, N>",
        )
        .help("Regenerate this typedef by re-running `lis add`")
}
