use crate::_harness::infer::{for_each_expression, has_code};
use crate::_harness::lint::lint;
use syntax::ast::{Expression, OwnerName, StructCallResolution};

use crate::spec::infer::*;

const STRUCT: &str = r#"
struct S { v: int }
type A = S
impl S {
  fn make() -> S { S { v: 1 } }
  pub fn get(self) -> int { self.v }
}
"#;

const BOX: &str = r#"
struct Box<T> { v: T }
type A = Box<int>
impl<T> Box<T> {
  fn peek(self) -> T { self.v }
  fn get(self) -> T { self.v }
}
"#;

const OPT: &str = r#"
enum Opt<T> { Has(T), Nope }
type A = Opt<int>
"#;

const SHAPE: &str = r#"
enum Shape { Dot, Circle(int), Rect { w: int } }
type A = Shape
"#;

fn program(declarations: &str, body: &str) -> String {
    format!("{declarations}\n{body}")
}

fn assert_no_lint(source: &str, code: &str) {
    infer(source).assert_no_errors();
    let diagnostics = lint(source);
    assert!(
        !has_code(&diagnostics, code),
        "unexpected {code}:\n{diagnostics:#?}"
    );
}

#[test]
fn an_alias_used_only_as_a_qualifier_is_used() {
    for body in [
        "fn main() { let _ = A.make().v }",
        "fn main() { let f = A.make\n let _ = f().v }",
        "fn main() { let _ = A.get(S { v: 1 }) }",
        "fn main() { let f = A.get\n let _ = f(S { v: 1 }) }",
    ] {
        assert_no_lint(&program(STRUCT, body), "lint.unused_type");
    }
}

#[test]
fn an_enum_alias_used_only_as_a_qualifier_is_used() {
    let source = r#"
enum E { X, Y }
type A = E
impl E {
  fn first() -> E { E.X }
}
fn main() {
  let _ = A.first()
  let _ = E.Y
}
"#;
    assert_no_lint(source, "lint.unused_type");
}

#[test]
fn a_tuple_struct_alias_used_only_as_a_qualifier_is_used() {
    let source = r#"
struct Pair(int, int)
type A = Pair
impl Pair {
  fn make() -> Pair { Pair(1, 2) }
}
fn main() { let _ = A.make().0 }
"#;
    assert_no_lint(source, "lint.unused_type");
}

#[test]
fn a_specialized_alias_used_only_as_a_receiver_call_qualifier_is_used() {
    let source = program(BOX, "fn main() { let _ = A.peek(Box { v: 1 }) }");
    assert_no_lint(&source, "lint.unused_type");
}

#[test]
fn an_alias_used_only_in_a_pattern_is_used() {
    for (declarations, body) in [
        (STRUCT, "fn read(s: S) -> int { match s { A { v } => v } }"),
        (
            SHAPE,
            "fn read(s: Shape) -> int { match s { A.Circle(r) => r, A.Rect { w } => w, A.Dot => 0 } }",
        ),
        (
            BOX,
            "fn read(b: Box<int>) -> int { match b { A { v } => v } }",
        ),
        (
            "struct Pair(int, int)\ntype A = Pair",
            "fn read(p: Pair) -> int { match p { A(x, y) => x + y } }",
        ),
        (
            "struct Box<T> { v: T }\ntype A<T> = Box<T>",
            "fn read(b: Box<int>) -> int { match b { A { v } => v } }",
        ),
    ] {
        let source = program(
            declarations,
            &format!("{body}\nfn main() {{ let _ = read }}"),
        );
        assert_no_lint(&source, "lint.unused_type");
    }
}

#[test]
fn variants_built_through_an_enum_alias_are_used() {
    for body in [
        "fn main() { let _ = [A.Dot, A.Circle(2), A.Rect { w: 3 }] }",
        "fn main() { let f = A.Circle\n let _ = [f(2), A.Dot, A.Rect { w: 3 }] }",
    ] {
        assert_no_lint(&program(SHAPE, body), "lint.unused_enum_variant");
    }
    let specialized = program(OPT, "fn main() { let _ = [A.Has(1), A.Nope] }");
    assert_no_lint(&specialized, "lint.unused_enum_variant");
}

#[test]
fn a_private_method_value_through_a_specialized_alias_is_rejected() {
    infer(&program(BOX, "fn main() { let f = A.get\n let _ = f }"))
        .assert_infer_code("private_method_expression");
}

#[test]
fn a_specialized_alias_constrains_its_members() {
    let tuple = "struct P<T>(T)\ntype A = P<int>";
    let plain = "type_mismatch";
    let owner = "owner_instantiation_mismatch";
    for (declarations, body, code, count) in [
        (tuple, "fn main() { let _ = A(\"s\") }", plain, 1),
        (
            BOX,
            "fn main() { let _ = A.peek(Box { v: \"s\" }) }",
            plain,
            1,
        ),
        (
            OPT,
            "fn main() { let h: Opt<string> = A.Has(\"s\")\n let _ = h }",
            owner,
            1,
        ),
        (
            OPT,
            "fn main() { let n: Opt<string> = A.Nope\n let _ = n }",
            owner,
            1,
        ),
        (
            OPT,
            "fn main() { let f = A.Has\n let _ = f(\"s\") }",
            plain,
            1,
        ),
        (
            BOX,
            "fn read(b: Box<string>) -> string { match b { A { v } => v } }\nfn main() { let _ = read }",
            owner,
            1,
        ),
        (
            OPT,
            "fn read(o: Opt<string>) -> string { match o { A.Has(v) => v, A.Nope => \"\" } }\nfn main() { let _ = read }",
            owner,
            2,
        ),
        (
            tuple,
            "fn read(p: P<string>) -> string { match p { A(x) => x } }\nfn main() { let _ = read }",
            owner,
            1,
        ),
    ] {
        infer(&program(declarations, body))
            .assert_infer_code_count(code, count)
            .assert_error_count(count);
    }
}

#[test]
fn a_specialized_alias_accepts_its_own_arguments() {
    let tuple = "struct P<T>(T)\ntype A = P<int>";
    for (declarations, body) in [
        (tuple, "fn main() { let _ = A(1) }"),
        (BOX, "fn main() { let _ = A.peek(Box { v: 1 }) }"),
        (
            OPT,
            "fn main() { let h: Opt<int> = A.Has(1)\n let _ = [h, A.Nope] }",
        ),
        (
            OPT,
            "fn read(o: Opt<int>) -> int { match o { A.Has(v) => v, A.Nope => 0 } }\nfn main() { let _ = read }",
        ),
        (
            tuple,
            "fn read(p: P<int>) -> int { match p { A(x) => x } }\nfn main() { let _ = read }",
        ),
    ] {
        infer(&program(declarations, body)).assert_no_errors();
    }
}

#[test]
fn a_specialized_alias_construction_for_another_instantiation_is_rejected_once() {
    let tuple = "struct P<T>(T)\ntype A = P<int>";
    for (declarations, body) in [
        (
            BOX,
            "fn main() { let b: Box<string> = A { v: \"s\" }\n let _ = b }",
        ),
        (
            tuple,
            "fn main() { let p: P<string> = A(\"s\")\n let _ = p }",
        ),
        (
            OPT,
            "fn main() { let h: Opt<string> = A.Has(\"s\")\n let _ = h }",
        ),
    ] {
        infer(&program(declarations, body))
            .assert_infer_code_once("owner_instantiation_mismatch")
            .assert_error_count(1);
    }
}

#[test]
fn a_specialized_alias_fixes_the_impl_arguments_of_associated_functions() {
    let declarations = r#"
struct B<T> { v: T }
type A = B<int>
impl<T> B<T> {
  fn factory<U>(u: U) -> U { u }
}
impl B<string> {
  fn word() -> int { 1 }
}
"#;
    infer(&program(
        declarations,
        "fn main() { let _ = A.factory<string>(\"a\") }",
    ))
    .assert_no_errors();
    infer(&program(declarations, "fn main() { let _ = A.word() }"))
        .assert_infer_code_once("type_mismatch");
}

#[test]
fn a_generic_alias_is_not_a_pattern_qualifier() {
    let variant = r#"
enum Opt<T> { Has(T), Nope }
type A<T> = Opt<T>
fn read(o: Opt<int>) -> int {
  match o { A.Has(v) => v, A.Nope => 0 }
}
"#;
    infer(variant).assert_infer_code_count("type_alias_as_qualifier", 2);

    let record = r#"
enum Opt<T> { Rec { v: T }, Nope }
type A<T> = Opt<T>
fn read(o: Opt<int>) -> int {
  match o { A.Rec { v } => v, Opt.Nope => 0 }
}
"#;
    infer(record).assert_infer_code_once("type_alias_as_qualifier");
}

#[test]
fn a_generic_alias_is_not_a_literal_qualifier() {
    let source = r#"
enum Opt<T> { Rec { v: T }, Nope }
type A<T> = Opt<T>
fn main() {
  let o: Opt<int> = A.Rec { v: 1 }
  let _ = [o, Opt.Nope]
}
"#;
    infer(source).assert_infer_code_once("type_alias_as_qualifier");
}

#[test]
fn a_generic_alias_still_names_its_type_in_literals() {
    let source = r#"
struct Box<T> { v: T }
type B<T> = Box<T>
fn main() {
  let b: Box<int> = B { v: 1 }
  let _ = b.v
}
"#;
    infer(source).assert_no_errors();
}

#[test]
fn a_generic_alias_still_names_its_type_in_patterns() {
    let source = r#"
struct Box<T> { v: T }
struct P<T>(T)
type B<T> = Box<T>
type Q<T> = P<T>
fn read(b: Box<int>, p: P<int>) -> int {
  let total = match b { B { v } => v }
  match p { Q(x) => x + total }
}
"#;
    infer(source).assert_no_errors();
}

#[test]
fn a_struct_literal_records_the_alias_it_names() {
    let source = program(STRUCT, "fn main() { let _ = A { v: 1 } }");
    let result = infer(&source).assert_no_errors();
    let mut resolutions = Vec::new();
    for_each_expression(&result.ast, |expression| {
        if let Expression::StructCall { resolution, .. } = expression {
            resolutions.push(resolution.clone());
        }
    });
    let alias = resolutions
        .iter()
        .find(|resolution| {
            matches!(
                resolution,
                StructCallResolution::Struct {
                    owner: OwnerName::Alias(_),
                    ..
                }
            )
        })
        .expect("the literal `A { v: 1 }` records its alias owner");
    let StructCallResolution::Struct { name, owner } = alias else {
        unreachable!()
    };
    assert!(name.as_str().ends_with(".S"), "{name}");
    assert!(owner.symbol().as_str().ends_with(".A"), "{owner:?}");
}

#[test]
fn option_variants_written_through_the_type_count_as_variants_in_lints() {
    let rewrap = r#"
fn pick(o: Option<int>) -> Option<int> {
  match o {
    Some(x) => Option.Some(x),
    Option.None => None,
  }
}
fn main() { let _ = pick }
"#;
    assert!(has_code(&lint(rewrap), "lint.unnecessary_match"));

    let default = r#"
fn main() {
  let a = Some(1)
  let _ = a.map_or(Option.None, |x| Some(x + 1))
}
"#;
    assert!(has_code(&lint(default), "lint.map_or_none"));
}
