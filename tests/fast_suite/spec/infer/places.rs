use crate::spec::infer::*;

const PRELUDE: &str = r#"
struct Foo { x: int }
impl Foo {
  fn bump(self: mut Ref<Foo>) { self.x += 1 }
  fn in_value(self) { IN_VALUE }
  fn in_ref(self: Ref<Foo>) { IN_REF }
  fn in_mut_ref(self: mut Ref<Foo>) { IN_MUT_REF }
}
struct Wrap { inner: Foo }
struct MutWrap { items: mut Slice<Foo> }
fn bazzle(f: mut Ref<Foo>) { f.x = 1 }
fn touch(items: mut Slice<Foo>) { items[0] = Foo { x: 1 } }
"#;

const RECEIVER_MARKERS: [&str; 3] = ["IN_VALUE", "IN_REF", "IN_MUT_REF"];

const FOO_PLACES: &[(&str, &str, &str)] = &[
    ("", "let p = Foo { x: 0 }", "p"),
    ("", "let mut p = Foo { x: 0 }", "p"),
    ("p: Foo", "", "p"),
    ("r: Ref<Foo>", "", "r.*"),
    ("r: mut Ref<Foo>", "", "r.*"),
    ("w: Ref<Wrap>", "", "w.inner"),
    ("w: mut Ref<Wrap>", "", "w.inner"),
    ("", "let w = Wrap { inner: Foo { x: 0 } }", "w.inner"),
    ("", "let mut w = Wrap { inner: Foo { x: 0 } }", "w.inner"),
    ("xs: Slice<Foo>", "", "xs[0]"),
    ("xs: mut Slice<Foo>", "", "xs[0]"),
    ("", "let xs = [Foo { x: 0 }]", "xs[0]"),
    ("", "let mut xs = [Foo { x: 0 }]", "xs[0]"),
    ("", "let xs: mut Slice<Foo> = [Foo { x: 0 }]", "xs[0]"),
    ("", "let a = Array.new<Foo, 2>()", "a[0]"),
    ("", "let mut a = Array.new<Foo, 2>()", "a[0]"),
    ("a: Array<Foo, 2>", "", "a[0]"),
    ("rows: mut Slice<Slice<Foo>>", "", "rows[0][0]"),
    ("rows: mut Slice<mut Slice<Foo>>", "", "rows[0][0]"),
    ("r: Ref<Slice<Foo>>", "", "r.*[0]"),
    ("w: MutWrap", "", "w.items[0]"),
    ("w: Ref<MutWrap>", "", "w.items[0]"),
    ("t: (Foo, int)", "", "t.0"),
    ("", "let mut t = (Foo { x: 0 }, 1)", "t.0"),
    ("", "let mut v = Foo { x: 0 }\n  let r = &v", "r.*"),
    ("", "let mut v = Foo { x: 0 }\n  let mut r = &v", "r.*"),
    ("", "let v = Foo { x: 0 }\n  let r = &v", "r.*"),
    ("xs: mut Slice<Foo>", "for e in xs {", "e"),
    ("xs: mut Slice<Foo>", "for mut e in xs {", "e"),
    ("", "let mut p = Foo { x: 0 }\n  let f = || {", "p"),
    ("", "let p = Foo { x: 0 }\n  let f = || {", "p"),
    ("r: Ref<Ref<Foo>>", "", "r.*.*"),
    ("xs: mut Slice<Foo>", "", "(xs[0])"),
];

const WRITES: &[&str] = &["{P}.x = 1", "{P}.x += 1", "{P}.bump()", "bazzle(&{P})"];

const SLICE_PLACES: &[(&str, &str, &str)] = &[
    ("xs: Slice<Foo>", "", "xs"),
    ("xs: mut Slice<Foo>", "", "xs"),
    ("", "let xs = [Foo { x: 0 }]", "xs"),
    ("", "let mut xs = [Foo { x: 0 }]", "xs"),
    ("", "let xs: mut Slice<Foo> = [Foo { x: 0 }]", "xs"),
    ("r: Ref<Slice<Foo>>", "", "r.*"),
    ("w: MutWrap", "", "w.items"),
    ("w: Ref<MutWrap>", "", "w.items"),
    ("rows: mut Slice<Slice<Foo>>", "", "rows[0]"),
    ("", "let xs = [Foo { x: 0 }]\n  let ys = xs", "ys"),
    ("", "let mut xs = [Foo { x: 0 }]\n  let ys = xs", "ys"),
    (
        "rows: mut Slice<mut Slice<Foo>>",
        "for row in rows {",
        "row",
    ),
    ("rows: mut Slice<Slice<Foo>>", "for row in rows {", "row"),
];

const SLICE_WRITES: &[&str] = &[
    "{P}[0] = Foo { x: 1 }",
    "{P}[0].x = 1",
    "{P}[0].bump()",
    "bazzle(&{P}[0])",
    "touch({P})",
];

fn error_codes(source_text: &str) -> Vec<String> {
    let mut codes: Vec<String> = infer(source_text)
        .errors
        .iter()
        .filter(|error| error.is_error())
        .map(|error| error.code_str().unwrap_or("<no code>").to_string())
        .collect();
    codes.sort();
    codes
}

fn prelude_with_receiver(marker: Option<&str>, body: &str) -> String {
    RECEIVER_MARKERS
        .iter()
        .fold(PRELUDE.to_string(), |text, other| {
            text.replace(other, if marker == Some(*other) { body } else { "" })
        })
}

fn function_body(setup: &str, write: &str) -> String {
    let opened = setup.matches('{').count() - setup.matches('}').count();
    let setup = if setup.is_empty() {
        String::new()
    } else {
        format!("{setup}\n  ")
    };
    format!("{setup}{write}\n  {}", "}".repeat(opened))
}

fn disagreement(place: &str, programs: Vec<(String, String)>) -> Option<String> {
    let answers: Vec<(String, Vec<String>)> = programs
        .into_iter()
        .map(|(write, program)| (write, error_codes(&program)))
        .collect();
    let rejected = answers
        .iter()
        .filter(|(_, codes)| !codes.is_empty())
        .count();
    if rejected == 0 || rejected == answers.len() {
        return None;
    }
    let lines: Vec<String> = answers
        .iter()
        .map(|(write, codes)| format!("    {write}: {codes:?}"))
        .collect();
    Some(format!("place `{place}`\n{}", lines.join("\n")))
}

#[test]
fn every_write_to_the_same_place_is_accepted_or_rejected_together() {
    let mut failures = Vec::new();
    let groups = [(FOO_PLACES, WRITES), (SLICE_PLACES, SLICE_WRITES)];
    for (parameters, setup, place, writes) in groups.iter().flat_map(|(places, writes)| {
        places
            .iter()
            .map(move |place| (place.0, place.1, place.2, *writes))
    }) {
        let programs = writes
            .iter()
            .map(|write| {
                let write = write.replace("{P}", place);
                let body = function_body(setup, &write);
                let program = format!(
                    "{}\nfn test({parameters}) {{\n  {body}\n}}\n",
                    prelude_with_receiver(None, "")
                );
                (write, program)
            })
            .collect();
        let label = format!("{parameters} {}", setup.replace('\n', ";"))
            .trim()
            .to_string();
        failures.extend(disagreement(&format!("{place}` after `{label}"), programs));
    }
    for (marker, place) in [
        ("IN_VALUE", "self"),
        ("IN_REF", "self.*"),
        ("IN_MUT_REF", "self.*"),
    ] {
        let programs = WRITES
            .iter()
            .map(|write| {
                let write = write.replace("{P}", place);
                (write.clone(), prelude_with_receiver(Some(marker), &write))
            })
            .collect();
        failures.extend(disagreement(&format!("{place}` in `{marker}"), programs));
    }
    assert!(
        failures.is_empty(),
        "{} place(s) accept some writes and reject others:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

const GO_SLOTS: &str = r#"
pub struct Node {
  pub Name: string,
}

pub struct Holder {
  pub Found: Option<Ref<Node>>,
  pub Nodes: Slice<Option<Ref<Node>>>,
  pub Name: string,
  pub Counts: Slice<int>,
  pub Inner: Node,
}

pub var Current: Option<Ref<Node>>
pub var Count: int
"#;

#[test]
fn references_to_converted_go_slots() {
    let header =
        "import \"go:example.com/slots\"\n\nfn main() {\n  let mut holder = slots.Holder { .. }\n";
    let cases = [
        ("let _ = &holder.Found", true),
        ("let _ = &holder.Nodes", true),
        ("let _ = &holder.Nodes[0]", true),
        ("let _ = &slots.Current", true),
        ("let _ = holder.Found.take()", true),
        ("let _ = slots.Current.take()", true),
        ("let _ = &holder.Name", false),
        ("let _ = &holder.Counts[0]", false),
        ("let _ = &holder.Inner.Name", false),
        ("let _ = &slots.Count", false),
        ("let _ = &holder", false),
        ("holder.Found = None", false),
        ("let _ = holder.Found.is_some()", false),
    ];
    for (statement, rejected) in cases {
        let input = format!("{header}  {statement}\n}}\n");
        let result = infer_with_go_typedefs(&input, &[("go:example.com/slots", GO_SLOTS)]);
        if rejected {
            result.assert_infer_code_once("converted_go_slot_reference");
        } else {
            result.assert_no_errors();
        }
    }
}

#[test]
fn map_operations_read_only_when_the_slot_value_is_needed() {
    let cases = [
        ("m[0] = &value", false),
        ("let _ = m[0]", true),
        ("let _ = &m[0]", true),
        ("m[0].* = 1", true),
        ("m[0] += 1", true),
    ];
    for (operation, reads) in cases {
        let result = infer(&format!(
            "fn f(m: mut Map<int, mut Ref<int>>) {{ let mut value = 0\n {operation} }}"
        ));
        if reads {
            let result = result.assert_infer_code_once("map_read_no_zero");
            if operation == "m[0] += 1" {
                result.assert_infer_code_once("type_mismatch");
            }
        } else {
            result.assert_no_errors();
        }
    }
}

#[test]
fn map_read_obligations_follow_later_inference_and_survive_speculation_once() {
    infer(
        "struct Box<T> { value: T }\n\
         fn f(value: Ref<int>) {\n\
           let mut m = Map.new()\n\
           let mut b = Box { value: m[0] }\n\
           m[1] = value\n\
           b.value = value\n\
         }",
    )
    .assert_infer_code_once("map_read_no_zero");
}
