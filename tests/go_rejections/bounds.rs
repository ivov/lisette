use std::collections::HashMap;

use rayon::prelude::*;

use crate::{Case, Compiled, Family, GoFiles, Intended, compile_case};

const HOLD_NO_INTERFACE: &[&str] = &[
    "int/",
    "int8/",
    "uint64/",
    "uintptr/",
    "float64/",
    "complex128/",
    "string/",
    "bool/",
    "rune/",
    "byte/",
    "N/",
    "NS/",
    "NF/",
    "P/",
    "Q/",
    "G<",
    "E/",
    "EP/",
    "S/",
    "PR/",
    "AI/",
    "AQ/",
    "AS/",
    "ARI/",
    "Ref<",
    "Slice<",
    "Map<",
    "Array<",
    "Option<",
    "(int,",
    "fn()->int/",
    "U/",
    "U:Comparable/",
    "U:Ordered/",
];

pub const FAMILY: Family = Family {
    name: "bounds",
    intended: &[
        Intended {
            code: "infer.not_comparable_bound",
            except: HOLD_NO_INTERFACE,
        },
        Intended {
            code: "infer.impl_bound_strengthens_type",
            except: &[],
        },
    ],
};

const DECLARATIONS: &str = "struct N(int)
struct NS(string)
struct NF(float64)
struct P { x: int }
struct Q { xs: Slice<int> }
struct G<T> { x: T }
enum E { A, B }
enum EP { A(int), B }
type AI = int
type AQ = Q
type AS = S
type ARI = Ref<int>
interface I {
  fn m() -> int
}
struct S { x: int }
impl S {
  fn m(self) -> int {
    self.x
  }
}
struct PR { x: int }
impl PR {
  fn m(self: Ref<PR>) -> int {
    self.x
  }
}

fn keep<K: Ordered>(k: K) -> K {
  k
}
";

const ARGUMENTS: &[(&str, Option<&str>)] = &[
    ("int", None),
    ("int8", None),
    ("uint64", None),
    ("uintptr", None),
    ("float64", None),
    ("complex128", None),
    ("string", None),
    ("bool", None),
    ("rune", None),
    ("byte", None),
    ("N", None),
    ("NS", None),
    ("NF", None),
    ("P", None),
    ("Q", None),
    ("G<int>", None),
    ("G<Slice<int>>", None),
    ("E", None),
    ("EP", None),
    ("S", None),
    ("PR", None),
    ("AI", None),
    ("AQ", None),
    ("AS", None),
    ("ARI", None),
    ("Ref<int>", None),
    ("Ref<Q>", None),
    ("Ref<S>", None),
    ("Ref<PR>", None),
    ("Slice<int>", None),
    ("Map<string, int>", None),
    ("Array<int, 2>", None),
    ("Array<Slice<int>, 2>", None),
    ("Option<int>", None),
    ("Option<Slice<int>>", None),
    ("(int, int)", None),
    ("(int, Slice<int>)", None),
    ("fn() -> int", None),
    ("Result<int, error>", None),
    ("I", None),
    ("Unknown", None),
    ("error", None),
    ("U", Some("")),
    ("U", Some("Comparable")),
    ("U", Some("Ordered")),
    ("U", Some("I")),
];
const BOUNDS: &[(&str, &str)] = &[
    ("Comparable", "comparable"),
    ("Ordered", "cmp.Ordered"),
    ("I", "I"),
];
const POSITIONS: &[&str] = &["call", "annotation", "alias", "field", "receiver"];

fn label(argument: &(&str, Option<&str>)) -> String {
    match argument {
        (_, Some("")) => "U".to_string(),
        (_, Some(bound)) => format!("U:{bound}"),
        (ty, None) => ty.replace(' ', ""),
    }
}

fn program(argument: &(&str, Option<&str>), bound: Option<&str>, position: &str) -> String {
    let (ty, parameter_bound) = *argument;
    let bound = bound.map(|bound| format!(": {bound}")).unwrap_or_default();
    let generics = match parameter_bound {
        None => String::new(),
        Some("") => "<U>".to_string(),
        Some(parameter_bound) => format!("<U: {parameter_bound}>"),
    };
    let (declaration, parameters) = match position {
        "call" => (String::new(), format!("a: {ty}")),
        "annotation" => (String::new(), format!("a: {ty}, v: Slice<Box<{ty}>>")),
        "alias" => (
            format!("type AB{generics} = Box<{ty}>\n\n"),
            format!(
                "a: {ty}, v: AB{}",
                if generics.is_empty() { "" } else { "<U>" }
            ),
        ),
        "field" => (
            format!("struct H{generics} {{ f: Box<{ty}> }}\n\n"),
            format!(
                "a: {ty}, v: H{}",
                if generics.is_empty() { "" } else { "<U>" }
            ),
        ),
        _ => (
            if bound.is_empty() {
                String::new()
            } else {
                format!(
                    "impl{generics} Box<{ty}> {{\n  fn get(self) -> {ty} {{\n    self.x\n  }}\n}}\n\n"
                )
            },
            format!("a: {ty}, v: Box<{ty}>"),
        ),
    };
    let body = if position == "call" {
        "  g(a)\n"
    } else {
        "  fmt.Println(a, v)\n"
    };
    format!(
        "import \"go:fmt\"\n\n{DECLARATIONS}\nstruct Box<T{bound}> {{ x: T }}\n\nfn g<T{bound}>(x: T) {{\n  fmt.Println(x)\n}}\n\n{declaration}fn f{generics}({parameters}) {{\n{body}}}\n\nfn main() {{\n  fmt.Println(1)\n}}\n"
    )
}

fn reference(skeleton: &GoFiles, go_bound: &str, position: &str) -> Option<GoFiles> {
    let mut files = skeleton.clone();
    let (_, main) = files.iter_mut().find(|(name, _)| name.ends_with(".go"))?;
    for (from, to) in [
        (
            "type Box[T any] struct",
            format!("type Box[T {go_bound}] struct"),
        ),
        ("func g[T any](", format!("func g[T {go_bound}](")),
    ] {
        if !main.contains(from) {
            return None;
        }
        *main = main.replace(from, &to);
    }
    if position == "receiver" {
        let method = if main.contains("\nfunc f[") {
            "func (b Box[U]) get() U {\n\treturn b.x\n}\n".to_string()
        } else {
            let start = main.find("\nfunc f(a ")? + "\nfunc f(a ".len();
            let ty = &main[start..start + main[start..].find(", v Box[")?];
            format!("func boxGet(self Box[{ty}]) {ty} {{\n\treturn self.x\n}}\n")
        };
        main.push('\n');
        main.push_str(&method);
    }
    Some(files)
}

pub fn cases() -> Vec<Case> {
    let shapes: Vec<(&(&str, Option<&str>), &str)> = ARGUMENTS
        .iter()
        .flat_map(|argument| POSITIONS.iter().map(move |position| (argument, *position)))
        .collect();
    let skeletons: HashMap<(String, &str), Option<GoFiles>> = shapes
        .par_iter()
        .map(|(argument, position)| {
            let source = program(argument, None, position);
            let skeleton = match compile_case(&[("main.lis".to_string(), source)]) {
                Compiled::Accepted(files) => Some(files),
                Compiled::Rejected(_) | Compiled::Failed(_) => None,
            };
            ((label(argument), *position), skeleton)
        })
        .collect();
    let mut cases = Vec::new();
    for (argument, position) in &shapes {
        let skeleton = &skeletons[&(label(argument), *position)];
        for (bound, go_bound) in BOUNDS {
            cases.push(Case {
                id: format!("{}/{bound}/{position}", label(argument)),
                files: vec![(
                    "main.lis".to_string(),
                    program(argument, Some(bound), position),
                )],
                reference: skeleton
                    .as_ref()
                    .and_then(|skeleton| reference(skeleton, go_bound, position)),
            });
        }
    }
    cases
}
