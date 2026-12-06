use crate::LisetteDiagnostic;
use std::fmt::Display;
use syntax::ast::Span;
use syntax::types::Type;

pub enum FieldNoZeroCause<'a> {
    Type,
    TypeParameterNotZeroable,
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
        FieldNoZeroCause::TypeParameterNotZeroable => format!(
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
        .infer_code("field_no_zero")
        .label(&span, "no zero available")
        .help(main)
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
        MapReadNoZeroCause::NoZero if value_ty.is_type_parameter() => (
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
        .infer_code("map_read_no_zero")
        .label(&span, label)
        .help(help)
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
        .infer_code("array_new_no_zero")
        .label(
            &span,
            format!("`Array.new` zero-fills every element, but `{element}` has none"),
        )
        .help(help)
}

pub fn map_no_make_constructor(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Map` has no `make` constructor")
        .infer_code("no_make_constructor")
        .label(&span, "`Map` has no capacity-taking constructor")
        .help("Use `Map.new<K, V>()`. Go's map size hint only pre-sizes the initial allocation")
}

pub fn channel_no_make_constructor(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Channel` has no `make` constructor")
        .infer_code("no_make_constructor")
        .label(&span, "a channel's only size is its buffer")
        .help("Use `Channel.new<T>()` for an unbuffered channel, or `Channel.buffered<T>(n)` for a buffered one")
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
        .infer_code("slice_make_no_zero")
        .label(
            &span,
            format!("`Slice.make` zero-fills every element, but `{element}` has none"),
        )
        .help(help)
}

pub enum NotZeroableCause<'a> {
    Type,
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
        .infer_code("zero_has_no_effect")
        .label(
            &span,
            format!("`zero` only produces a value, so `{keyword}` has nothing to run"),
        )
        .help(format!(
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
    let subject = match cause {
        NotZeroableCause::PrivateField { struct_name, .. } => struct_name.to_string(),
        _ => leaf.to_string(),
    };
    LisetteDiagnostic::error(format!("`{subject}` has no zero value"))
        .infer_code("not_zeroable_bound")
        .label(&span, format!("`{subject}` does not satisfy `Zeroable`"))
        .help(help)
}

pub fn hidden_state_no_zero(type_name: &dyn Display, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("`{type_name}` has no zero value"))
        .infer_code("hidden_state_no_zero")
        .label(&span, "no zero available")
        .help(format!(
            "Construct it through its documented Go constructor. `{type_name}` has Go-side \
             state hidden from Lisette whose zero value is not safe to use directly."
        ))
}
