use crate::lsp_harness::{TestClient, completion_labels};

const PRODUCTION: &str = "file:///attributes.lis";
const TEST: &str = "file:///attributes.test.lis";

fn position_of(source: &str, offset: usize) -> (u32, u32) {
    let before = &source[..offset];
    let line = before.matches('\n').count() as u32;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    let character = before[line_start..].encode_utf16().count() as u32;
    (line, character)
}

fn labels_at(source_with_cursor: &str, uri: &str) -> Vec<String> {
    let offset = source_with_cursor
        .find('|')
        .expect("test input needs a `|` cursor");
    let source = source_with_cursor.replacen('|', "", 1);
    let (line, character) = position_of(&source, offset);

    let mut client = TestClient::new();
    client.initialize();
    client.open(uri, &source);
    let labels = client
        .completion(uri, line, character)
        .map(|response| completion_labels(&response))
        .unwrap_or_default();
    client.shutdown();
    labels
}

fn assert_offers_no_attribute(source_with_cursor: &str) {
    let labels = labels_at(source_with_cursor, PRODUCTION);
    assert!(
        !["allow", "display", "tag"]
            .iter()
            .any(|name| labels.iter().any(|label| label == name)),
        "no attribute belongs here: {labels:?}"
    );
}

#[test]
fn top_level_struct_offers_serialization_tag_and_display() {
    let labels = labels_at("#[|\nstruct Point { x: int }", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(labels.contains(&"display".to_string()));
    assert!(labels.contains(&"equality".to_string()));
    assert!(labels.contains(&"tag".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
    assert!(labels.contains(&"allow".to_string()));
}

#[test]
fn top_level_enum_offers_iterate_display_and_json() {
    let labels = labels_at("#[|\nenum Direction { North, South }", PRODUCTION);
    assert!(labels.contains(&"iterate".to_string()));
    assert!(labels.contains(&"display".to_string()));
    assert!(labels.contains(&"equality".to_string()));
    assert!(labels.contains(&"json".to_string()));
    assert!(!labels.contains(&"xml".to_string()));
    assert!(!labels.contains(&"tag".to_string()));
    assert!(labels.contains(&"allow".to_string()));
}

#[test]
fn struct_field_offers_serialization_and_tag_not_display() {
    let labels = labels_at("struct S {\n  #[|\n  x: int\n}", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(labels.contains(&"tag".to_string()));
    assert!(!labels.contains(&"display".to_string()));
    assert!(!labels.contains(&"equality".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
    assert!(!labels.contains(&"allow".to_string()));
}

#[test]
fn method_in_impl_offers_allow_only() {
    let labels = labels_at("impl S {\n  #[|\n  fn run(self) {}\n}", PRODUCTION);
    assert_eq!(labels, vec!["allow".to_string()]);
}

#[test]
fn method_in_interface_offers_allow_only() {
    let labels = labels_at("interface I {\n  #[|\n  fn run()\n}", PRODUCTION);
    assert_eq!(labels, vec!["allow".to_string()]);
}

#[test]
fn top_level_fn_offers_allow_and_test() {
    let labels = labels_at("#[|\nfn run() {}", TEST);
    assert!(labels.contains(&"allow".to_string()), "got: {labels:?}");
    assert!(labels.contains(&"test".to_string()), "got: {labels:?}");
}

#[test]
fn top_level_fn_in_production_file_omits_test() {
    let labels = labels_at("#[|\nfn run() {}", PRODUCTION);
    assert!(labels.contains(&"allow".to_string()), "got: {labels:?}");
    assert!(!labels.contains(&"test".to_string()), "got: {labels:?}");
}

#[test]
fn interface_parent_embed_offers_nothing() {
    let labels = labels_at("interface Child {\n  #[|\n  embed Parent\n}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn comment_between_attribute_and_enum_resolves_target() {
    let labels = labels_at("#[|\n// note\nenum E { A }", PRODUCTION);
    assert!(labels.contains(&"iterate".to_string()));
    assert!(labels.contains(&"allow".to_string()));
}

#[test]
fn doc_comment_after_attribute_offers_nothing() {
    let labels = labels_at("#[|\n/// doc\nstruct S {}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn interface_pub_fn_offers_nothing() {
    let labels = labels_at("interface I {\n  #[|\n  pub fn run()\n}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn impl_pub_fn_offers_allow() {
    let labels = labels_at("impl S {\n  #[|\n  pub fn run(self) {}\n}", PRODUCTION);
    assert_eq!(labels, vec!["allow".to_string()]);
}

#[test]
fn interface_partial_pub_offers_nothing() {
    let labels = labels_at("interface I {\n  #[|\n  pub\n}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn attribute_arg_backtick_paren_resolves_target() {
    let labels = labels_at("#[|tag(`json:\")\"`)]\nstruct S { x: int }", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
    assert!(labels.contains(&"allow".to_string()));
}

#[test]
fn stacked_attribute_string_bracket_resolves_target() {
    let labels = labels_at("#[|\n#[json(\"x]\")]\nstruct S { x: int }", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
    assert!(labels.contains(&"allow".to_string()));
}

#[test]
fn function_params_offer_nothing() {
    let labels = labels_at("fn f(#[| x: int) {}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn tuple_struct_field_offers_nothing() {
    let labels = labels_at("struct S(#[| int)", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn method_param_offers_nothing() {
    let labels = labels_at("impl S {\n  fn m(#[| x: int) {}\n}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn enum_variant_position_offers_default() {
    let labels = labels_at("enum E {\n  #[|\n  A\n}", PRODUCTION);
    assert_eq!(labels, vec!["default".to_string()]);
}

#[test]
fn function_body_offers_nothing() {
    let labels = labels_at("fn main() {\n  #[|\n}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn function_body_inside_nested_block_offers_nothing() {
    let labels = labels_at("fn main() {\n  if true {\n    #[|\n  }\n}", PRODUCTION);
    assert!(labels.is_empty());
}

#[test]
fn unknown_top_level_target_offers_full_union() {
    let labels = labels_at("#[|", PRODUCTION);
    for expected in ["json", "display", "iterate", "allow", "tag"] {
        assert!(labels.contains(&expected.to_string()), "missing {expected}");
    }
}

#[test]
fn before_attribute_rejecting_declaration_offers_nothing() {
    for decl in ["interface S {}", "impl S {}", "const X = 1"] {
        let labels = labels_at(&format!("#[|\n{decl}"), PRODUCTION);
        assert!(
            labels.is_empty(),
            "expected nothing before `{decl}`, got {labels:?}"
        );
    }
}

#[test]
fn top_level_type_alias_offers_allow() {
    let labels = labels_at("#[|\ntype Alias = int", PRODUCTION);
    assert_eq!(labels, vec!["allow".to_string()]);
}

#[test]
fn partial_name_still_resolves_target() {
    let labels = labels_at("#[js|\nstruct Point { x: int }", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
}

#[test]
fn stacked_attributes_resolve_to_following_item() {
    let labels = labels_at("#[display]\n#[|\nstruct Point { x: int }", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
}

#[test]
fn pub_modifier_is_skipped() {
    let labels = labels_at("#[|\npub struct Point { x: int }", PRODUCTION);
    assert!(labels.contains(&"json".to_string()));
    assert!(!labels.contains(&"iterate".to_string()));
}

#[test]
fn not_in_attribute_position_yields_none() {
    assert_offers_no_attribute("let x = |5");
    assert_offers_no_attribute("fn main() { let y = |x }");
}

#[test]
fn hash_inside_string_is_not_an_attribute() {
    assert_offers_no_attribute("fn main() { let s = \"#[|\" }");
}

#[test]
fn closed_attribute_is_not_in_name_position() {
    assert_offers_no_attribute("#[json]|\nstruct Point { x: int }");
}

#[test]
fn cursor_in_argument_list_is_not_name_position() {
    assert_offers_no_attribute("struct S {\n  #[json(|\n  x: int\n}");
}
