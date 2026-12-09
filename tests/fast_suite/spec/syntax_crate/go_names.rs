use syntax::ast::{Annotation, EnumFieldDefinition, Span, VariantFields};
use syntax::casing::{screaming_snake_to_camel, snake_to_camel, snake_to_lower_camel};
use syntax::go_names::{
    ConformanceCandidate, EnumFieldShape, conformance_method, conformance_method_if_public,
    enum_field_go_name, enum_field_shape, escape_keyword, escape_type_name,
    unexported_method_go_name,
};
use syntax::program::{Method, MethodOrigin, Methods, Visibility};
use syntax::types::{ErrorReported, Type, TypeScheme};

#[test]
fn enum_field_shape_captures_only_name_relevant_layouts() {
    let field = EnumFieldDefinition {
        name: "field0".into(),
        name_span: Span::dummy(),
        annotation: Annotation::Unknown,
        ty: Type::uninferred(),
    };

    assert_eq!(enum_field_shape(&VariantFields::Unit), None);
    assert_eq!(
        enum_field_shape(&VariantFields::Tuple(vec![field.clone()])),
        Some(EnumFieldShape::TupleSingle)
    );
    assert_eq!(
        enum_field_shape(&VariantFields::Tuple(vec![field.clone(), field.clone()])),
        Some(EnumFieldShape::TupleMultiple)
    );
    assert_eq!(
        enum_field_shape(&VariantFields::Struct(vec![field])),
        Some(EnumFieldShape::Struct)
    );
}

fn method(visibility: Visibility) -> Method {
    Method {
        source_name: "method".into(),
        ty: TypeScheme::mono(Type::error(ErrorReported::unchecked())),
        visibility,
        origin: MethodOrigin::Declared,
        name_span: None,
        doc: None,
        allowed_lints: vec![],
        go_hints: vec![],
        superseded_by: None,
    }
}

#[test]
fn snake_to_camel_converts_and_normalizes() {
    assert_eq!(snake_to_camel("user_id"), "UserId");
    assert_eq!(snake_to_camel("foo_bar"), "FooBar");
    assert_eq!(snake_to_camel("fooBar"), "FooBar");
    assert_eq!(snake_to_camel("x"), "X");
    assert_eq!(snake_to_camel("x_"), "X");
}

#[test]
fn screaming_snake_to_camel_converts_constants() {
    assert_eq!(screaming_snake_to_camel("MAX_SIZE"), "MaxSize");
    assert_eq!(screaming_snake_to_camel("HTTP_TIMEOUT"), "HttpTimeout");
    assert_eq!(screaming_snake_to_camel("A"), "A");
    assert_eq!(screaming_snake_to_camel("MAX_SIZE_2"), "MaxSize2");
    assert_eq!(screaming_snake_to_camel("max_size"), "MaxSize");
}

#[test]
fn screaming_snake_to_camel_preserves_visibility_and_tails() {
    assert_eq!(screaming_snake_to_camel("_INTERNAL"), "_Internal");
    assert_eq!(screaming_snake_to_camel("HTTPTimeout"), "HTTPTimeout");
    assert_eq!(screaming_snake_to_camel("定数"), "定数");
}

#[test]
fn snake_to_lower_camel_converts_private_names() {
    assert_eq!(snake_to_lower_camel("retry_count"), "retryCount");
    assert_eq!(snake_to_lower_camel("used_private"), "usedPrivate");
    assert_eq!(snake_to_lower_camel("helper"), "helper");
    assert_eq!(snake_to_lower_camel("foo_bar_"), "fooBar");
}

#[test]
fn snake_to_lower_camel_preserves_prefix_and_first_segment() {
    assert_eq!(snake_to_lower_camel("_temp_val"), "_tempVal");
    assert_eq!(snake_to_lower_camel("挨拶_する"), "挨拶する");
    assert_eq!(snake_to_lower_camel("Read"), "Read");
}

#[test]
fn unexported_method_go_name_escapes_keywords() {
    assert_eq!(unexported_method_go_name("select"), "select_");
    assert_eq!(unexported_method_go_name("do_select"), "doSelect");
}

#[test]
fn snake_to_camel_prefixes_uncased_names() {
    assert_eq!(snake_to_camel("挨拶"), "X挨拶");
    assert_eq!(snake_to_camel("挨拶_する"), "X挨拶する");
    assert_eq!(snake_to_camel("épée"), "Épée");
}

#[test]
fn escape_keyword_appends_underscore() {
    assert_eq!(escape_keyword("type"), "type_");
    assert_eq!(escape_keyword("Type"), "Type");
    assert_eq!(escape_keyword("target"), "target");
}

#[test]
fn escape_type_name_covers_keywords_and_predeclared() {
    assert_eq!(escape_type_name("range"), "range_");
    assert_eq!(escape_type_name("len"), "len_");
    assert_eq!(escape_type_name("init"), "init_");
    assert_eq!(escape_type_name("iota"), "iota_");
    assert_eq!(escape_type_name("int"), "int_");
    assert_eq!(escape_type_name("Len"), "Len");
    assert_eq!(escape_type_name("Point"), "Point");
}

#[test]
fn enum_field_go_name_struct_fields() {
    assert_eq!(
        enum_field_go_name("Click", "target_id", 0, EnumFieldShape::Struct, "Event",),
        "TargetId"
    );
    assert_eq!(
        enum_field_go_name("Click", "tag", 0, EnumFieldShape::Struct, "Event"),
        "ClickTag"
    );
    assert_eq!(
        enum_field_go_name("Click", "string", 0, EnumFieldShape::Struct, "Event"),
        "ClickString"
    );
    assert_eq!(
        enum_field_go_name("Click", "go_string", 0, EnumFieldShape::Struct, "Event"),
        "ClickGoString"
    );
}

fn at_depth(depth: usize) -> impl Fn(&str) -> ConformanceCandidate {
    move |_| ConformanceCandidate::Resolved {
        depth,
        owner: "main.T".into(),
        shadowed: false,
    }
}

#[test]
fn conformance_method_matches_source_then_emitted_name() {
    let mut methods = Methods::default();
    methods.insert("read".into(), method(Visibility::Public));
    methods.insert("close".into(), method(Visibility::Public));

    let via_emitted = conformance_method(&methods, "go:io", true, "Read", &at_depth(0));
    assert_eq!(via_emitted.map(|(name, _)| name.as_str()), Some("read"));

    methods.insert("read".into(), method(Visibility::Private));
    let private_method = conformance_method(&methods, "go:io", true, "Read", &at_depth(0));
    assert_eq!(private_method, None);

    let initialism = conformance_method(&methods, "go:net/http", true, "ServeHTTP", &at_depth(0));
    assert_eq!(initialism, None);

    methods.insert("Read".into(), method(Visibility::Private));
    let via_source = conformance_method(&methods, "go:io", true, "Read", &at_depth(0));
    assert_eq!(via_source.map(|(name, _)| name.as_str()), Some("Read"));
}

#[test]
fn conformance_method_accepts_unresolved_candidates() {
    let mut methods = Methods::default();
    methods.insert("read".into(), method(Visibility::Private));

    let selected = conformance_method_if_public(&methods, "go:io", true, "Read", &|_| {
        ConformanceCandidate::Unresolved
    });

    assert_eq!(selected.map(|(name, _)| name.as_str()), Some("read"));
}

#[test]
fn conformance_method_if_public_finds_private_near_misses() {
    let mut methods = Methods::default();
    methods.insert("write".into(), method(Visibility::Private));

    let private_hit = conformance_method_if_public(&methods, "go:io", true, "Write", &at_depth(0));
    assert_eq!(private_hit.map(|(name, _)| name.as_str()), Some("write"));

    methods.insert("write".into(), method(Visibility::Public));
    let already_exported =
        conformance_method_if_public(&methods, "go:io", true, "Write", &at_depth(0));
    assert_eq!(already_exported, None);

    methods.insert("write".into(), method(Visibility::Private));
    let exact_name = conformance_method_if_public(&methods, "main.W", true, "write", &at_depth(0));
    assert_eq!(exact_name, None);

    let source_matched =
        conformance_method_if_public(&methods, "main.W", false, "write", &at_depth(0));
    assert_eq!(source_matched, None);
}

#[test]
fn conformance_method_prefers_shallow_over_exact() {
    let mut methods = Methods::default();
    methods.insert("describe".into(), method(Visibility::Public));
    methods.insert("Describe".into(), method(Visibility::Public));
    let candidate = |name: &str| ConformanceCandidate::Resolved {
        depth: if name == "Describe" { 1 } else { 0 },
        owner: if name == "Describe" {
            "main.Base"
        } else {
            "main.Outer"
        }
        .into(),
        shadowed: false,
    };

    let shallow = conformance_method(&methods, "go:reg", true, "Describe", &candidate);
    assert_eq!(shallow.map(|(name, _)| name.as_str()), Some("describe"));

    let same_depth = conformance_method(&methods, "go:reg", true, "Describe", &at_depth(0));
    assert_eq!(same_depth.map(|(name, _)| name.as_str()), Some("Describe"));
}

#[test]
fn conformance_method_rejects_equal_depth_cross_owner_ambiguity() {
    let mut methods = Methods::default();
    methods.insert("get_item".into(), method(Visibility::Public));
    methods.insert("getItem".into(), method(Visibility::Public));
    let promoted = |name: &str| ConformanceCandidate::Resolved {
        depth: 1,
        owner: if name == "get_item" {
            "main.A"
        } else {
            "main.B"
        }
        .into(),
        shadowed: false,
    };

    let ambiguous = conformance_method(&methods, "go:reg", true, "GetItem", &promoted);
    assert_eq!(ambiguous, None);
}

#[test]
fn conformance_method_skips_field_shadowed_candidates() {
    let mut methods = Methods::default();
    methods.insert("getItem".into(), method(Visibility::Public));
    let shadowed = |_: &str| ConformanceCandidate::Resolved {
        depth: 1,
        owner: "main.Base".into(),
        shadowed: true,
    };

    let hidden = conformance_method(&methods, "go:reg", true, "GetItem", &shadowed);
    assert_eq!(hidden, None);
}

#[test]
fn conformance_method_gates_on_interface_kind() {
    let mut methods = Methods::default();
    methods.insert("run".into(), method(Visibility::Public));

    let public_lisette = conformance_method(&methods, "main.Runner", true, "Run", &at_depth(0));
    assert_eq!(public_lisette.map(|(name, _)| name.as_str()), Some("run"));

    let private_lisette = conformance_method(&methods, "main.Runner", false, "Run", &at_depth(0));
    assert_eq!(private_lisette, None);

    let prelude = conformance_method(&methods, "prelude.Runner", true, "Run", &at_depth(0));
    assert_eq!(prelude, None);
}

#[test]
fn enum_field_go_name_tuple_fields() {
    assert_eq!(
        enum_field_go_name("Click", "0", 0, EnumFieldShape::TupleSingle, "Event"),
        "Click"
    );
    assert_eq!(
        enum_field_go_name("Tag", "0", 0, EnumFieldShape::TupleSingle, "Event"),
        "EventTag_"
    );
    assert_eq!(
        enum_field_go_name("String", "0", 0, EnumFieldShape::TupleSingle, "Event"),
        "EventString_"
    );
    assert_eq!(
        enum_field_go_name("Click", "1", 1, EnumFieldShape::TupleMultiple, "Event"),
        "Click1"
    );
}
