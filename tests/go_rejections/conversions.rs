use std::collections::HashMap;

use rayon::prelude::*;

use crate::{Case, Compiled, Family, GoFiles, Intended, compile_case};

const NOT_CALLS: &[&str] = &["cast/", "let/", "argument/"];

pub const FAMILY: Family = Family {
    name: "conversions",
    intended: &[
        Intended {
            code: "infer.type_mismatch",
            except: NOT_CALLS,
        },
        Intended {
            code: "infer.not_callable",
            except: NOT_CALLS,
        },
    ],
};

const DECLARATIONS: &str = "struct N(int)
struct NS(string)
struct NF(float64)
struct NSB(Slice<byte>)
struct NFn(fn() -> int)
struct P { x: int }
struct PQ { x: int }
enum E { A, B }
type AI = int
type AS = string
type AR = Ref<int>
type ASB = Slice<byte>
type AFn = fn() -> int
interface I {
  fn m() -> int
}
impl P {
  fn m(self) -> int {
    self.x
  }
}
";

const TYPES: &[(&str, Option<&str>, Option<&str>)] = &[
    ("int", None, None),
    ("int8", None, None),
    ("int64", None, None),
    ("uint8", None, None),
    ("uint", None, None),
    ("uintptr", None, None),
    ("float32", None, None),
    ("float64", None, None),
    ("complex64", None, None),
    ("complex128", None, None),
    ("string", None, None),
    ("bool", None, None),
    ("rune", None, None),
    ("byte", None, None),
    ("Slice<byte>", None, None),
    ("Slice<rune>", None, None),
    ("Slice<int>", None, None),
    ("Array<int, 2>", None, None),
    ("Map<string, int>", None, None),
    ("Ref<int>", None, None),
    ("Ref<N>", None, None),
    ("Ref<P>", None, None),
    ("N", None, None),
    ("NS", None, None),
    ("NF", None, None),
    ("NSB", None, None),
    ("NFn", None, None),
    ("P", None, None),
    ("PQ", None, None),
    ("E", None, None),
    ("AI", None, None),
    ("AS", None, None),
    ("AR", None, None),
    ("ASB", None, None),
    ("AFn", None, None),
    ("fn() -> int", None, None),
    (
        "fn(http.ResponseWriter, Ref<http.Request>)",
        None,
        Some("net/http"),
    ),
    ("http.HandlerFunc", None, Some("net/http")),
    ("time.Duration", None, Some("time")),
    ("sort.IntSlice", None, Some("sort")),
    ("I", None, None),
    ("fmt.Stringer", None, None),
    ("error", None, None),
    ("Unknown", None, None),
    ("Option<int>", None, None),
    ("(int, int)", None, None),
    ("T", Some(""), None),
    ("T", Some("Ordered"), None),
];

const CALLABLE: &[&str] = &[
    "N",
    "NS",
    "NF",
    "NSB",
    "NFn",
    "AI",
    "AS",
    "ASB",
    "AFn",
    "http.HandlerFunc",
    "time.Duration",
    "sort.IntSlice",
];

type Type = (&'static str, Option<&'static str>, Option<&'static str>);

fn label(ty: &Type) -> String {
    match ty {
        (_, Some(""), _) => "T".to_string(),
        (_, Some(bound), _) => format!("T:{bound}"),
        (name, None, _) => name.replace(' ', ""),
    }
}

fn generics(source: &Type, target: &Type) -> String {
    match source.1.or(target.1) {
        None => String::new(),
        Some("") => "<T>".to_string(),
        Some(bound) => format!("<T: {bound}>"),
    }
}

fn program(source: &Type, target: &Type, body: Option<&str>) -> String {
    let mut imports = vec!["fmt"];
    for package in [source.2, target.2].into_iter().flatten() {
        if !imports.contains(&package) {
            imports.push(package);
        }
    }
    let imports: String = imports
        .iter()
        .map(|package| format!("import \"go:{package}\"\n"))
        .collect();
    let g = if target.1.is_some() {
        String::new()
    } else {
        format!("fn g(x: {}) {{\n  fmt.Println(1)\n}}\n\n", target.0)
    };
    format!(
        "{imports}\n{DECLARATIONS}\n{g}fn f{}(a: {}) {{\n{}}}\n\nfn main() {{\n  fmt.Println(1)\n}}\n",
        generics(source, target),
        source.0,
        body.unwrap_or("  fmt.Println(1)\n"),
    )
}

fn parameter_type<'a>(go: &'a str, name: &str) -> Option<&'a str> {
    let start = go.find(&format!("\nfunc {name}"))? + 1;
    let line = &go[start..start + go[start..].find('\n')?];
    line[line.find("(_ ")? + 3..].strip_suffix(") {")
}

fn splice(go: &str, go_body: &str) -> Option<String> {
    let start = go.find("\nfunc f")? + 1;
    let body_start = start + go[start..].find('\n')? + 1;
    let body_end = body_start + go[body_start..].find("\n}\n")? + 1;
    let signature = go[start..body_start].replacen("(_ ", "(a ", 1);
    Some(format!(
        "{}{signature}{go_body}{}",
        &go[..start],
        &go[body_end..]
    ))
}

fn reference(skeleton: &GoFiles, target: &Type, context: &str) -> Option<GoFiles> {
    let mut files = skeleton.clone();
    let (_, main) = files.iter_mut().find(|(name, _)| name.ends_with(".go"))?;
    let go_target = if target.1.is_some() {
        "T"
    } else {
        parameter_type(main, "g")?
    };
    let go_body = match context {
        "cast" | "call" => format!("\tv := ({go_target})(a)\n\tfmt.Println(v)\n"),
        "let" => format!("\tvar v {go_target} = a\n\tfmt.Println(v)\n"),
        _ => "\tg(a)\n".to_string(),
    };
    *main = splice(main, &go_body)?;
    Some(files)
}

fn contexts(target: &Type) -> Vec<&'static str> {
    let mut contexts = vec!["cast", "let"];
    if CALLABLE.contains(&target.0) {
        contexts.push("call");
    }
    if target.1.is_none() {
        contexts.push("argument");
    }
    contexts
}

fn lisette_body(target: &Type, context: &str) -> String {
    let ty = target.0;
    match context {
        "cast" => format!("  let v = a as {ty}\n  fmt.Println(v)\n"),
        "call" => format!("  let v = {ty}(a)\n  fmt.Println(v)\n"),
        "let" => format!("  let v: {ty} = a\n  fmt.Println(v)\n"),
        _ => "  g(a)\n".to_string(),
    }
}

pub fn cases() -> Vec<Case> {
    let pairs: Vec<(&Type, &Type)> = TYPES
        .iter()
        .flat_map(|source| TYPES.iter().map(move |target| (source, target)))
        .filter(|(source, target)| source.1.is_none() || target.1.is_none() || source.1 == target.1)
        .collect();
    let skeletons: HashMap<(String, String), Option<GoFiles>> = pairs
        .par_iter()
        .map(|(source, target)| {
            let skeleton =
                match compile_case(&[("main.lis".to_string(), program(source, target, None))]) {
                    Compiled::Accepted(files) => Some(files),
                    Compiled::Rejected(_) | Compiled::Failed(_) => None,
                };
            ((label(source), label(target)), skeleton)
        })
        .collect();
    let mut cases = Vec::new();
    for (source, target) in pairs {
        let skeleton = &skeletons[&(label(source), label(target))];
        for context in contexts(target) {
            cases.push(Case {
                id: format!("{context}/{}/{}", label(source), label(target)),
                files: vec![(
                    "main.lis".to_string(),
                    program(source, target, Some(&lisette_body(target, context))),
                )],
                reference: skeleton
                    .as_ref()
                    .and_then(|skeleton| reference(skeleton, target, context)),
            });
        }
    }
    cases
}
