use super::*;

#[test]
fn self_in_a_specialized_impl_rejects_other_arguments() {
    infer(
        r#"
struct Box<T> { v: T }

impl Box<int> {
  fn odd() -> int {
    let b = Self { v: "s" }
    let _ = b.v
    1
  }
}

fn main() { let _ = Box.odd() }
"#,
    )
    .assert_infer_code_once("type_mismatch");
}

#[test]
fn self_constructor_calls_for_another_instantiation_are_rejected_once() {
    infer(
        r#"
struct Pair<T>(T, T)

impl<T> Pair<T> {
  fn swap<U>(self, a: U) -> Pair<U> { Self(a, a) }
}

enum E<T> { Hold(T), Empty, Rec { v: T } }

impl<T> E<T> {
  fn hold<U>(self, u: U) -> E<U> { Self.Hold(u) }
  fn empty<U>(self) -> E<U> { Self.Empty }
  fn rec<U>(self, u: U) -> E<U> { Self.Rec { v: u } }
}

fn main() {
  let _ = Pair(1, 2).swap("a")
  let e = E.Hold(1)
  let _ = e.hold("a")
  let _ = e.empty<string>()
  let _ = e.rec("a")
}
"#,
    )
    .assert_infer_code_count("owner_instantiation_mismatch", 4);
}

#[test]
fn self_patterns_reject_another_instantiation() {
    infer(
        r#"
struct Box<T> { v: T }
enum E<T> { Hold(T), Empty }

impl<T> Box<T> {
  fn other<U>(self, other: Box<U>) -> int {
    let Self { v: _ } = other
    1
  }
}

impl<T> E<T> {
  fn first(self, other: E<int>) -> int {
    match other {
      Self.Hold(_) => 1,
      _ => 0,
    }
  }
}

fn main() {
  let _ = Box { v: 1 }.other(Box { v: "a" })
  let _ = E.Hold("a").first(E.Empty)
}
"#,
    )
    .assert_infer_code_count("owner_instantiation_mismatch", 2);
}

#[test]
fn bare_variant_patterns_match_another_instantiation() {
    infer(
        r#"
enum E<T> { Hold(T), Empty }

impl<T> E<T> {
  fn first(self, other: E<int>) -> int {
    match other {
      Hold(x) => x,
      Empty => 0,
    }
  }
}

fn main() { let _ = E.Hold("a").first(E.Hold(3)) }
"#,
    )
    .assert_no_errors();
}

#[test]
fn self_constructor_value_for_another_instantiation_is_rejected() {
    infer(
        r#"
enum E<T> { Hold(T), Empty }

impl<T> E<T> {
  fn maker<U>(self) -> fn(U) -> E<U> {
    let make: fn(U) -> E<U> = Self.Hold
    make
  }
}

fn main() { let _ = E.Hold(1).maker<string>() }
"#,
    )
    .assert_infer_code_once("owner_instantiation_mismatch");
}

#[test]
fn self_associated_function_fixes_the_impl_arguments() {
    infer(
        r#"
struct B<T> { v: T }

impl B<string> {
  fn word() -> int { 1 }
}

impl B<int> {
  fn bad() -> int { Self.word() }
}

fn main() { let _ = B.bad() }
"#,
    )
    .assert_infer_code_once("type_mismatch");
}

#[test]
fn self_explicit_type_arguments_reject_the_impl_parameters() {
    infer(
        r#"
struct B<T> { v: T }

impl<T> B<T> {
  fn factory<U>(value: T, other: U) -> B<T> { B { v: value } }
  fn too_many(value: T) -> B<T> { Self.factory<T, string>(value, "u") }
}

fn main() { let _ = B.too_many(1) }
"#,
    )
    .assert_infer_code_once("type_arg_count_mismatch");
}

#[test]
fn self_constructor_with_type_arguments_is_rejected_once() {
    infer(
        r#"
struct Pair<T>(T, T)

impl<T> Pair<T> {
  fn expected() -> Pair<int> { Self<int>(1, 2) }
  fn unexpected() {
    let p = Self<int>(1, 2)
    let _ = p
  }
}

enum E<T> { Hold(T) }

impl<T> E<T> {
  fn hold(v: T) -> E<T> { Self.Hold<T>(v) }
}

fn main() {}
"#,
    )
    .assert_resolve_code_count("self_type_with_arguments", 3)
    .assert_error_count(3);
}

#[test]
fn self_value_outside_impl_block_is_rejected() {
    infer(
        r#"
struct S { x: int }

impl S {
  fn new() -> S { S { x: 0 } }
}

fn literal() -> S { Self { x: 1 } }
fn call() -> S { Self.new() }

fn main() {
  let _ = call()
  match literal() {
    Self { x: _ } => {},
  }
}
"#,
    )
    .assert_resolve_code_count("self_type_not_supported", 3);
}

#[test]
fn self_does_not_leak_from_one_impl_to_another_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "app",
        "types.lis",
        "pub struct S { pub x: int }\nimpl S {\n  pub fn new() -> Self { Self { x: 1 } }\n}\n",
    );
    fs.add_file(
        "app",
        "main.lis",
        "fn make() -> S { Self { x: 2 } }\nfn main() {\n  let _ = S.new()\n  let _ = make()\n}\n",
    );
    infer_package("app", fs).assert_resolve_code_once("self_type_not_supported");
}

#[test]
fn self_is_reserved_in_lisette_declarations() {
    infer(
        r#"
struct N(int)
fn Self(x: int) -> N { N(x) }
enum E { Self(int), Other, Record { Self: int } }
struct S<Self> { Self: int }
fn f<Self>(n: int) -> int { n }
interface I { fn Self() -> int }

impl N {
  fn Self(self) -> int { self.0 }
}

fn main() {}
"#,
    )
    .assert_resolve_code_count("self_name_is_reserved", 8);
}

#[test]
fn self_type_parameter_is_rejected_once() {
    infer(
        r#"
struct B<T> { v: T }

impl<Self> B<Self> {
  fn f(self) -> int { 1 }
}

fn g<Self>(x: Self) -> Self { x }

fn main() {}
"#,
    )
    .assert_resolve_code_count("self_name_is_reserved", 2)
    .assert_error_count(2);
}

#[test]
fn self_is_reserved_as_an_import_alias() {
    infer(
        r#"
import Self "go:fmt"

fn main() {}
"#,
    )
    .assert_resolve_code_once("self_name_is_reserved");
}

#[test]
fn self_names_in_go_typedefs_stay_valid() {
    infer_with_go_typedefs(
        r#"
import "go:example.com/odd"

fn main() {
  let _ = odd.Self(1)
  let _ = odd.Thing { n: 1 }.Self()
}
"#,
        &[(
            "go:example.com/odd",
            "pub fn Self(n: int) -> int\npub struct Thing { pub n: int }\nimpl Thing {\n  pub fn Self(self) -> int\n}\n",
        )],
    )
    .assert_no_errors();
}

#[test]
fn self_method_values_follow_the_type_name_rules() {
    infer(
        r#"
pub struct P { x: int }

impl P {
  pub fn double(self) -> int { self.x * 2 }
  fn triple(self) -> int { self.x * 3 }
  fn public_value() -> fn(P) -> int { Self.double }
  fn private_value() -> fn(P) -> int { Self.triple }
  fn private_by_name() -> fn(P) -> int { P.triple }
}

fn main() {
  let _ = P.public_value()
  let _ = P.private_value()
  let _ = P.private_by_name()
}
"#,
    )
    .assert_infer_code_count("private_method_expression", 2);
}

#[test]
fn self_construction_for_an_unknown_instantiation_is_rejected_once() {
    infer(
        r#"
struct Box<T> { v: T }
struct Pair<T>(T, T)
enum E<T> { Rec { v: T }, Empty }

impl Box<int> {
  fn make(value: Unknown) -> Box<Unknown> {
    Self { v: value }
  }
}

impl Pair<int> {
  fn make(value: Unknown) -> Pair<Unknown> {
    Self(value, value)
  }
}

impl E<int> {
  fn make(value: Unknown) -> E<Unknown> {
    Self.Rec { v: value }
  }
}

fn main() {
  let _ = Box.make(1)
  let _ = Pair.make(1)
  let _ = E.make(1)
}
"#,
    )
    .assert_infer_code_count("owner_instantiation_mismatch", 3)
    .assert_error_count(3);
}

#[test]
fn self_constructor_value_with_another_parameter_type_is_a_plain_mismatch() {
    infer(
        r#"
enum E<T> { V(T) }

impl E<int> {
  fn maker() -> fn(string) -> E<int> { Self.V }
}

fn main() { let _ = E.maker() }
"#,
    )
    .assert_infer_code_once("type_mismatch")
    .assert_error_count(1);
}
