use std::fs;

use lisette_lsp::protocol::{Hover, HoverContents, MarkedString, Position, Range, Url};

use crate::lsp_harness::{TestClient, cursor, cursors};
use crate::render::{Mark, assert_rendered, at, cursor_mark, frame};
use crate::{TEST_URI, geo_library_project};

fn marked_text(marked: &MarkedString) -> &str {
    match marked {
        MarkedString::String(text) => text,
        MarkedString::LanguageString(language) => &language.value,
    }
}

fn contents(hover: &Hover) -> String {
    match &hover.contents {
        HoverContents::Markup(markup) => markup.value.clone(),
        HoverContents::Scalar(marked) => marked_text(marked).to_string(),
        HoverContents::Array(marked) => marked
            .iter()
            .map(marked_text)
            .collect::<Vec<_>>()
            .join("\n\n"),
    }
}

fn render_hover(source: &str, position: Position, hover: Option<&Hover>) -> String {
    let Some(hover) = hover else {
        return frame(
            &format!("No hover at {}", at(position)),
            source,
            &[cursor_mark(position)],
        );
    };
    let text = contents(hover);
    let label = text
        .strip_prefix("```lisette\n")
        .and_then(|rest| rest.split_once("\n```"))
        .map_or("hover", |(ty, _)| ty);
    let range = hover.range.unwrap_or(Range {
        start: position,
        end: position,
    });
    let marks = [Mark { range, text: label }];
    format!(
        "{}\n{text}\n",
        frame(&format!("Hover at {}", at(position)), source, &marks)
    )
}

fn hovers(source: &str) -> String {
    let (text, positions) = cursors(source);
    let mut client = TestClient::new();
    client.initialize();
    client.open(TEST_URI, &text);
    let rendered = positions
        .into_iter()
        .map(|(line, character)| {
            let hover = client.hover(TEST_URI, line, character);
            render_hover(&text, Position { line, character }, hover.as_ref())
        })
        .collect::<Vec<_>>()
        .join("\n");
    client.shutdown();
    rendered
}

#[test]
fn hover_shows_function_type() {
    assert_rendered(
        "hover_shows_function_type",
        &hovers("fn ~add(x: int, y: int) -> int { x + y }"),
    );
}

#[test]
fn hover_on_callee_of_rejected_pipeline_step() {
    assert_rendered(
        "hover_on_callee_of_rejected_pipeline_step",
        &hovers("fn id(a: int) -> int { a } fn main() { let _ = 1 |> ~id? }"),
    );
}

#[test]
fn hover_shows_variable_type() {
    assert_rendered(
        "hover_shows_variable_type",
        &hovers("fn main() { let ~x = 42; x }"),
    );
}

#[test]
fn hover_shows_string_type() {
    assert_rendered(
        "hover_shows_string_type",
        &hovers("fn main() { let ~s = \"hello\"; s }"),
    );
}

#[test]
fn hover_on_tuple_binding_shows_element_type() {
    assert_rendered(
        "hover_on_tuple_binding_shows_element_type",
        &hovers("fn main() { let (a, ~b) = (1, \"hi\"); b }"),
    );
}

#[test]
fn hover_on_varargs_param_in_body_shows_a_slice() {
    assert_rendered(
        "hover_on_varargs_param_in_body_shows_a_slice",
        &hovers(
            "\
fn f(xs: VarArgs<int>) -> int {
  ~xs.length()
}

fn main() {
  let _ = f(1, 2)
}",
        ),
    );
}

#[test]
fn hover_on_rest_capture_shows_the_rest_type() {
    assert_rendered(
        "hover_on_rest_capture_shows_the_rest_type",
        &hovers(
            "\
fn f(xs: Array<int, 3>) -> int {
  let [_, .. as ~rest] = xs
  rest[0]
}",
        ),
    );
}

#[test]
fn hover_on_explicit_type_arg_call_shows_substituted_signature() {
    assert_rendered(
        "hover_on_explicit_type_arg_call_shows_substituted_signature",
        &hovers(
            "\
fn f<T>(xs: VarArgs<T>) {}

fn main() {
  ~f<Option<int>>()
}",
        ),
    );
}

#[test]
fn hover_on_function_name_works() {
    assert_rendered("hover_on_function_name_works", &hovers("fn m~ain() { 1 }"));
}

#[test]
fn hover_on_type_alias_name_shows_target() {
    assert_rendered(
        "hover_on_type_alias_name_shows_target",
        &hovers("type ~K = int"),
    );
}

#[test]
fn hover_on_struct_name_shows_type() {
    assert_rendered(
        "hover_on_struct_name_shows_type",
        &hovers("struct Po~int { x: int, y: int }"),
    );
}

#[test]
fn hover_on_enum_name_shows_type() {
    assert_rendered(
        "hover_on_enum_name_shows_type",
        &hovers("enum Co~lor { Red, Green, Blue }"),
    );
}

#[test]
fn hover_on_interface_name_shows_type() {
    assert_rendered(
        "hover_on_interface_name_shows_type",
        &hovers("interface Fo~o { fn bar() -> int }"),
    );
}

#[test]
fn hover_on_alias_target_primitive() {
    assert_rendered("hover_on_alias_target_primitive", &hovers("type K = i~nt"));
}

#[test]
fn hover_on_alias_target_in_function_type() {
    assert_rendered(
        "hover_on_alias_target_in_function_type",
        &hovers("type Handler = fn(i~nt) -> s~tring"),
    );
}

#[test]
fn hover_on_alias_target_in_tuple_type() {
    assert_rendered(
        "hover_on_alias_target_in_tuple_type",
        &hovers("type Pair = (int, s~tring)"),
    );
}

#[test]
fn hover_on_alias_target_generic_arg() {
    assert_rendered(
        "hover_on_alias_target_generic_arg",
        &hovers("type Ints = Slice<i~nt>"),
    );
}

#[test]
fn hover_on_alias_target_generic_head() {
    assert_rendered(
        "hover_on_alias_target_generic_head",
        &hovers("type Ints = S~lice<int>"),
    );
}

#[test]
fn hover_on_function_return_annotation() {
    assert_rendered(
        "hover_on_function_return_annotation",
        &hovers("fn make() -> s~tring { \"hi\" }"),
    );
}

#[test]
fn hover_on_function_param_annotation() {
    assert_rendered(
        "hover_on_function_param_annotation",
        &hovers("fn add(x: i~nt) -> string { \"hi\" }"),
    );
}

#[test]
fn hover_on_param_annotation_excludes_function_doc() {
    assert_rendered(
        "hover_on_param_annotation_excludes_function_doc",
        &hovers(
            "\
/// Adds two ints
fn add(x: i~nt) -> string { \"hi\" }",
        ),
    );
}

#[test]
fn hover_on_function_name_includes_doc() {
    assert_rendered(
        "hover_on_function_name_includes_doc",
        &hovers(
            "\
/// Adds two ints
fn ~add(x: int) -> string { \"hi\" }",
        ),
    );
}

#[test]
fn hover_enum_variant_shows_type() {
    assert_rendered(
        "hover_enum_variant_shows_type",
        &hovers(
            "\
enum Color { Red, Green, Blue }
fn main() {
  let ~c = Color.Red
}",
        ),
    );
}

#[test]
fn hover_match_arm_binding_shows_type() {
    assert_rendered(
        "hover_match_arm_binding_shows_type",
        &hovers(
            "\
fn main() {
  let opt: Option<int> = Some(42)
  match opt {
    Some(~val) => val + 1,
    None => 0,
  }
}",
        ),
    );
}

#[test]
fn hover_match_option_binding_shows_inner_type() {
    assert_rendered(
        "hover_match_option_binding_shows_inner_type",
        &hovers(
            "\
fn main() {
  let opt: Option<string> = Some(\"hello\")
  match opt {
    Some(~val) => val,
    None => \"\",
  }
}",
        ),
    );
}

#[test]
fn hover_if_let_does_not_crash() {
    assert_rendered(
        "hover_if_let_does_not_crash",
        &hovers(
            "\
fn m~ain() {
  let opt: Option<string> = Some(\"hello\")
  if let Some(v~al) = opt {
    val
  }
}",
        ),
    );
}

#[test]
fn hover_match_struct_destructuring_shows_type() {
    assert_rendered(
        "hover_match_struct_destructuring_shows_type",
        &hovers(
            "\
struct Point { x: int, y: int }
fn main() {
  let p = Point { x: 1, y: 2 }
  match p {
    Point { ~x, y } => x + y,
  }
}",
        ),
    );
}

#[test]
fn hover_match_arm_enum_variant_shows_enum_type() {
    assert_rendered(
        "hover_match_arm_enum_variant_shows_enum_type",
        &hovers(
            "\
enum Color { Red, Green, Blue(string) }
fn main() {
  let c: Color = Color.Green
  match c {
    Co~lor.Red => 0,
    Color.Green => 1,
    Co~lor.Blue(_) => 2,
  }
}",
        ),
    );
}

#[test]
fn hover_match_arm_literal_pattern_shows_type() {
    assert_rendered(
        "hover_match_arm_literal_pattern_shows_type",
        &hovers(
            "\
fn main() {
  let x = 1
  match x {
    ~1 => 10,
    2 => 20,
    ~_ => 0,
  }
}",
        ),
    );
}

#[test]
fn recovery_placeholder_binding_has_no_hover_type() {
    assert_rendered(
        "recovery_placeholder_binding_has_no_hover_type",
        &hovers("fn main() { let ~bad = @ }"),
    );
}

#[test]
fn stress_hover_on_impl_method_self() {
    assert_rendered(
        "stress_hover_on_impl_method_self",
        &hovers(
            "\
struct Point { x: int, y: int }
impl Point {
  fn sum(self) -> int { ~self.x + s~elf.y }
}",
        ),
    );
}

#[test]
fn stress_rename_empty_name() {
    assert_rendered(
        "stress_rename_empty_name",
        &hovers("fn m~ain() { let x = 1; x }"),
    );
}

#[test]
fn stress_rename_to_special_characters() {
    assert_rendered(
        "stress_rename_to_special_characters",
        &hovers("fn m~ain() { let x = 1; x }"),
    );
}

#[test]
fn stress_hover_on_expression_values() {
    assert_rendered(
        "stress_hover_on_expression_values",
        &hovers(
            "\
fn main() {
  let ~a = if true { 1 } else { 2 }
  let ~b = match a {
    1 => \"one\",
    _ => \"other\",
  }
  let ~c = {
    let tmp = 42
    tmp + 1
  }
  a + c
}",
        ),
    );
}

#[test]
fn hover_match_arm_payload_binding_type() {
    assert_rendered(
        "hover_match_arm_payload_binding_type",
        &hovers(
            "\
enum Wrapper { Val(string) }
fn extract(w: Wrapper) -> string {
  match w {
    Wrapper.Val(~inner) => inner,
  }
}",
        ),
    );
}

#[test]
fn hover_struct_call_field() {
    assert_rendered(
        "hover_struct_call_field",
        &hovers(
            "\
struct Point { x: int, y: int }
fn main() { Point { ~x: 1, y: 2 } }",
        ),
    );
}

#[test]
fn hover_struct_field_in_definition() {
    assert_rendered(
        "hover_struct_field_in_definition",
        &hovers(
            "\
struct Point {
  pub x: int,
  pub ~y: string,
}

fn main() {
  let p = Point { x: 1, y: \"hi\" }
}",
        ),
    );
}

#[test]
fn hover_match_tuple_binding_shows_element_type() {
    assert_rendered(
        "hover_match_tuple_binding_shows_element_type",
        &hovers("fn pick(p: (int, string)) -> int { match p { (~a, b) => a } }"),
    );
}

#[test]
fn hover_on_array_size_constant_shows_its_type() {
    assert_rendered(
        "hover_on_array_size_constant_shows_its_type",
        &hovers(
            "\
const SIZE = 3
fn take(xs: Array<int, ~SIZE>) -> int { xs.length() }",
        ),
    );
}

#[test]
fn hover_promoted_method_shows_type() {
    assert_rendered(
        "hover_promoted_method_shows_type",
        &hovers(
            "\
struct Base {
  pub id: int,
}
impl Base {
  pub fn describe(self) -> string { \"b\" }
}
struct Wrapper {
  embed Base,
}
fn use_method(w: Wrapper) -> string {
  w.de~scribe()
}",
        ),
    );
}

#[test]
fn stress_hover_on_all_literal_types() {
    assert_rendered(
        "stress_hover_on_all_literal_types",
        &hovers(
            "\
fn main() {
  let ~a = 42
  let ~b = 3.14
  let ~c = true
  let ~d = \"hello\"
  let ~e = 'x'
  let f = [1, 2, 3]
  let g = (1, \"two\", true)
  a
}",
        ),
    );
}

fn hover_in_main_of_project(package: &str, typedef: &str, main: &str) -> String {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("src");
    fs::write(directory.path().join("lisette.toml"), "").unwrap();
    fs::create_dir_all(source.join(package)).unwrap();
    fs::write(source.join(package).join(format!("{package}.lis")), typedef).unwrap();
    let (content, line, character) = cursor(main);
    fs::write(source.join("main.lis"), &content).unwrap();

    let mut client = TestClient::new();
    client.initialize_with_root(directory.path());
    let uri = Url::from_file_path(source.join("main.lis"))
        .unwrap()
        .to_string();
    client.open(&uri, &content);
    let hover = client.hover(&uri, line, character);
    client.shutdown();
    render_hover(&content, Position { line, character }, hover.as_ref())
}

#[test]
fn hover_on_alias_target_qualified() {
    assert_rendered(
        "hover_on_alias_target_qualified",
        &hover_in_main_of_project(
            "response",
            "pub enum Code { Ok, Err }",
            "import \"response\"\n\ntype Code = response.C~ode\n",
        ),
    );
}

#[test]
fn hover_on_function_qualified_return_annotation() {
    assert_rendered(
        "hover_on_function_qualified_return_annotation",
        &hover_in_main_of_project(
            "http",
            "pub struct HandlerFunc { name: string }",
            "import \"http\"\n\nfn handle() -> http.Hand~lerFunc { http.HandlerFunc { name: \"\" } }\n",
        ),
    );
}

#[test]
fn external_test_root_namespace_hover_shows_root() {
    let (_directory, root) = geo_library_project();
    let (content, line, character) =
        cursor("import \"root\"\n\n#[test]\nfn t() {\n  assert ~root.distance(2, 9) == 11\n}\n");
    let test_path = root.join("tests/api.test.lis");
    fs::write(&test_path, &content).unwrap();

    let mut client = TestClient::new();
    client.initialize_with_root(&root);
    let uri = Url::from_file_path(&test_path).unwrap().to_string();
    client.open(&uri, &content);
    let _ = client.await_diagnostics_for(&uri);
    let hover = client.hover(&uri, line, character);
    client.shutdown();
    assert_rendered(
        "external_test_root_namespace_hover_shows_root",
        &render_hover(&content, Position { line, character }, hover.as_ref()),
    );
}

#[test]
fn hover_on_parameters_of_a_lambda_and_a_function() {
    assert_rendered(
        "hover_on_parameters_of_a_lambda_and_a_function",
        &hovers(
            "\
fn apply(~count: int, f: fn(int) -> int) -> int { f(count) }
fn main() {
  let _ = apply(1, |~x: int| -> int { x + 1 })
}",
        ),
    );
}

#[test]
fn hover_on_a_pattern_in_if_let_and_while_let() {
    assert_rendered(
        "hover_on_a_pattern_in_if_let_and_while_let",
        &hovers(
            "\
fn main() {
  let opt: Option<int> = Some(1)
  if let ~Some(value) = opt {
    let _ = value
  }
  let mut next: Option<string> = Some(\"a\")
  while let So~me(text) = next {
    let _ = text
    next = None
  }
}",
        ),
    );
}

#[test]
fn hover_on_a_field_name_in_a_struct_literal() {
    assert_rendered(
        "hover_on_a_field_name_in_a_struct_literal",
        &hovers(
            "\
struct Point { x: int, label: string }
fn main() {
  let _ = Point { x: 1, la~bel: \"origin\" }
}",
        ),
    );
}

#[test]
fn hover_shows_docs_of_fields_variants_and_constants() {
    assert_rendered(
        "hover_shows_docs_of_fields_variants_and_constants",
        &hovers(
            "\
/// A point on a plane
struct Point {
  /// Distance from the left
  ~x: int,
}
/// A direction
enum Direction {
  /// Towards the top
  ~Up,
  Down,
}
/// The largest count
const ~LIMIT = 10
/// A plain alias
type ~Count = int
/// Something with a name
interface ~Named { fn name(self) -> string }",
        ),
    );
}

#[test]
fn hover_on_a_use_shows_the_doc_of_its_definition() {
    assert_rendered(
        "hover_on_a_use_shows_the_doc_of_its_definition",
        &hovers(
            "\
/// Doubles a number
fn double(n: int) -> int { n * 2 }
/// The largest count
const LIMIT = 10
/// A direction
enum Direction {
  /// Towards the top
  Up,
}
fn main() {
  let _ = ~double(~LIMIT)
  let _ = Direction.~Up
}",
        ),
    );
}

#[test]
fn hover_on_a_binding_with_an_unresolved_type_shows_nothing() {
    assert_rendered(
        "hover_on_a_binding_with_an_unresolved_type_shows_nothing",
        &hovers("fn main() { let f = |~y| 1 }"),
    );
}
