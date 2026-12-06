use crate::LisetteDiagnostic;
use syntax::ast::Span;
use syntax::types::Type;

pub fn invalid_map_initialization(key: &Type, value: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `Map` initialization")
        .infer_code("invalid_map_initialization")
        .label(&span, "invalid syntax")
        .help(format!(
            "To initialize a `Map`, use `Map.new<{}, {}>()`",
            key, value
        ))
}

pub fn not_iterable(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not iterable")
        .infer_code("not_iterable")
        .label(&span, format!("`{}` is not iterable", ty))
        .help("Use `Slice`, `Array`, `Map`, `Range`, `Channel`, or `string`")
}

pub fn duplicate_map_keys(first_span: Span, duplicate_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate map key")
        .infer_code("duplicate_map_keys")
        .label(&first_span, "key for first entry")
        .label(&duplicate_span, "overwrites first")
        .help("Remove one of the two entries. `Map.from` keeps the last entry for a key, so the earlier entry never reaches the map")
}

pub fn slice_index_type_mismatch(index_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Type mismatch")
        .infer_code("slice_index_type_mismatch")
        .label(&span, format!("expected `int`, found `{}`", index_ty))
        .help("Use an integer to index into a `Slice`. For key-value lookup, use a `Map<K, V>`")
}

pub fn not_indexable(ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not indexable")
        .infer_code("not_indexable")
        .label(
            &span,
            format!("expected `Array`, `Slice`, or `Map`, found `{}`", ty),
        )
        .help("Only `Array`, `Slice`, and `Map` can be indexed into")
}

pub fn string_not_indexable(span: Span, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot index into `string`")
        .infer_code("string_not_indexable")
        .label(&span, "not indexable")
        .help(format!(
            "Use `{receiver}.rune_at(i)` to get a `rune`, or `{receiver}.byte_at(i)` to get a `byte`"
        ))
}

pub fn string_not_sliceable(span: Span, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot slice into `string`")
        .infer_code("string_not_sliceable")
        .label(&span, "not sliceable")
        .help(format!(
            "Use `{receiver}.substring(a..b)` for a rune-indexed substring, or `{receiver}.bytes()[a..b]` for a range of bytes"
        ))
}

pub fn string_not_iterable(span: Span, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot iterate over `string`")
        .infer_code("string_not_iterable")
        .label(&span, "not iterable")
        .help(format!(
            "Use `for r in {receiver}.runes()` for code points, or `for b in {receiver}.bytes()` for bytes"
        ))
}

pub fn unknown_as_map_key(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("`Unknown` cannot be used as a map key")
        .infer_code("unknown_as_map_key")
        .label(&span, "key resolves to `any`")
        .help("Use a concrete comparable key type. Go's `map[any]V` admits non-comparable runtime values that panic on insertion")
}

pub fn range_full_not_expression(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid expression")
        .infer_code("range_full_not_expression")
        .label(&span, "`..` can only be used in slice indexing")
        .help("Use `arr[..]` to get a full slice, or provide bounds, e.g. `0..10`")
}

pub fn range_not_iterable(range_type: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not iterable")
        .infer_code("range_not_iterable")
        .label(&span, format!("`{}` has no start bound", range_type))
        .help("Use a range with a start bound, e.g. `0..10` instead of `..10`")
}

pub fn non_int_range_not_iterable(element_ty: &Type, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not iterable")
        .infer_code("non_int_range_not_iterable")
        .label(
            &span,
            format!("cannot iterate over `Range<{}>`", element_ty),
        )
        .help("Range iteration requires integer bounds")
}

pub fn range_index_not_slice(ty: &Type, span: Span) -> LisetteDiagnostic {
    let diagnostic = LisetteDiagnostic::error("Type mismatch")
        .infer_code("range_index_not_slice")
        .label(&span, format!("expected `Slice`, found `{}`", ty));

    if ty.is_array() {
        diagnostic
            .help("Call `.to_slice()` to copy the elements into a new slice before range indexing")
    } else {
        diagnostic.help("Range indexing only works on `Slice`")
    }
}

pub fn ref_slice_growth(method: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error(format!("Cannot call `{method}` on `Ref<Slice>`"))
        .infer_code("ref_slice_growth")
        .label(&span, "dereference the ref first")
        .help(format!("Use `r.*.{method}(...)` to deref first"))
}

pub fn map_field_chain_assignment(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot assign to field of map entry")
        .infer_code("map_field_chain_assignment")
        .label(&span, "assignment not allowed here")
        .help(
            "Extract, modify, and reinsert: `let mut entry = m[key]; entry.field = value; m[key] = entry`",
        )
}

pub fn empty_range(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Empty range")
        .infer_code("empty_range")
        .label(span, "start is greater than end")
        .help("Swap the bounds.")
}

pub fn index_out_of_bounds(span: &Span, index_text: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Index out of bounds")
        .infer_code("index_out_of_bounds")
        .label(span, format!("no element at `{index_text}`"))
        .help(format!("Indexing at `{index_text}` will panic at runtime"))
}

pub fn negative_index(span: &Span, index_text: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Negative index")
        .infer_code("negative_index")
        .label(span, "index is negative")
        .help(format!(
            "`{index_text}` is negative, but indices must be zero or greater"
        ))
}

pub fn slice_bounds_swapped(span: &Span, low: &str, high: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Slice bounds out of order")
        .infer_code("slice_bounds_swapped")
        .label(span, format!("starts at {low} and ends at {high}"))
        .help("The start of a slice range must not be past its end")
}
