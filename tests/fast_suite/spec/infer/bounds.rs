use crate::spec::infer::*;

const DEFINITIONS: &str = r#"
interface Show {
  fn show() -> string
}

struct B<T: Show> {
  x: T,
}

struct K<T: Comparable> {
  x: T,
}

struct Plain {}

struct P<V> {
  v: V,
}

interface J<V> {
  fn j() -> V
}

fn h<W>() -> int {
  0
}
"#;

const ARGUMENTS: &[(&str, &str, &[&str])] = &[
    ("B<Plain>", "", &["infer.interface_not_implemented"]),
    ("K<Slice<int>>", "", &["infer.not_comparable_bound"]),
    ("B<U>", "U", &["infer.missing_transitive_bound"]),
    ("K<U>", "U", &["infer.missing_transitive_bound"]),
    ("B<U>", "U: Show", &[]),
    ("K<U>", "U: Comparable", &[]),
    (
        "K<Slice<U>>",
        "U: Comparable",
        &["infer.not_comparable_bound"],
    ),
];

const POSITIONS: &[&str] = &[
    "fn f{G}(b: {T}) {}",
    "fn f{G}() -> {T} {\n  panic(\"\")\n}",
    "fn f{G}(b: Slice<{T}>) {}",
    "fn f{G}(g: fn({T}) -> int) {}",
    "fn f{G}(t: ({T}, int)) {}",
    "fn f<{U}X: J<{T}>>() {}",
    "struct S{G} {\n  b: {T},\n}",
    "struct S{G}({T})",
    "enum E{G} {\n  A({T}),\n}",
    "enum E{G} {\n  A { b: {T} },\n}",
    "type A{G} = Option<{T}>",
    "interface I{G} {\n  fn m(b: {T})\n}",
    "struct Q{G} {}\n\nimpl{G} Q{A} {\n  fn m(self, b: {T}) {}\n}",
    "impl Plain {\n  fn m{G}(self, b: {T}) {}\n}",
    "impl{G} P<{T}> {\n  fn m(self) {}\n}",
    "fn f{G}() {\n  let x: Option<{T}> = None\n  let _ = x\n}",
    "fn f{G}() {\n  let g = |b: {T}| 1\n  let _ = g\n}",
    "fn f{G}() {\n  let g = || -> Option<{T}> { None }\n  let _ = g\n}",
    "fn f{G}() {\n  let _ = h<{T}>()\n}",
    "fn f{G}(m: Map<string, {T}>) {}",
    "fn f{G}(c: Channel<{T}>) {}",
];

fn infer_codes(position: &str, argument: &str, parameter: &str) -> Vec<String> {
    let (generics, arguments, leading) = if parameter.is_empty() {
        (String::new(), String::new(), String::new())
    } else {
        (
            format!("<{parameter}>"),
            "<U>".to_string(),
            format!("{parameter}, "),
        )
    };
    let declaration = position
        .replace("{T}", argument)
        .replace("{G}", &generics)
        .replace("{A}", &arguments)
        .replace("{U}", &leading);
    let source = format!("{DEFINITIONS}\n{declaration}\n\nfn main() {{}}\n");
    let mut codes: Vec<String> = infer(&source)
        .errors
        .iter()
        .filter_map(|error| error.code_str())
        .filter(|code| code.starts_with("infer."))
        .map(str::to_string)
        .collect();
    codes.sort();
    codes
}

#[test]
fn a_bound_is_checked_once_in_every_position_where_a_type_is_written() {
    let mut failures = Vec::new();
    for position in POSITIONS {
        for (argument, parameter, expected) in ARGUMENTS {
            let codes = infer_codes(position, argument, parameter);
            if codes != *expected {
                failures.push(format!("{argument} in `{position}`: {codes:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
