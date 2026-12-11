use std::fmt::Write;
use std::fs;

use lisette_lsp::protocol::*;

use crate::lsp_harness::{TestClient, apply_edits, completion_items, cursor};
use crate::render::{Mark, assert_rendered, at, cursor_mark, frame};
use crate::{GO_LIB, TEST_URI, go_lib_manifest, write_go_lib_typedef};

fn kind_name(kind: CompletionItemKind) -> String {
    let names = [
        (CompletionItemKind::METHOD, "method"),
        (CompletionItemKind::FUNCTION, "function"),
        (CompletionItemKind::FIELD, "field"),
        (CompletionItemKind::VARIABLE, "variable"),
        (CompletionItemKind::CLASS, "class"),
        (CompletionItemKind::INTERFACE, "interface"),
        (CompletionItemKind::MODULE, "module"),
        (CompletionItemKind::CONSTANT, "constant"),
        (CompletionItemKind::STRUCT, "struct"),
        (CompletionItemKind::ENUM, "enum"),
        (CompletionItemKind::KEYWORD, "keyword"),
        (CompletionItemKind::ENUM_MEMBER, "enum member"),
        (CompletionItemKind::TYPE_PARAMETER, "type parameter"),
    ];
    names
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or_else(|| format!("{kind:?}"), |(_, name)| (*name).to_string())
}

fn render_edit(edit: &TextEdit) -> String {
    let Range { start, end } = edit.range;
    format!(
        "{}:{}-{}:{} {:?}",
        start.line, start.character, end.line, end.character, edit.new_text
    )
}

fn render_item(item: &CompletionItem) -> String {
    let mut rendered = format!("{}\n", item.label);
    if let Some(kind) = item.kind {
        writeln!(rendered, "  kind: {}", kind_name(kind)).unwrap();
    }
    let fields = [
        ("detail", &item.detail),
        ("sort_text", &item.sort_text),
        ("filter_text", &item.filter_text),
        ("insert_text", &item.insert_text),
    ];
    for (name, value) in fields {
        if let Some(value) = value {
            writeln!(rendered, "  {name}: {value}").unwrap();
        }
    }
    if let Some(documentation) = &item.documentation {
        let text = documentation
            .get("value")
            .and_then(|value| value.as_str())
            .map_or_else(|| documentation.to_string(), str::to_string);
        writeln!(rendered, "  documentation: {text:?}").unwrap();
    }
    if let Some(text_edit) = &item.text_edit {
        writeln!(rendered, "  text_edit: {text_edit}").unwrap();
    }
    for edit in item.additional_text_edits.iter().flatten() {
        writeln!(rendered, "  additional edit: {}", render_edit(edit)).unwrap();
    }
    rendered
}

fn completions(source: &str, keep: impl Fn(&CompletionItem) -> bool) -> String {
    let (text, line, character) = cursor(source);
    let mut client = TestClient::new();
    client.initialize();
    client.open(TEST_URI, &text);
    let response = client
        .completion(TEST_URI, line, character)
        .expect("the cursor position should have completions");

    let position = Position { line, character };
    let mut rendered = frame(
        &format!("Completions at {}", at(position)),
        &text,
        &[cursor_mark(position)],
    );
    rendered.push('\n');
    for item in completion_items(&response).iter().filter(|item| keep(item)) {
        rendered.push_str(&render_item(item));
    }
    rendered
}

fn code_actions(source: &str) -> String {
    let (text, line, character) = cursor(source);
    let mut client = TestClient::new();
    client.initialize();
    client.open(TEST_URI, &text);
    client.await_diagnostics();
    let actions = client
        .code_action(TEST_URI, (line, character), (line, character))
        .expect("the cursor position should have code actions");

    let position = Position { line, character };
    let mut rendered = String::new();
    for action in actions {
        let CodeActionOrCommand::CodeAction(action) = action else {
            panic!("a code action should not be a bare command");
        };
        let marks: Vec<Mark<'_>> = action
            .diagnostics
            .iter()
            .flatten()
            .map(|diagnostic| Mark {
                range: diagnostic.range,
                text: &diagnostic.message,
            })
            .collect();
        let title = format!("{} at {}", action.title, at(position));
        if marks.is_empty() {
            rendered.push_str(&frame(&title, &text, &[cursor_mark(position)]));
        } else {
            rendered.push_str(&frame(&title, &text, &marks));
        }
        writeln!(rendered, "\nkind: {:?}", action.kind).unwrap();
        writeln!(rendered, "preferred: {:?}", action.is_preferred).unwrap();
        let changes = action
            .edit
            .and_then(|edit| edit.changes)
            .expect("a code action should carry its edits");
        #[expect(clippy::iter_over_hash_type)]
        for (uri, edits) in changes {
            assert_eq!(
                uri.as_str(),
                TEST_URI,
                "the edits should target the open file"
            );
            rendered.push_str("after:\n");
            rendered.push_str(&apply_edits(&text, &edits));
        }
    }
    rendered
}

#[test]
fn completion_on_an_instance_shows_methods_fields_and_promoted_members() {
    let source = "\
struct Base { pub id: int }
impl Base {
  pub fn describe(self) -> string { \"base\" }
}
struct Point { embed Base, pub x: int, pub y: int }
impl Point {
  pub fn norm(self) -> int { self.x + self.y }
}
fn show(point: Point) {
  point.~
}";
    assert_rendered("completion_on_an_instance", &completions(source, |_| true));
}

#[test]
fn completion_in_a_struct_literal_shows_the_missing_fields() {
    let source = "\
struct Point { pub x: int, pub y: int, pub label: string }
fn main() {
  let point = Point { x: 1, ~ }
}";
    assert_rendered(
        "completion_in_a_struct_literal",
        &completions(source, |_| true),
    );
}

#[test]
fn completion_in_an_enum_variant_literal_shows_the_variant_fields() {
    let source = "\
enum Shape {
  Circle { radius: float64 },
  Rect { width: float64, height: float64 },
}
fn main() {
  let shape = Shape.Rect { ~ }
}";
    assert_rendered(
        "completion_in_an_enum_variant_literal",
        &completions(source, |_| true),
    );
}

#[test]
fn completion_on_a_type_shows_its_static_methods() {
    let source = "\
struct Point { pub x: int, pub y: int }
impl Point {
  pub fn origin() -> Point { Point { x: 0, y: 0 } }
  pub fn norm(self) -> int { self.x + self.y }
}
fn main() {
  let _ = Point.~
}";
    assert_rendered("completion_on_a_type", &completions(source, |_| true));
}

#[test]
fn completion_on_an_enum_shows_its_variants() {
    let source = "\
enum Color { Red, Green, Custom(int, int, int) }
fn main() {
  let _ = Color.~
}";
    assert_rendered("completion_on_an_enum", &completions(source, |_| true));
}

#[test]
fn completion_on_an_imported_go_package_shows_its_members() {
    let source = "\
import \"go:strings\"

fn main() {
  let _ = strings.~
}";
    assert_rendered(
        "completion_on_an_imported_go_package",
        &completions(source, |item| item.label.starts_with("Contains")),
    );
}

#[test]
fn completion_in_an_attribute_on_a_struct_shows_the_attributes() {
    let source = "\
#[~
struct Point { pub x: int }";
    assert_rendered(
        "completion_in_an_attribute_on_a_struct",
        &completions(source, |_| true),
    );
}

#[test]
fn completion_above_a_line_that_starts_with_a_multi_byte_character() {
    let source = "\
struct Point { pub x: int }
fn show(point: Point, éclair: Point) -> int {
  let total = point.~
éclair.x
}";
    assert_rendered(
        "completion_above_a_multi_byte_line_start",
        &completions(source, |_| true),
    );
}

#[test]
fn completion_on_a_line_that_starts_with_a_multi_byte_character() {
    let source = "\
struct Point { pub x: int }
fn show(éclair: Point) -> int {
éclair.~
}";
    assert_rendered(
        "completion_on_a_multi_byte_line_start",
        &completions(source, |_| true),
    );
}

#[test]
fn completion_in_a_body_shows_the_names_in_scope() {
    let source = "\
import \"go:strings\"

const LIMIT: int = 10
struct Point { pub x: int }
enum Color { Red }
interface Shape { fn area() -> float64 }
fn helper(count: int) -> int { count }
fn main() {
  let local = 1
  ~
}";
    assert_rendered(
        "completion_in_a_body",
        &completions(source, |item| {
            [
                "strings", "LIMIT", "Point", "Color", "Shape", "helper", "main", "local", "Some",
                "panic", "match",
            ]
            .contains(&item.label.as_str())
        }),
    );
}

#[test]
fn completion_of_an_unimported_go_package_adds_its_import() {
    let source = "\
fn main() {
  let name = \"lis\"
  let _ = strings.Con~
}";
    let (text, line, character) = cursor(source);
    let mut client = TestClient::new();
    client.initialize();
    client.open(TEST_URI, &text);
    let response = client
        .completion(TEST_URI, line, character)
        .expect("the package's members should complete");
    let item = completion_items(&response)
        .iter()
        .find(|item| item.label == "Contains")
        .expect("the package's member should complete");

    let position = Position { line, character };
    let mut rendered = frame(
        &format!("Completion at {}", at(position)),
        &text,
        &[cursor_mark(position)],
    );
    rendered.push('\n');
    rendered.push_str(&render_item(item));
    rendered.push_str("after:\n");
    let text_edit: TextEdit = serde_json::from_value(
        item.text_edit
            .clone()
            .expect("the member should replace the typed prefix"),
    )
    .unwrap();
    let mut edits = vec![text_edit];
    edits.extend(item.additional_text_edits.iter().flatten().cloned());
    rendered.push_str(&apply_edits(&text, &edits));
    assert_rendered("completion_of_an_unimported_go_package", &rendered);
}

#[test]
fn completion_of_a_package_name_shows_the_packages() {
    let source = "\
fn main() {
  let _ = strin~
}";
    assert_rendered(
        "completion_of_a_package_name",
        &completions(source, |item| item.label.starts_with("strin")),
    );
}

#[test]
fn code_action_applies_the_suggested_fix() {
    let source = "\
fn main() {
  let x = true
  let _ = x =~= true
}";
    assert_rendered("code_action_suggested_fix", &code_actions(source));
}

#[test]
fn initialize_announces_the_server_capabilities() {
    let mut client = TestClient::new();
    let result = client.initialize();
    let rendered = serde_json::to_string_pretty(&result.capabilities).unwrap();
    assert_rendered("initialize_capabilities", &rendered);
}

#[test]
fn completion_on_an_unimported_package_shows_each_kind_of_public_member() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("lisette.toml"), go_lib_manifest(GO_LIB)).unwrap();
    write_go_lib_typedef(
        root,
        "\
pub fn DoStuff(n: int) -> int
pub struct Client {
  pub Timeout: int,
}
pub enum Mode { Fast, Slow }
pub interface Runner {
  fn Run() -> int
}
pub type Duration = int
pub var Default: int
pub const Limit = 10
fn hidden() -> int
",
    );
    let src = root.join("src");
    fs::create_dir_all(&src).unwrap();
    let (content, line, character) = cursor("fn main() {\n  let n = lib.~\n}\n");
    let main_path = src.join("main.lis");
    fs::write(&main_path, &content).unwrap();

    let mut client = TestClient::new();
    client.initialize_with_root(root);
    let main_uri = Url::from_file_path(&main_path).unwrap().to_string();
    client.open(&main_uri, &content);
    let response = client
        .completion(&main_uri, line, character)
        .expect("the package's members should complete");

    let position = Position { line, character };
    let mut rendered = frame(
        &format!("Completions at {}", at(position)),
        &content,
        &[cursor_mark(position)],
    );
    rendered.push('\n');
    for item in completion_items(&response) {
        rendered.push_str(&render_item(item));
    }
    assert_rendered("completion_on_an_unimported_package", &rendered);
}
