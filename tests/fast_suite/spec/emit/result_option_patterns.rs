use crate::assert_emit_snapshot;

#[test]
fn result_ok_construction() {
    let input = r#"
fn test() -> Result<int, string> {
  Ok(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_err_construction() {
    let input = r#"
fn test() -> Result<int, string> {
  Err("error")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_some_construction() {
    let input = r#"
fn test() -> Option<int> {
  Some(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_some_types_a_literal_of_another_default() {
    let input = r#"
fn halved(value: Option<float64>) -> float64 {
  match value {
    Some(v) => v / 4.0,
    None => 0.0,
  }
}

fn test() -> float64 {
  let widened: Option<float64> = Some(1)
  halved(widened)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_ok_types_a_literal_of_another_default() {
    let input = r#"
fn test() -> Result<float64, error> {
  let widened: Result<float64, error> = Ok(1)
  widened
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_some_types_a_literal_into_a_newtype() {
    let input = r#"
struct Flag(bool)
struct Ticket(int)

fn test() -> (Option<Flag>, Option<Ticket>) {
  let armed: Option<Flag> = Some(true)
  let ticket: Option<Ticket> = Some(1)
  (armed, ticket)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_some_types_a_constant_builtin_result() {
    let input = r#"
fn test() -> Option<float64> {
  let widened: Option<float64> = Some(min(1, 2))
  widened
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_none_construction() {
    let input = r#"
fn test() -> Option<int> {
  None
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_int_vs_option_string() {
    let input = r#"
fn test_int() -> Option<int> {
  Some(42)
}

fn test_string() -> Option<string> {
  Some("hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_different_error_types() {
    let input = r#"
fn test_string_error() -> Result<int, string> {
  Ok(42)
}

fn test_int_error() -> Result<string, int> {
  Ok("hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_with_result() {
    let input = r#"
fn test() {
  let x: Result<int, string> = Ok(42);
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_with_option() {
    let input = r#"
fn test() {
  let x = Some(42);
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_of_option() {
    let input = r#"
fn test() -> Option<Option<int>> {
  Some(Some(42))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_of_option() {
    let input = r#"
fn test() -> Result<Option<int>, string> {
  Ok(Some(42))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_of_result() {
    let input = r#"
fn test() -> Option<Result<int, string>> {
  Some(Ok(42))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_of_slice() {
    let input = r#"
fn test() -> Option<Slice<int>> {
  Some([1, 2, 3])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn some_with_named_function_alias_arg() {
    let input = r#"
type Handler = fn(int) -> int

fn double(x: int) -> int {
  x * 2
}

struct Wrapper {
  pub f: Option<Handler>,
}

fn main() {
  let _w = Wrapper { f: Some(double) }
  let _ = _w.f
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_call_with_named_function_alias_arg() {
    let input = r#"
type Handler = fn(int) -> int

fn double(x: int) -> int {
  x * 2
}

struct Box<T> {
  pub v: T,
}

struct Wrap {
  pub b: Box<Handler>,
}

fn make_box<T>(x: T) -> Box<T> {
  Box { v: x }
}

fn main() {
  let _w = Wrap { b: make_box(double) }
  let _ = _w.b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_with_struct() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> Result<Point, string> {
  Ok(Point { x: 10, y: 20 })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn multiple_result_constructions() {
    let input = r#"
fn test(flag: bool) -> Result<int, string> {
  if flag {
    Ok(42)
  } else {
    Err("error")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn multiple_option_constructions() {
    let input = r#"
fn test(flag: bool) -> Option<int> {
  if flag {
    Some(42)
  } else {
    None
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_result_construction() {
    let input = r#"
fn get_value() -> Result<int, string> {
  Ok(42)
}

fn test() -> Result<int, string> {
  let x = get_value();
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_option_construction() {
    let input = r#"
fn get_value() -> Option<int> {
  Some(42)
}

fn test() -> Option<int> {
  let x = get_value();
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_option_in_function() {
    let input = r#"
fn maybe_get() -> Option<int> {
  None
}

fn process() -> Option<int> {
  let x = maybe_get()?;
  Some(x + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_err_with_value_propagation() {
    let input = r#"
fn fallible() -> Result<int, string> {
  Err("something went wrong")
}

fn process() -> Result<int, string> {
  let x = fallible()?;
  Ok(x)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_returning_option() {
    let input = r#"
fn test(flag: bool) -> Option<int> {
  match flag {
    true => Some(42),
    false => None,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_returning_result() {
    let input = r#"
fn test(flag: bool) -> Result<int, string> {
  match flag {
    true => Ok(42),
    false => Err("failed"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_assignment_with_some() {
    let input = r#"
fn test() {
  let mut opt: Option<int> = None;
  opt = Some(42);
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_assignment_with_none() {
    let input = r#"
fn test() {
  let mut opt: Option<int> = Some(1);
  opt = None;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_assignment_with_ok() {
    let input = r#"
fn test() {
  let mut res: Result<int, string> = Err("initial");
  res = Ok(42);
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_assignment_with_err() {
    let input = r#"
fn test() {
  let mut res: Result<int, string> = Ok(1);
  res = Err("error");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_construction() {
    let input = r#"
fn test() -> Option<Option<int>> {
  Some(None)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn return_option_from_variable() {
    let input = r#"
fn test(flag: bool) -> Option<int> {
  let result = if flag { Some(42) } else { None };
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn return_result_from_variable() {
    let input = r#"
fn test(flag: bool) -> Result<int, string> {
  let result = if flag { Ok(42) } else { Err("nope") };
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assignment_with_regular_value() {
    let input = r#"
fn test() {
  let mut x = 0;
  x = 42;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_from_external_call() {
    let input = r#"
fn external() -> Result<int, string> {
  Ok(1)
}

fn test() -> Result<int, string> {
  external()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_assignment_from_function_call() {
    let input = r#"
fn get_value() -> Option<int> {
  Some(42)
}

fn test() {
  let mut opt: Option<int> = None;
  opt = get_value();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_assignment_from_function_call() {
    let input = r#"
fn get_value() -> Result<int, string> {
  Ok(42)
}

fn test() {
  let mut res: Result<int, string> = Err("initial");
  res = get_value();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_assignment_from_variable() {
    let input = r#"
fn test() {
  let x = Some(42);
  let mut opt: Option<int> = None;
  opt = x;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_error_call_then_ok_unit_returns_the_call() {
    let input = r#"
import "go:fmt"
import "go:os"

struct CodeError { code: int }

impl CodeError {
  fn Error(self) -> string { f"code {self.code}" }
}

fn write(path: string, data: string) -> Result<(), error> {
  os.WriteFile(path, data.bytes(), 0o644)?
  Ok(())
}

fn write_twice(path: string) -> Result<(), error> {
  write(path, "a")?
  write(path, "b")?
  Ok(())
}

fn check(code: int) -> Result<(), Ref<CodeError>> {
  if code != 0 { return Err(&CodeError { code }) }
  Ok(())
}

fn checked(code: int) -> Result<(), error> {
  check(code)?
  Ok(())
}

fn mapped(path: string) -> Result<(), error> {
  write(path, "c").map_err(|e| fmt.Errorf("writing: %w", e))?
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_variable() {
    let input = r#"
fn test() -> Option<int> {
  let x: Option<int> = Some(42);
  let y = x?;
  Some(y + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_variable_in_expression() {
    let input = r#"
fn test() -> Option<int> {
  let x: Option<int> = Some(10);
  Some(x? + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_from_option_function() {
    let input = r#"
fn get_value() -> Option<int> {
  Some(42)
}

fn test() {
  let x = get_value();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_returning_option_with_function_call() {
    let input = r#"
fn get_value() -> Option<int> {
  Some(99)
}

fn test(flag: bool) -> Option<int> {
  if flag { Some(42) } else { get_value() }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_with_wildcard_returning_option() {
    let input = r#"
fn test(n: int) -> Option<int> {
  match n {
    1 => Some(10),
    2 => Some(20),
    _ => None,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_result_variable() {
    let input = r#"
fn test() -> Result<int, string> {
  let r: Result<int, string> = Ok(42);
  let x = r?;
  Ok(x + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_direct_as_argument() {
    let input = r#"
fn divide(a: int, b: int) -> Result<int, string> {
  if b == 0 { Err("division by zero") } else { Ok(a / b) }
}

fn describe(r: Result<int, string>) -> string {
  match r { Ok(v) => f"{v}", Err(e) => e }
}

fn test() -> string {
  describe(divide(10, 2))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_direct_as_argument() {
    let input = r#"
fn maybe_int(b: bool) -> Option<int> {
  if b { Some(42) } else { None }
}

fn unwrap_or(o: Option<int>, fallback: int) -> int {
  match o { Some(v) => v, None => fallback }
}

fn test() -> int {
  unwrap_or(maybe_int(true), 0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_constructor_as_argument_no_binding() {
    let input = r#"
fn describe(r: Result<int, string>) -> string {
  match r { Ok(v) => f"{v}", Err(e) => e }
}

fn test() -> string {
  describe(Ok(42))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_constructor_as_argument_no_binding() {
    let input = r#"
fn unwrap_or(o: Option<int>, fallback: int) -> int {
  match o { Some(v) => v, None => fallback }
}

fn test() -> int {
  unwrap_or(Some(42), 0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_statement_result_unit_arms() {
    let input = r#"
fn noop() {}

fn divide(a: int, b: int) -> Result<int, string> {
  if b == 0 { Err("err") } else { Ok(a / b) }
}

fn test() {
  match divide(10, 2) {
    Ok(_) => noop(),
    Err(_) => noop(),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_statement_option_unit_arms() {
    let input = r#"
fn noop() {}

fn maybe(b: bool) -> Option<int> {
  if b { Some(42) } else { None }
}

fn test() {
  match maybe(true) {
    Some(_) => noop(),
    None => noop(),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_statement_result_with_binding() {
    let input = r#"
fn use_value(x: int) {}

fn divide(a: int, b: int) -> Result<int, string> {
  if b == 0 { Err("err") } else { Ok(a / b) }
}

fn test() {
  match divide(10, 2) {
    Ok(v) => use_value(v),
    Err(_) => use_value(0),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_result_match_ok_wildcard() {
    let input = r#"
import "go:errors"

fn fallible(ok: bool) -> Result<int, error> {
  if ok { Ok(1) } else { Err(errors.New("nope")) }
}

fn test() {
  match fallible(true) {
    Ok(_) => {},
    Err(e) => { let _ = e },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_result_match_ok_unused_named_payload() {
    let input = r#"
import "go:errors"

fn fallible(ok: bool) -> Result<int, error> {
  if ok { Ok(1) } else { Err(errors.New("nope")) }
}

fn test() {
  match fallible(true) {
    Ok(x) => {},
    Err(e) => { let _ = e },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_result_match_err_unused_named_payload() {
    let input = r#"
import "go:errors"

fn fallible(ok: bool) -> Result<int, error> {
  if ok { Ok(1) } else { Err(errors.New("nope")) }
}

fn test() {
  match fallible(true) {
    Ok(x) => { let _ = x },
    Err(e) => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_pointer_result_match_unused_err() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test() {
  let file = match os.Create("f") {
    Ok(f) => f,
    Err(e) => {
      fmt.Println("error")
      return
    },
  }
  defer file.Close()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_pointer_result_match_used_err() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test() {
  let file = match os.Create("f") {
    Ok(f) => f,
    Err(e) => {
      fmt.Println(e)
      return
    },
  }
  defer file.Close()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_pointer_result_match_ok_wildcard() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test() {
  match os.Create("f") {
    Ok(_) => fmt.Println("made"),
    Err(e) => fmt.Println(e),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_interface_result_match_uses_nil_interface_guard() {
    let input = r#"
import "go:net"
import "go:fmt"

fn test() {
  match net.Dial("tcp", "addr") {
    Ok(conn) => { let _ = conn },
    Err(e) => fmt.Println(e),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_if_let_err() {
    let input = r#"
import "go:os"

fn test(name: string) -> string {
  if let Err(e) = os.Stat(name) {
    return name
  }
  "found"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_if_let_err_reads_payload() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test(name: string) {
  if let Err(e) = os.Stat(name) {
    fmt.Println(e)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_if_let_ok() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test(name: string) {
  if let Ok(info) = os.Stat(name) {
    fmt.Println(info.Name())
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_if_let_ok_with_else() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test(name: string) {
  if let Ok(info) = os.Stat(name) {
    fmt.Println(info.Name())
  } else {
    fmt.Println("missing")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_if_let_err_on_pointer_return() {
    let input = r#"
import "go:os"

fn test(name: string) -> bool {
  if let Err(e) = os.Open(name) {
    return false
  }
  true
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_let_else_pointer_return() {
    let input = r#"
import "go:net/url"

fn test(raw: string) -> string {
  let Ok(parsed) = url.Parse(raw) else {
    return "bad"
  }
  parsed.Scheme
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_let_else_interface_return() {
    let input = r#"
import "go:os"

fn test(name: string) -> bool {
  let Ok(info) = os.Stat(name) else {
    return false
  }
  info.IsDir()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_let_else_discarded_payload() {
    let input = r#"
import "go:os"

fn test(name: string) -> bool {
  let Ok(_) = os.Stat(name) else {
    return false
  }
  true
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_let_else_without_nil_guard() {
    let input = r#"
import "go:strconv"

fn test(text: string) -> int {
  let Ok(parsed) = strconv.Atoi(text) else {
    return -1
  }
  parsed
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_let_else_shadows_outer_binding() {
    let input = r#"
import "go:strconv"
import "go:fmt"

fn test(text: string) -> int {
  let parsed = "outer"
  fmt.Println(parsed)
  let Ok(parsed) = strconv.Atoi(text) else {
    return -1
  }
  parsed
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_lisette_result_let_else() {
    let input = r#"
import "go:errors"

fn fallible(ok: bool) -> Result<int, error> {
  if ok { Ok(1) } else { Err(errors.New("nope")) }
}

fn test() -> int {
  let Ok(x) = fallible(true) else {
    return -1
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_on_result_value_is_not_fused() {
    let input = r#"
fn test(res: Result<int, string>) -> int {
  let Ok(x) = res else {
    return -1
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_match_both_arms_empty() {
    let input = r#"
import "go:strconv"

fn test(text: string) {
  match strconv.Atoi(text) {
    Ok(_) => (),
    Err(_) => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_bare_error_match_binds_unit_payload() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test() {
  match os.Remove("f") {
    Ok(x) => { fmt.Println(x) },
    Err(e) => { fmt.Println(e) },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_fused_go_result_match_binds_call_slot() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test(name: string) {
  let file = match os.Open(name) {
    Ok(f) => f,
    Err(e) => {
      fmt.Println("cannot open")
      return
    },
  }
  fmt.Println(file.Name())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_fused_go_result_match_binds_interface_call_slot() {
    let input = r#"
import "go:net"
import "go:fmt"

fn test(addr: string) {
  let conn = match net.Dial("tcp", addr) {
    Ok(c) => c,
    Err(e) => {
      fmt.Println("cannot dial")
      return
    },
  }
  let _ = conn
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_match_with_non_diverging_err_arm_keeps_declaration() {
    let input = r#"
import "go:strconv"

fn test(text: string) -> int {
  let parsed = match strconv.Atoi(text) {
    Ok(n) => n,
    Err(e) => -1,
  }
  parsed
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_match_with_computed_ok_arm_keeps_declaration() {
    let input = r#"
import "go:os"
import "go:fmt"

fn test(name: string) {
  let label = match os.Open(name) {
    Ok(f) => f.Name(),
    Err(e) => {
      fmt.Println("cannot open")
      return
    },
  }
  fmt.Println(label)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_option_function_call() {
    let input = r#"
import "go:fmt"

fn next_item(counter: int) -> Option<int> {
  if counter < 5 { Some(counter) } else { None }
}

fn test() {
  let mut i = 0;
  while let Some(x) = next_item(i) {
    fmt.Print(f"Got: {x}\n");
    i = i + 1;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_result_function_call() {
    let input = r#"
import "go:fmt"

fn next_result(counter: int) -> Result<int, string> {
  if counter < 5 { Ok(counter) } else { Err("done") }
}

fn test() {
  let mut i = 0;
  while let Ok(x) = next_result(i) {
    fmt.Print(f"Got: {x}\n");
    i = i + 1;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_in_tuple_literal() {
    let input = r#"
fn maybe_int(x: int) -> Option<int> {
  if x > 0 { Some(x) } else { None }
}

fn maybe_string(s: string) -> Option<string> {
  if s != "" { Some(s) } else { None }
}

fn test() {
  let pair = (maybe_int(5), maybe_string("hello"));
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_in_tuple_literal() {
    let input = r#"
fn try_int(x: int) -> Result<int, string> {
  if x > 0 { Ok(x) } else { Err("negative") }
}

fn test() {
  let pair = (try_int(5), try_int(10));
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_in_array_literal() {
    let input = r#"
fn maybe(x: int) -> Option<int> {
  if x > 0 { Some(x) } else { None }
}

fn test() {
  let arr = [maybe(1), maybe(0), maybe(3), maybe(-1)];
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_in_array_literal() {
    let input = r#"
fn try_value(x: int) -> Result<int, string> {
  if x > 0 { Ok(x) } else { Err("negative") }
}

fn test() {
  let arr = [try_value(1), try_value(-1), try_value(3)];
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_field_init_option_function() {
    let input = r#"
struct Wrapper {
  opt: Option<int>,
}

fn get_opt(b: bool) -> Option<int> {
  if b { Some(42) } else { None }
}

fn test() {
  let w = Wrapper { opt: get_opt(true) };
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_field_init_result_function() {
    let input = r#"
struct Container {
  res: Result<int, string>,
}

fn get_res(b: bool) -> Result<int, string> {
  if b { Ok(42) } else { Err("failed") }
}

fn test() {
  let c = Container { res: get_res(true) };
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_multiple_field_init_option_functions() {
    let input = r#"
struct MultiWrapper {
  first: Option<int>,
  second: Option<string>,
}

fn get_int(x: int) -> Option<int> {
  if x > 0 { Some(x) } else { None }
}

fn get_string(s: string) -> Option<string> {
  if s != "" { Some(s) } else { None }
}

fn test() {
  let w = MultiWrapper {
    first: get_int(5),
    second: get_string("hello")
  };
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_to_unit_result() {
    let input = r#"
fn returns_int() -> Result<int, string> {
  Ok(42)
}

fn returns_unit() -> Result<(), string> {
  let _ = returns_int()?;
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_propagate_option() {
    let input = r#"
fn get_nested(outer: Option<Option<int>>) -> Option<int> {
  let inner = outer?;
  let val = inner?;
  Some(val)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_propagate_result() {
    let input = r#"
fn get_nested(outer: Result<Result<int, string>, string>) -> Result<int, string> {
  let inner = outer?;
  let val = inner?;
  Ok(val)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_err_with_interface_error_type() {
    let input = r#"
struct MyError { msg: string }

impl MyError {
  fn Error(self) -> string { self.msg }
}

fn might_fail() -> Result<int, error> {
  Err(MyError { msg: "oops" })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_call_result_as_tail_expression() {
    let input = r#"
import "go:fmt"

fn print_hello() -> Result<int, error> {
  fmt.Println("hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_with_interface_type_param() {
    let input = r#"
interface Printable {
  fn to_string() -> string
}

struct Text { content: string }

impl Text {
  fn to_string(self) -> string { self.content }
}

fn test() {
  let a: Option<Printable> = Some(Text { content: "hello" })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_with_unknown_type_param() {
    let input = r#"
fn take(value: Option<Unknown>) -> bool {
  value.is_some()
}

fn test() {
  let boxed: Option<Unknown> = Some(1)
  if !take(boxed) {
    panic("Option<Unknown> lost its widened type argument")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_of_option_interface() {
    let input = r#"
interface Printable {
  fn to_string() -> string
}

struct Text { content: string }
struct Number { value: int }

impl Text {
  fn to_string(self) -> string { self.content }
}

impl Number {
  fn to_string(self) -> string { "number" }
}

fn test() {
  let items: Slice<Option<Printable>> = [
    Some(Text { content: "hello" }),
    Some(Number { value: 42 }),
  ]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_function_returning_tuple_and_error_generates_three_variables() {
    let input = r#"
import "go:net"

fn main() {
  match net.SplitHostPort("localhost:8080") {
    Ok((host, port)) => {
      let _ = host
      let _ = port
      ()
    },
    Err(e) => {
      let _ = e
      ()
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lisette_function_returning_result_tuple_uses_packed_abi() {
    let input = r#"
fn pair<A, B>(a: A, b: B) -> Result<(A, B), error> {
  Ok((a, b))
}

fn test() {
  match pair<int, string>(1, "x") {
    Ok((first, second)) => {
      let _ = first
      let _ = second
    },
    Err(e) => {
      let _ = e
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn complex_number_with_typed_float_multiplication() {
    let input = r#"
import "go:fmt"

fn main() {
  let imag_part = 4.0
  let c = 3.0 + imag_part * 1.0i
  fmt.Println(f"complex: {c}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn complex_number_with_float_alias_multiplication() {
    let input = r#"
type Real = float64

fn test() {
  let a: Real = 1.5
  let c = a * 2i
  if c != 3i { panic("1.5 times 2i should be 3i") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_rebind_uses_old_binding_in_rhs() {
    let input = r#"
import "go:strconv"

fn parse(s: string) -> Result<int, error> {
  strconv.Atoi(s)
}

fn process() -> Result<int, error> {
  let x = 42
  let x = parse(f"{x}")?
  Ok(x + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_bindings_do_not_leak() {
    let input = r#"
import "go:fmt"

fn parse(s: string) -> Result<int, string> {
  if s == "42" { Ok(42) } else { Err("bad") }
}

fn main() {
  let x = 100
  fmt.Println(x)
  let x = 200

  let result = try {
    let x = parse("42")?
    x + 1
  }

  match result {
    Ok(v) => fmt.Println(v),
    Err(e) => fmt.Println(e),
  }

  fmt.Println(x)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagation_check_temp_var_no_collision() {
    let input = r#"
import "go:fmt"

fn foo() -> Result<int, string> {
  let x = Ok(1)?
  let check2 = 7
  fmt.Println(check2)
  Ok(x)
}

fn main() {
  let _ = foo()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagation_result_temp_var_no_collision() {
    let input = r#"
fn foo() -> Result<int, string> {
  let y = Ok(1)? + 1
  let result3 = 7
  let _ = result3
  Ok(y)
}

fn main() {
  let _ = foo()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_result_temp_var_no_collision() {
    let input = r#"
fn foo() -> Result<int, string> {
  let result: Result<int, string> = try {
    Ok(1)?
  }
  let tryResult_1 = 7
  let _ = tryResult_1
  Ok(0)
}

fn main() {
  let _ = foo()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_unused_binding_result() {
    let input = r#"
fn fallible() -> Result<int, string> { Ok(1) }

fn test() -> Result<(), string> {
  let _x = fallible()?
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_unused_binding_option() {
    let input = r#"
fn maybe() -> Option<int> { Some(1) }

fn test() -> Option<()> {
  let _x = maybe()?
  Some(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrapped_return_temp_no_collision() {
    let input = r#"
fn foo() -> Option<int> {
  let tmp2 = 7;
  let _ = tmp2;
  return if true { Some(1) } else { None };
}

fn main() {
  let _ = foo();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_direct_err_tail_position() {
    let input = r#"
fn f() -> Result<int, string> {
  Err("e")?
}

fn test() -> Result<int, string> {
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_direct_none_tail_position() {
    let input = r#"
fn f() -> Option<int> {
  None?
}

fn test() -> Option<int> {
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_final_let_unit_result() {
    let input = r#"
fn f() -> Result<(), string> {
  try {
    let x = Ok(1)?
  }
}

fn test() -> Result<(), string> {
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_trailing_unit_call() {
    let input = r#"
fn noop() {}

fn f() -> Result<(), string> {
  try {
    let _ = Ok(1)?
    noop()
  }
}

fn test() -> Result<(), string> {
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_trailing_while_loop() {
    let input = r#"
fn f() -> Result<(), string> {
  try {
    let _ = Ok(1)?
    while true {
      break
    }
  }
}

fn test() -> Result<(), string> {
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_trailing_for_loop() {
    let input = r#"
fn f() -> Result<(), string> {
  try {
    let _ = Ok(1)?
    for i in [1, 2] {
      let _ = i
      break
    }
  }
}

fn test() -> Result<(), string> {
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_as_err_constructor_arg() {
    let input = r#"
fn noop() {}

fn test() -> Result<int, ()> {
  Err(noop())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recover_block_trailing_while() {
    let input = r#"
fn test() -> Result<(), PanicValue> {
  recover {
    while true {
      break
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_trailing_while_let() {
    let input = r#"
fn test() -> Result<(), string> {
  try {
    let _ = Ok(1)?
    let o = Some(1)
    while let Some(_v) = o {
      break
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_trailing_assignment() {
    let input = r#"
fn test() -> Result<(), string> {
  let mut x = 0
  let r = try {
    let _ = Ok(1)?
    x = 1
  }
  let _ = x
  r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_ok_return_tail() {
    let input = r#"
fn noop() {}

fn f() -> Result<(), string> {
  Ok(noop())
}

fn main() { let _ = f() }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_ok_constructor_assignment() {
    let input = r#"
fn noop() {}

fn test() -> Result<(), string> {
  let r: Result<(), string> = if true { Ok(noop()) } else { Ok(()) }
  r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_panic_tail_result_context() {
    let input = r#"
fn test() -> Result<int, string> {
  try {
    let _ = Ok(1)?;
    panic("fatal")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_user_never_tail_result_context() {
    let input = r#"
fn die() -> Never { panic("dead") }

fn test() -> Result<int, string> {
  try {
    let _ = Ok(1)?;
    die()
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recover_block_panic_tail_result_context() {
    let input = r#"
fn test() -> Result<int, PanicValue> {
  recover { panic("fatal") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_panic_tail_option_context() {
    let input = r#"
fn test() -> Option<int> {
  try {
    let _ = Some(1)?;
    panic("fatal")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tail_panic_in_result_returning_function() {
    let input = r#"
fn forbidden() -> Result<int, error> {
  panic("boom")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_try_in_if_arm_with_never_tail() {
    let input = r#"
fn die() -> Never { panic("dead") }

fn test(flag: bool) -> Result<int, string> {
  if flag {
    try {
      let _ = Ok(1)?;
      die()
    }
  } else {
    Ok(42)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_direct_err_lowered_result_tuple() {
    let input = r#"
import "go:errors"

fn fail() -> Result<int, error> {
  Err(errors.New("boom"))?
  Ok(1)
}

fn main() {
  let _ = fail()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_direct_none_lowered_option_comma_ok() {
    let input = r#"
fn missing() -> Option<int> {
  None?
  Some(1)
}

fn main() {
  let _ = missing()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_direct_err_lowered_bare_error() {
    let input = r#"
import "go:errors"

fn fail_unit() -> Result<(), error> {
  Err(errors.New("boom"))?
  Ok(())
}

fn main() {
  let _ = fail_unit()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_propagation() {
    let input = r#"
fn load(r: Result<int, error>) -> Result<int, error> {
  let n = r.wrap_err("loading config")?
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_runtime_wraps_message() {
    let input = r#"
import "go:errors"

fn test() {
  let r: Result<int, error> = Err(errors.New("boom"))
  match r.wrap_err("loading config") {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "loading config: boom" {
        panic("wrong wrapped message")
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_widens_concrete_error_in_lowered_return() {
    let input = r#"
struct ValidationError { field: string }

impl ValidationError {
  fn Error(self) -> string { f"{self.field}: required" }
}

fn validate(name: string) -> Result<string, ValidationError> {
  if name == "" { return Err(ValidationError { field: "name" }) }
  Ok(name)
}

fn load(name: string) -> Result<string, error> {
  let n = validate(name)?
  Ok(n)
}

fn test() {
  match load("") {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "name: required" {
        panic("wrong widened error")
      }
    },
  }
  match load("ada") {
    Ok(v) => {
      if v != "ada" {
        panic("wrong ok value")
      }
    },
    Err(_) => panic("expected ok"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_widens_in_annotated_try_block() {
    let input = r#"
struct AError { }

impl AError {
  fn Error(self) -> string { "a failed" }
}

struct BError { }

impl BError {
  fn Error(self) -> string { "b failed" }
}

fn do_a(ok: bool) -> Result<int, AError> {
  if ok { Ok(1) } else { Err(AError {}) }
}

fn do_b(ok: bool) -> Result<int, BError> {
  if ok { Ok(2) } else { Err(BError {}) }
}

fn test() {
  let r: Result<int, error> = try {
    let a = do_a(true)?
    let b = do_b(false)?
    a + b
  }
  match r {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "b failed" {
        panic("wrong try block error")
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_widens_in_prelude_callback_lambda() {
    let input = r#"
struct ParseError { text: string }

impl ParseError {
  fn Error(self) -> string { f"bad: {self.text}" }
}

fn parse_word(w: string) -> Result<int, ParseError> {
  if w == "x" { Err(ParseError { text: w }) } else { Ok(w.length()) }
}

fn test() {
  let words = ["one", "x"]
  let parsed = words.map(|w| -> Result<int, error> {
    let n = parse_word(w)?
    Ok(n)
  })
  match parsed[0] {
    Ok(n) => {
      if n != 3 {
        panic("wrong parsed length")
      }
    },
    Err(_) => panic("expected ok"),
  }
  match parsed[1] {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "bad: x" {
        panic("wrong lambda error")
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_widens_to_custom_interface_with_different_ok_types() {
    let input = r#"
pub interface AppError {
  fn Error() -> string
  fn status() -> int
}

struct DbError { }

impl DbError {
  fn Error(self) -> string { "db down" }
  pub fn status(self) -> int { 500 }
}

fn query(ok: bool) -> Result<string, DbError> {
  if ok { Ok("row") } else { Err(DbError {}) }
}

fn handler(ok: bool) -> Result<int, AppError> {
  let row = query(ok)?
  Ok(row.length())
}

fn test() {
  match handler(false) {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.status() != 500 || e.Error() != "db down" {
        panic("wrong app error")
      }
    },
  }
  match handler(true) {
    Ok(n) => {
      if n != 3 {
        panic("wrong ok length")
      }
    },
    Err(_) => panic("expected ok"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn err_literal_propagate_widens() {
    let input = r#"
struct AError { }

impl AError {
  fn Error(self) -> string { "a failed" }
}

fn bail(flag: bool) -> Result<int, error> {
  if flag { Err(AError {})? }
  Ok(1)
}

fn test() {
  match bail(true) {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "a failed" {
        panic("wrong literal error")
      }
    },
  }
  match bail(false) {
    Ok(v) => {
      if v != 1 {
        panic("wrong ok value")
      }
    },
    Err(_) => panic("expected ok"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn return_err_widens_concrete_error() {
    let input = r#"
struct AError { }

impl AError {
  fn Error(self) -> string { "a failed" }
}

fn bail() -> Result<int, error> {
  return Err(AError {})
}

fn test() {
  match bail() {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "a failed" {
        panic("wrong returned error")
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_widens_ref_with_pointer_receiver_error_method() {
    let input = r#"
struct FileError { path: string }

impl FileError {
  fn Error(self: Ref<FileError>) -> string { f"cannot open {self.path}" }
}

fn read_value() -> Result<int, Ref<FileError>> { Err(&FileError { path: "a.txt" }) }

fn load() -> Result<int, error> {
  let n = read_value()?
  Ok(n)
}

fn test() {
  match load() {
    Ok(_) => panic("expected error"),
    Err(e) => {
      if e.Error() != "cannot open a.txt" {
        panic("wrong ref error")
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_pairs_take_distinct_status_names_in_one_block() {
    let input = r#"
import "go:os"
import "go:strconv"

fn run(path: string) -> Result<int, error> {
  let text = os.ReadFile(path)?
  let Ok(n) = strconv.Atoi(os.Getenv("N")) else { return Ok(text.length()) }
  os.Remove(path)?
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_status_avoids_a_live_err_binding() {
    let input = r#"
import "go:errors"
import "go:strconv"

fn run() -> Result<int, error> {
  let err = errors.New("outer")
  let n = strconv.Atoi("1")?
  if n == 0 { return Err(err) }
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_status_takes_the_err_arm_name() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  match strconv.Atoi("1") {
    Ok(n) => fmt.Println(n),
    Err(failure) => fmt.Println(failure),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_status_only_call_opens_the_if_initializer() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  if let Err(err) = os.Remove("a") {
    fmt.Println(err)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_status_shadows_err_inside_a_nested_block() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let first = match strconv.Atoi("1") {
    Ok(n) => n,
    Err(_) => { return },
  }
  if first > 0 {
    let second = match strconv.Atoi("2") {
      Ok(n) => n,
      Err(err) => {
        fmt.Println(err)
        return
      },
    }
    fmt.Println(second)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_status_of_another_kind_is_not_redeclared() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn run(m: Map<string, int>) {
  let parsed = match strconv.Atoi("1") {
    Ok(n) => n,
    Err(ok) => {
      fmt.Println(ok)
      return
    },
  }
  let Some(v) = m.get("a") else { return }
  fmt.Println(parsed, v)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn value_position_match_assigns_from_the_if_initializer() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let doubled = match strconv.Atoi("21") {
    Ok(n) => n * 2,
    Err(_) => 0,
  }
  fmt.Println(doubled)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_match_on_nullable_call_names_the_value() {
    let input = r#"
import "go:context"
import "go:fmt"

fn main() {
  let ctx = context.Background()
  match ctx.Err() {
    Some(err) => fmt.Println(err),
    None => fmt.Println("no error"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ok_binding_shadowing_a_live_name_gets_a_fresh_header_name() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let n = 1
  match strconv.Atoi("2") {
    Ok(n) => fmt.Println(n),
    Err(_) => fmt.Println(n),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ok_and_err_arms_sharing_a_name_get_distinct_slots() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  match strconv.Atoi("2") {
    Ok(x) => fmt.Println(x),
    Err(x) => fmt.Println(x),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_match_aliases_the_both_arm_names() {
    let input = r#"
import "go:fmt"
import "go:os"

fn write_all(file: Ref<os.File>) {
  match file.Write(['h', 'i']) {
    Ok(n) => fmt.Println(n),
    Both(m, e) => fmt.Println(m, e),
    Err(e) => fmt.Println(e),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_named_like_its_ok_binding_fuses() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let bytes = match os.ReadFile("tasks.json") {
    Ok(bytes) => bytes,
    Err(err) => {
      fmt.Println(err)
      return
    },
  }
  fmt.Println(bytes.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_named_like_its_ok_binding_keeps_an_inner_let_apart() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let bytes = match os.ReadFile("tasks.json") {
    Ok(bytes) => bytes,
    Err(err) => {
      let bytes = err.Error().bytes()
      fmt.Println(bytes.length())
      return
    },
  }
  fmt.Println(bytes.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_named_like_its_some_binding_fuses() {
    let input = r#"
import "go:context"
import "go:fmt"

fn main() {
  let ctx = context.Background()
  let err = match ctx.Err() {
    Some(err) => err,
    None => { return },
  }
  fmt.Println(err)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_err_on_go_call_opens_the_if_header() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  if os.Remove("missing.txt").is_err() {
    fmt.Println("nothing to remove")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn negated_is_ok_on_go_call_flips_the_nil_test() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  if !strconv.Atoi("x").is_ok() {
    fmt.Println("not a number")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_ok_on_pointer_returning_go_call_keeps_the_nil_guard() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  if os.Open("a").is_ok() {
    fmt.Println("readable")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_err_on_lisette_result_calls_opens_the_if_header() {
    let input = r#"
import "go:fmt"

fn count() -> Result<int, error> { Ok(1) }
fn touch() -> Result<(), error> { Ok(()) }

fn main() {
  if count().is_err() {
    fmt.Println("count failed")
  }
  if touch().is_err() {
    fmt.Println("touch failed")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_some_on_map_get_opens_the_if_header() {
    let input = r#"
import "go:fmt"

fn main() {
  let m = Map.new<string, int>()
  if m.get("a").is_some() {
    fmt.Println("has a")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_none_on_nullable_go_call_opens_the_if_header() {
    let input = r#"
import "go:context"
import "go:fmt"

fn main() {
  let ctx = context.Background()
  if ctx.Err().is_none() {
    fmt.Println("clean")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_ok_as_a_value_binds_the_call_first() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let raw = "8080"
  let succeeded = strconv.Atoi(raw).is_ok()
  let failed = !strconv.Atoi(raw).is_ok()
  fmt.Println(succeeded, failed)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn predicate_value_stays_inline_when_a_later_sibling_binds_err() {
    let input = r#"
fn first() -> Result<int, error> { Ok(1) }
fn second() -> Result<int, error> { Ok(2) }
fn pick(flag: bool, n: int) -> int { if flag { n } else { 0 } }

fn run() -> Result<int, error> {
  Ok(pick(first().is_ok(), second()?))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_ok_in_a_while_condition_runs_the_call_each_iteration() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let mut text = "1"
  while strconv.Atoi(text).is_ok() {
    text = text + "x"
  }
  fmt.Println(text)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_ok_under_logical_and_nests_the_if() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let ready = true
  if ready && strconv.Atoi("1").is_ok() {
    fmt.Println("both")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_ok_on_partial_keeps_the_tagged_path() {
    let input = r#"
import "go:fmt"
import "go:os"

fn write_all(file: Ref<os.File>) {
  if file.Write(['h', 'i']).is_ok() {
    fmt.Println("written")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_receiver_in_an_if_header() {
    let input = r#"
import "go:fmt"

struct Parser { src: string }

impl Parser {
  fn parse(self: Parser) -> Result<int, error> { Ok(self.src.length()) }
}

fn main() {
  match Parser { src: "ab" }.parse() {
    Ok(n) => fmt.Println(n),
    Err(err) => fmt.Println(err),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_propagate_on_go_calls_uses_errorf() {
    let input = r#"
import "go:encoding/json"
import "go:fmt"
import "go:os"

const FILE = "nums.json"

fn load() -> Result<Slice<int>, error> {
  let bytes = os.ReadFile(FILE).wrap_err(f"reading {FILE}")?
  let mut nums: Slice<int> = []
  json.Unmarshal(bytes, &nums).wrap_err("parsing nums")?
  Ok(nums)
}

fn main() {
  fmt.Println(load())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_message_escapes_percent_and_interpolates_values() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn parse(raw: string, attempt: int) -> Result<int, error> {
  let n = strconv.Atoi(raw).wrap_err(f"attempt {attempt} at 100% of {raw}")?
  Ok(n)
}

fn main() {
  fmt.Println(parse("1", 2))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_computed_message_uses_a_string_verb() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn describe(raw: string) -> string { "parsing " + raw }

fn parse(raw: string) -> Result<int, error> {
  let n = strconv.Atoi(raw).wrap_err(describe(raw))?
  Ok(n)
}

fn main() {
  fmt.Println(parse("1"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_on_pointer_returning_go_call_wraps_both_failures() {
    let input = r#"
import "go:fmt"
import "go:os"

fn open(path: string) -> Result<Ref<os.File>, error> {
  let file = os.Open(path).wrap_err("open")?
  Ok(file)
}

fn main() {
  fmt.Println(open("missing.txt"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nil_ref_in_ok_from_lisette_function_reads_as_ok_on_every_path() {
    let input = r#"
import "go:cmp"

fn get() -> Result<Ref<int>, error> {
  Ok(cmp.Or<Ref<int>>())
}

fn is_ok(r: Result<Ref<int>, error>) -> bool {
  r.is_ok()
}

fn main() {
  let stored = get()
  if !is_ok(stored) { panic("stored result reads as Err") }
  match get() {
    Ok(_) => {},
    Err(_) => panic("matched result reads as Err"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nil_ref_in_ok_from_lisette_function_value_reads_as_ok() {
    let input = r#"
import "go:cmp"

fn get() -> Result<Ref<int>, error> {
  Ok(cmp.Or<Ref<int>>())
}

fn get_at(x: int) -> Result<Ref<int>, error> {
  let _ = x
  get()
}

fn call<T>(f: fn() -> T) -> T { f() }

fn main() {
  if !call(get).is_ok() { panic("generic call reads as Err") }
  let fs = [get]
  if !fs[0]().is_ok() { panic("stored function reads as Err") }
  let at = [1].map(get_at)
  if !at[0].is_ok() { panic("prelude callback reads as Err") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nil_ref_in_ok_from_lisette_method_tagged_counterpart_reads_as_ok() {
    let input = r#"
import "go:cmp"

interface Getter<T> {
  fn get() -> T
}

struct Src {}

impl Src {
  fn get(self) -> Result<Ref<int>, error> {
    Ok(cmp.Or<Ref<int>>())
  }
}

fn read<G: Getter<Result<Ref<int>, error>>>(g: G) -> bool { g.get().is_ok() }

fn main() {
  if !read(Src {}) { panic("bound call reads as Err") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn err_constructor_wrap_err_in_return_position() {
    let input = r#"
import "go:errors"
import "go:fmt"
import "go:io/fs"
import "go:os"

const FILE = "tasks.json"

fn load() -> Result<Slice<byte>, error> {
  let bytes = match os.ReadFile(FILE) {
    Ok(bytes) => bytes,
    Err(err) => {
      if errors.Is(err, fs.ErrNotExist) { return Ok([]) }
      return Err(err).wrap_err(f"reading {FILE}")
    },
  }
  Ok(bytes)
}

fn main() {
  fmt.Println(load())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_wrap_err_of_go_call_wraps_in_the_err_arm() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  match strconv.Atoi("x").wrap_err("parse") {
    Ok(n) => fmt.Println(n),
    Err(err) => fmt.Println(err),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tail_return_of_wrap_err_on_go_call() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn port(raw: string) -> Result<int, error> {
  strconv.Atoi(raw).wrap_err("read port")
}

fn main() {
  fmt.Println(port("8080"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_wrap_err_wraps_inner_message_first() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn parse(raw: string) -> Result<int, error> {
  let n = strconv.Atoi(raw).wrap_err("inner").wrap_err("outer")?
  Ok(n)
}

fn main() {
  fmt.Println(parse("1"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_comma_ok_go_call_assigns_the_default_on_failure() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let home = os.LookupEnv("HOME").unwrap_or("unset")
  fmt.Println(home)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_go_result_call_assigns_the_default_on_error() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let port = strconv.Atoi("x").unwrap_or(80)
  fmt.Println(port)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_map_get_as_an_argument() {
    let input = r#"
import "go:fmt"

fn main() {
  let counts = Map.new<string, int>()
  fmt.Println(counts.get("a").unwrap_or(0) + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_zero_on_map_get_reads_the_map() {
    let input = r#"
fn count(words: Slice<string>) -> Map<string, int> {
  let mut df = Map.new<string, int>()
  for w in words {
    df[w] = df.get(w).unwrap_or(0) + 1
  }
  df
}

fn label(names: Map<int, string>, id: int) -> string {
  names.get(id).unwrap_or("")
}

fn enabled(flags: Map<string, bool>, key: string) -> bool {
  let on = flags.get(key).unwrap_or(false)
  on
}

fn weight(weights: Map<string, float64>, key: string) -> float64 {
  weights.get(key).unwrap_or(0.0)
}

fn nonzero(counts: Map<string, int>, key: string) -> int {
  counts.get(key).unwrap_or(1)
}

fn tags(index: Map<string, Slice<string>>, key: string) -> Slice<string> {
  index.get(key).unwrap_or([])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_then_unwrap_or_on_comma_ok_go_call_branches_on_the_header() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let shown = os.LookupEnv("HOME").map(|h| "home=" + h).unwrap_or("unset")
  fmt.Println(shown)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_or_on_nullable_go_call_as_an_argument() {
    let input = r#"
import "go:context"
import "go:fmt"

fn main() {
  let ctx = context.Background()
  fmt.Println(ctx.Err().map_or("clean", |err| err.Error()))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_with_a_returning_lambda_keeps_the_tagged_path() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let shown = os.LookupEnv("HOME").map(|h| { return "home=" + h }).unwrap_or("unset")
  fmt.Println(shown)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_alone_keeps_the_option() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let shown = os.LookupEnv("HOME").map(|h| "home=" + h)
  fmt.Println(shown.is_some())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_a_stored_option_keeps_the_tagged_path() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let home = os.LookupEnv("HOME")
  fmt.Println(home.unwrap_or("unset"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn some_call_into_nullable_go_parameter_passes_the_value() {
    let input = r#"
import "go:fmt"
import "go:net/http"
import "go:strings"

fn main() {
  let req = http.NewRequest("POST", "https://example.com", Some(strings.NewReader("hello")))
  fmt.Println(req.is_ok())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_variable_into_nullable_go_parameter_keeps_the_tag_test() {
    let input = r#"
import "go:fmt"
import "go:io"
import "go:net/http"
import "go:os"

fn main() {
  let body: Option<io.Reader> = if os.Args.length() > 1 { Some(os.Stdin) } else { None }
  let req = http.NewRequest("POST", "https://example.com", body)
  fmt.Println(req.is_ok())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn some_into_nullable_go_field_assignment_passes_the_value() {
    let input = r#"
import "go:fmt"
import "go:net/http"

fn main() {
  let mut server = http.Server { Addr: ":8080", .. }
  server.Handler = Some(http.NewServeMux())
  fmt.Println(server.Addr)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_a_field_path_reads_the_field_in_place() {
    let input = r#"
import "go:fmt"

enum Status { Pending, Done }

struct Task { status: Status }

impl Task {
  fn icon(self: Ref<Task>) -> string {
    match self.status {
      Status.Pending => "[ ]",
      Status.Done => "[x]",
    }
  }
}

fn main() {
  let t = Task { status: Status.Pending }
  fmt.Println(t.icon())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_a_field_path_with_a_guard_keeps_the_subject_temp() {
    let input = r#"
import "go:fmt"

struct Task { retries: Option<int> }

fn describe(t: Ref<Task>) -> string {
  match t.retries {
    Some(n) if n > 3 => "many",
    Some(_) => "some",
    None => "none",
  }
}

fn main() {
  fmt.Println(describe(&Task { retries: Some(1) }))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_a_field_path_whose_arm_rebinds_the_root_keeps_the_subject_temp() {
    let input = r#"
import "go:fmt"

struct Node { next: Option<int> }

fn main() {
  let t = Node { next: Some(2) }
  match t.next {
    Some(t) => fmt.Println(t),
    None => fmt.Println("end"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_on_a_field_path_reads_the_field_in_place() {
    let input = r#"
import "go:fmt"

struct Task { parent: Option<int> }

fn parent_of(item: Ref<Task>) -> int {
  let Some(id) = item.parent else { return -1 }
  id
}

fn main() {
  fmt.Println(parent_of(&Task { parent: Some(7) }))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_on_a_field_path_reads_the_field_each_iteration() {
    let input = r#"
import "go:fmt"

struct Cursor { next: Option<int> }

fn main() {
  let mut cursor = Cursor { next: Some(3) }
  while let Some(n) = cursor.next {
    fmt.Println(n)
    cursor.next = if n > 0 { Some(n - 1) } else { None }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn find_result_in_a_let_else_needs_no_subject_temp() {
    let input = r#"
import "go:fmt"

fn main() {
  let nums = [1, 2, 3]
  let Some(even) = nums.find(|n| n % 2 == 0) else { return }
  fmt.Println(even)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_bound_over_an_unmutated_slice_reads_len_in_the_header() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let args = os.Args
  for i in 1..args.length() {
    fmt.Println(args[i])
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_bound_over_a_mutated_slice_is_read_once() {
    let input = r#"
import "go:fmt"

fn main() {
  let mut items = [1, 2, 3]
  for i in 0..items.length() {
    items = items.append(i)
    fmt.Println(items.length())
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_map_fills_the_let_name_as_the_result() {
    let input = r#"
import "go:fmt"

struct Task { id: int, done: bool }

fn main() {
  let tasks = [Task { id: 1, done: false }, Task { id: 2, done: true }]
  let ids = tasks.map(|t| t.id)
  let open = tasks.filter(|t| !t.done)
  let total = tasks.fold(0, |sum, t| sum + t.id)
  fmt.Println(ids, open.length(), total)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_map_with_a_returning_lambda_keeps_the_helper_call() {
    let input = r#"
import "go:fmt"

fn main() {
  let nums = [1, 2, 3]
  let doubled = nums.map(|n| { return n * 2 })
  fmt.Println(doubled)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_propagate_in_call_args_binds_the_inner_pair_first() {
    let input = r#"
import "go:strconv"

fn double(n: int) -> Result<int, error> { Ok(n * 2) }

fn run() -> Result<int, error> {
  let d = double(strconv.Atoi("1")?)?
  Ok(d)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_on_slice_get_tests_bounds_and_indexes() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let Some(command) = os.Args.get(1) else {
    fmt.Println("usage: app <command>")
    return
  }
  fmt.Println(command)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_slice_get_with_a_variable_index_guards_both_bounds() {
    let input = r#"
fn pick(xs: Slice<int>, i: int) -> int {
  match xs.get(i) {
    Some(v) => v,
    None => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_on_array_get_indexes_the_array_directly() {
    let input = r#"
fn first(a: Array<int, 3>, i: int) -> int {
  if let Some(v) = a.get(i) { v } else { 0 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_get_with_call_operands_pins_them_once() {
    let input = r#"
fn xs() -> Slice<int> { [1, 2] }
fn idx() -> int { 1 }

fn run() -> int {
  let Some(v) = xs().get(idx()) else { return 0 }
  v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn is_some_on_slice_get_is_a_bounds_test() {
    let input = r#"
fn has(xs: Slice<int>, i: int) -> bool { xs.get(i).is_some() }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_get_through_a_ref_receiver_derefs_once() {
    let input = r#"
fn head(xs: Ref<Slice<int>>) -> int {
  let Some(v) = xs.get(0) else { return 0 }
  v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_on_slice_get_reads_after_the_bounds_test() {
    let input = r#"
fn sum(xs: Slice<int>) -> int {
  let mut i = 0
  let mut total = 0
  while let Some(x) = xs.get(i) {
    total = total + x
    i = i + 1
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_match_on_natives_binds_the_let_name_directly() {
    let input = r#"
fn pick(xs: Slice<int>, i: int) -> int {
  let v = match xs.get(i) { Some(v) => v, None => return -1 }
  v + 1
}

fn lookup(m: Map<string, int>, k: string) -> int {
  let v = match m.get(k) { Some(v) => v, None => return -1 }
  v + 1
}

fn first_even(nums: Slice<int>) -> int {
  let n = match nums.find(|n| n % 2 == 0) { Some(n) => n, None => return -1 }
  n + 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_find_uses_a_found_flag() {
    let input = r#"
fn first_even(nums: Slice<int>) -> int {
  match nums.find(|n| n % 2 == 0) {
    Some(n) => n,
    None => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_evaluates_an_effectful_default_before_the_error_test() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn fallback() -> int {
  fmt.Println("fallback ran")
  7
}

fn one() -> int {
  strconv.Atoi("1").unwrap_or(fallback())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_or_with_an_effectful_default_keeps_the_helper_call() {
    let input = r#"
import "go:fmt"
import "go:os"

fn fallback() -> int {
  fmt.Println("fallback ran")
  0
}

fn home_length() -> int {
  os.LookupEnv("HOME").map_or(fallback(), |home| home.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_evaluates_an_effectful_message_before_the_error_test() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn message() -> string {
  fmt.Println("message ran")
  "ctx"
}

fn two() -> Result<int, error> {
  let n = strconv.Atoi("2").wrap_err(message())?
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_wrap_and_default_arguments_preserve_eager_order() {
    let input = r#"
import "go:strconv"

fn choose(raw: string) -> int {
  let mut trace = ""
  let message = || -> string {
    trace = trace + "message;"
    "context"
  }
  let fallback = || -> int {
    trace = trace + "default;"
    7
  }
  let n = strconv.Atoi(raw).wrap_err(message()).unwrap_or(fallback())
  if trace != "message;default;" { panic(trace) }
  n
}

fn main() {
  if choose("1") != 1 || choose("bad") != 7 { panic("wrong result") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_wrap_evaluates_custom_display_on_success_and_failure() {
    let input = r#"
import "go:strconv"

#[display]
struct Label { describe: fn() -> string }

impl Label {
  fn string(self) -> string {
    self.describe()
  }
}

fn parse(raw: string, label: Label) -> Result<int, error> {
  let n = strconv.Atoi(raw).wrap_err(f"took {label}")?
  Ok(n)
}

fn main() {
  let mut seen = 0
  let describe = || -> string {
    seen = seen + 1
    "label"
  }
  let label = Label { describe }
  let good = parse("1", label).unwrap_or(0)
  if good != 1 || seen != 1 { panic("success skipped display") }
  let bad = parse("bad", label).is_ok()
  if bad || seen != 2 { panic("failure skipped display") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn eager_defaults_preserve_numeric_types() {
    let input = r#"
import "go:strconv"

fn shifted(sh: uint64) -> uint64 {
  strconv.ParseUint("bad", 10, 64).unwrap_or(1 << sh)
}

fn negative() -> int64 {
  strconv.ParseInt("bad", 10, 64).unwrap_or(-1)
}

fn main() {
  if shifted(63) != 9223372036854775808 || negative() != -1 { panic("wrong default") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_message_with_a_nested_propagate_keeps_the_outer_error() {
    let input = r#"
import "go:strconv"

fn three() -> Result<int, error> {
  let n = strconv.Atoi("x").wrap_err(f"{strconv.Atoi("0")?}")?
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn get_with_a_constant_index_go_rejects_keeps_the_helper() {
    let input = r#"
fn past_the_end(xs: Array<int, 2>) -> int {
  match xs.get(2) {
    Some(v) => v,
    None => -1,
  }
}

fn negative(xs: Slice<int>) -> int {
  match xs.get(-1) {
    Some(v) => v,
    None => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_tests_bounds_and_indexes() {
    let input = r#"
fn pick(xs: Slice<int>, i: int) -> int {
  let v = xs.get(i).unwrap_or(-1)
  v * 2
}

fn second(names: Slice<string>) -> string {
  names.get(1).unwrap_or("")
}

fn first(xs: Array<int, 3>) -> int {
  xs.get(0).unwrap_or(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_types_an_untyped_default() {
    let input = r#"
fn weight(xs: Slice<float64>, i: int) -> float64 {
  xs.get(i).unwrap_or(0)
}

fn wide(xs: Slice<int64>, i: int) -> int64 {
  let v = xs.get(i).unwrap_or(-1)
  v + 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_types_a_default_for_an_interface_element() {
    let input = r#"
import "go:fmt"

struct Label { text: string }

impl Label {
  pub fn string(self) -> string { self.text }
}

fn first(xs: Slice<Unknown>) -> Unknown {
  xs.get(0).unwrap_or(0)
}

fn named(stringers: Slice<fmt.Stringer>) -> fmt.Stringer {
  stringers.get(0).unwrap_or(Label { text: "fallback" })
}

fn main() {
  fmt.Println(first(["present"]), named([]).String())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_bridges_the_default_into_the_slot() {
    let input = r#"
import "go:fmt"

struct Thing { n: int }
interface Opt { fn find() -> Option<Ref<Thing>> }

struct Holder { value: Option<Ref<Thing>> }
impl Holder {
  fn find(self) -> Option<Ref<Thing>> { self.value }
}

fn seven() -> Option<int> { Some(7) }

fn main() {
  let xs: Slice<Unknown> = []
  let value = xs.get(0).unwrap_or(seven)
  match assert_type<fn() -> Option<int>>(value) {
    Some(f) => fmt.Println(f().unwrap_or(0)),
    None => panic("wrong function type"),
  }
  let opts: Slice<Opt> = []
  let fallback = Holder { value: None }
  let chosen = opts.get(0).unwrap_or(fallback)
  fmt.Println(chosen.find().is_none())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_map_get_bridges_the_default_into_the_slot() {
    let input = r#"
import "go:fmt"

struct Thing { n: int }
interface Opt { fn find() -> Option<Ref<Thing>> }

struct Holder { value: Option<Ref<Thing>> }
impl Holder {
  fn find(self) -> Option<Ref<Thing>> { self.value }
}

fn seven() -> Option<int> { Some(7) }

fn main() {
  let m = Map.new<string, Unknown>()
  let value = m.get("k").unwrap_or(seven)
  match assert_type<fn() -> Option<int>>(value) {
    Some(f) => fmt.Println(f().unwrap_or(0)),
    None => panic("wrong function type"),
  }
  let opts = Map.new<string, Opt>()
  let fallback = Holder { value: None }
  let chosen = opts.get("k").unwrap_or(fallback)
  fmt.Println(chosen.find().is_none())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_with_call_operands_pins_them_once() {
    let input = r#"
fn xs() -> Slice<int> { [1, 2] }
fn idx() -> int { 1 }

fn run() -> int {
  xs().get(idx()).unwrap_or(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_with_an_effectful_default_keeps_the_helper() {
    let input = r#"
import "go:fmt"

fn fallback() -> int {
  fmt.Println("fallback ran")
  0
}

fn pick(xs: Slice<int>, i: int) -> int {
  xs.get(i).unwrap_or(fallback())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_or_on_slice_get_branches_on_the_bounds_test() {
    let input = r#"
fn doubled(xs: Slice<int>, i: int) -> int {
  xs.get(i).map_or(0, |v| v * 2)
}

fn next(xs: Slice<int>, i: int) -> int {
  xs.get(i).map(|v| v + 1).unwrap_or(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_slice_get_gives_the_default_outside_the_bounds() {
    let input = r#"
struct Point { x: int, y: int }

fn main() {
  let xs = [10, 20, 30]
  let below = -1
  let past = 3
  let last = 2
  let fallback = -1
  if xs.get(below).unwrap_or(fallback) != -1 { panic("negative index") }
  if xs.get(past).unwrap_or(fallback) != -1 { panic("past the end") }
  if xs.get(last).unwrap_or(fallback) != 30 { panic("in bounds") }
  let points: Slice<Point> = []
  if points.get(0).unwrap_or(Point { x: 4, y: 5 }).x != 4 { panic("empty slice") }
  let weights: Slice<float64> = [1.5]
  if weights.get(1).unwrap_or(0) != 0.0 { panic("typed default") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn adjacent_find_matches_take_distinct_payload_names() {
    let input = r#"
import "go:fmt"

fn five(xs: Slice<int>) -> int {
  if let Some(x) = xs.find(|n| n > 1) {
    fmt.Println(x)
  }
  if let Some(x) = xs.find(|n| n > 2) {
    fmt.Println(x)
  }
  0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_default_with_a_nested_propagate_keeps_the_outer_error() {
    let input = r#"
import "go:strconv"

fn one() -> Result<int, error> {
  Ok(strconv.Atoi("bad").unwrap_or(strconv.Atoi("7")?))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrap_err_messages_run_where_nothing_reads_the_wrapped_error() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn message() -> string {
  fmt.Println("message ran")
  "ctx"
}

fn predicate() -> bool {
  strconv.Atoi("1").wrap_err(message()).is_err()
}

fn defaulted() -> int {
  strconv.Atoi("1").wrap_err(message()).unwrap_or(0)
}

fn let_else() -> int {
  let Ok(v) = strconv.Atoi("1").wrap_err(message()) else { return -1 }
  v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn shift_defaults_and_display_interpolations_run_before_the_error_test() {
    let input = r#"
import "go:strconv"
import "go:time"

fn three(d: time.Duration, sh: int) -> Result<int, error> {
  let a = strconv.Atoi("1").wrap_err(f"took {d}")?
  let b = strconv.Atoi("2").unwrap_or(1 << sh)
  Ok(a + b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_wrap_err_reads_an_earlier_message_before_a_later_effect() {
    let input = r#"
import "go:strconv"

fn four(initial: string) -> Result<int, error> {
  let mut text = initial
  let update = || -> string {
    text = "changed"
    "outer"
  }
  let n = strconv.Atoi("bad").wrap_err(text).wrap_err(update())?
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrapped_error_constructor_evaluates_its_argument_first() {
    let input = r#"
import "go:errors"
import "go:fmt"

fn message() -> string {
  fmt.Println("message ran")
  "ctx"
}

fn make_error() -> error {
  fmt.Println("make_error ran")
  errors.New("boom")
}

fn five() -> Result<int, error> {
  Err(make_error()).wrap_err(message())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn adjacent_wrapped_matches_take_fresh_payload_names() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn message() -> string {
  fmt.Println("message ran")
  "ctx"
}

fn six() -> int {
  let a = match strconv.Atoi("1").wrap_err(message()) {
    Ok(n) => n,
    Err(e) => {
      fmt.Println(e)
      0
    },
  }
  let b = match strconv.Atoi("2").wrap_err(message()) {
    Ok(n) => n,
    Err(e) => {
      fmt.Println(e)
      0
    },
  }
  a + b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn defaulted_let_that_calls_a_function_of_its_own_name_keeps_a_temp() {
    let input = r#"
import "go:strconv"

fn n() -> int { 9 }

fn seven() -> int {
  let n = strconv.Atoi("bad").unwrap_or(n())
  n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_header_parenthesizes_a_nested_generic_receiver() {
    let input = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn parse(self) -> Option<int> { Some(1) }
}

fn eight() -> int {
  if let Some(v) = Box { v: [1] }.parse() { v } else { 0 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn wrapped_error_variable_is_read_before_a_message_that_rebinds_it() {
    let input = r#"
import "go:errors"

fn two() -> Result<int, error> {
  let mut e = errors.New("before")
  let update = || -> string {
    e = errors.New("after")
    "context"
  }
  Err(e).wrap_err(update())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_map_over_a_function_of_its_own_name_keeps_a_temp() {
    let input = r#"
fn items() -> Slice<int> { [1, 2, 3] }

fn three() -> int {
  let items = items().filter(|x| x > 1)
  items.length()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_message_that_calls_a_function_of_the_let_name_keeps_a_temp() {
    let input = r#"
import "go:strconv"

fn n() -> int { 9 }

fn four() -> Result<int, error> {
  let n = strconv.Atoi("bad").wrap_err(f"{n()}")?
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn err_arm_closure_keeps_its_error_past_a_later_pair() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn message() -> string { "context" }

fn parse() -> Result<int, error> {
  let show = match strconv.Atoi("bad").wrap_err(message()) {
    Ok(_) => || fmt.Println("ok"),
    Err(err) => || fmt.Println(err),
  }
  let n = strconv.Atoi("2")?
  let _ = show()
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pairs_of_different_error_types_take_distinct_statuses() {
    let input = r#"
import "go:strconv"

pub interface AppError {
  fn Error() -> string
  fn status() -> int
}

fn first() -> Result<int, AppError> { Ok(1) }

fn run() -> Result<int, error> {
  let a = first()?
  let b = strconv.Atoi("2")?
  Ok(a + b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ignored_error_arm_still_runs_an_effectful_wrap_message() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn message() -> string {
  fmt.Println("message")
  "context"
}

fn main() {
  match strconv.Atoi("2").wrap_err(message()) {
    Ok(n) => fmt.Println(n),
    Err(_) => fmt.Println("bad"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_binding_sites_keep_a_temp_when_a_message_reads_the_let_name() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn n() -> string { "context" }

fn let_else() {
  let Ok(n) = strconv.Atoi("2").wrap_err(n()) else { return }
  fmt.Println(n)
}

fn let_match() {
  let n = match strconv.Atoi("2").wrap_err(n()) {
    Ok(x) => x,
    Err(_) => { return },
  }
  fmt.Println(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generated_names_avoid_package_functions() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn err() -> int { 3 }
fn n() -> string { "context" }
fn items() -> Slice<int> { [1, 2] }

fn status() -> Result<int, error> {
  let count = strconv.Atoi("2")?
  Ok(count + err())
}

fn arm_after_message() {
  match strconv.Atoi("2").wrap_err(n()) {
    Ok(n) => fmt.Println(n),
    Err(e) => fmt.Println(e),
  }
}

fn arm_in_other_arm() {
  match strconv.Atoi("bad") {
    Ok(n) => fmt.Println(n),
    Err(_) => fmt.Println(n()),
  }
}

fn find_arm() {
  match items().find(|x| x > 1) {
    Some(items) => fmt.Println(items),
    None => fmt.Println("none"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generated_names_avoid_renamed_package_functions() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn get_items() -> Slice<int> { [1, 2, 3] }

fn len() -> string { "context" }

fn direct_let() -> int {
  let getItems = 5
  getItems + get_items().length()
}

fn filtered_let() -> int {
  let getItems = get_items().filter(|x| x > 1)
  getItems.length() + get_items().length()
}

fn parameter(getItems: int) -> int {
  let (first, rest) = (getItems, 2)
  first + rest + get_items().length()
}

fn arm_in_other_arm() {
  match strconv.Atoi("bad") {
    Ok(len) => fmt.Println(len),
    Err(_) => fmt.Println(len()),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_bound_over_a_channel_length_keeps_the_bound_temp() {
    let input = r#"
import "go:fmt"

fn six() {
  let ch = Channel.buffered<int>(3)
  ch.send(1)
  ch.send(2)
  ch.send(3)
  let mut iterations = 0
  for _i in 1..ch.length() {
    let _ = ch.receive()
    iterations += 1
  }
  fmt.Println("iterations", iterations)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_of_the_return_type_returns_the_checked_value() {
    let input = r#"
fn check(n: int) -> Result<(), string> {
  if n > 0 { Ok(()) } else { Err("not positive") }
}

fn run(n: int) -> Result<(), string> {
  check(n)?
  check(n + 1)?
  Ok(())
}

fn main() {
  let _ = run(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tail_propagate_of_another_ok_type_keeps_the_check() {
    let input = r#"
fn read(n: int) -> Result<string, string> {
  if n > 0 { Ok("x") } else { Err("not positive") }
}

fn run(n: int) -> Result<(), string> {
  read(n)?
  Ok(())
}

fn main() {
  let _ = run(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tail_propagate_through_a_result_alias_returns_the_checked_value() {
    let input = r#"
type Outcome = Result<(), string>

fn check(n: int) -> Result<(), string> {
  if n > 0 { Ok(()) } else { Err("not positive") }
}

fn run(n: int) -> Outcome {
  check(n)?
  Ok(())
}

fn main() {
  let _ = run(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_of_the_return_type_through_an_alias_returns_the_checked_value() {
    let input = r#"
type Outcome = Result<int, string>

fn step() -> Outcome {
  Ok(1)
}

fn run() -> Result<int, string> {
  let n = step()?
  Ok(n + 1)
}

fn run_aliased() -> Outcome {
  let n = run()?
  Ok(n + 1)
}

fn main() {
  let _ = run_aliased()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_with_a_different_ok_type_rebuilds_the_failure() {
    let input = r#"
fn count() -> Result<int, string> {
  Ok(1)
}

fn label() -> Result<string, string> {
  let n = count()?
  Ok(f"{n}")
}

fn main() {
  let _ = label()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_a_try_block_of_the_same_type_returns_the_checked_value() {
    let input = r#"
fn risky(n: int) -> Result<int, string> {
  if n > 0 { Ok(n) } else { Err("bad") }
}

fn main() {
  let total = try {
    let a = risky(1)?
    let b = risky(2)?
    a + b
  }
  let _ = total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_an_option_local_in_a_try_block_returns_it() {
    let input = r#"
fn main() {
  let opt: Option<int> = Some(4)
  let doubled = try {
    let v = opt?
    v * 2
  }
  let _ = doubled
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_let_from_a_propagated_pair_reads_the_fused_value() {
    let input = r#"
fn hash(text: string) -> Result<(string, int), error> {
  Ok((text, text.length()))
}

fn run(text: string) -> Result<int, error> {
  let (hex, n) = hash(text)?
  let _ = hex
  Ok(n)
}

fn main() {
  let _ = run("abc")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_let_from_an_indexed_element_keeps_the_temp() {
    let input = r#"
import "go:fmt"

fn main() {
  let pairs = [(1, 2), (3, 4)]
  let (a, b) = pairs[0]
  fmt.Println(a, b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_tail_return_reads_the_try_result_in_place() {
    let input = r#"
import "go:errors"

fn parse_port(text: string) -> Result<int, error> {
  if text == "80" { Ok(80) } else { Err(errors.New("bad port")) }
}

fn address(host: string, port: string) -> Result<string, error> {
  try {
    let n = parse_port(port)?
    f"{host}:{n}"
  }
}

fn main() {
  let _ = address("localhost", "80")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_slice_get_tests_the_bounds() {
    let input = r#"
fn first_doubled(xs: Slice<int>) -> Option<int> {
  let x = xs.get(0)?
  Some(x * 2)
}

fn main() {
  let _ = first_doubled([1, 2])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_slice_get_in_value_position() {
    let input = r#"
fn sum_ends(xs: Slice<int>) -> Option<int> {
  Some(xs.get(0)? + xs.get(1)?)
}

fn main() {
  let _ = sum_ends([1, 2])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_array_get_with_a_constant_index() {
    let input = r#"
fn middle(arr: Array<int, 3>) -> Option<int> {
  let m = arr.get(1)?
  Some(m)
}

fn main() {
  let _ = middle([1, 2, 3])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_map_get_tests_the_key() {
    let input = r#"
fn lookup(m: Map<string, int>, k: string) -> Option<int> {
  let v = m.get(k)?
  Some(v + 1)
}

fn main() {
  let _ = lookup(Map.new<string, int>(), "a")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_find_runs_the_loop() {
    let input = r#"
fn first_big(xs: Slice<int>) -> Option<int> {
  let x = xs.find(|x| x > 2)?
  Some(x)
}

fn main() {
  let _ = first_big([1, 2, 3])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_closure_keeps_a_found_value_that_it_captures() {
    let input = r#"
fn propagated(xs: Slice<int>) -> Option<fn() -> int> {
  let x = xs.find(|x| x > 0)?
  Some(|| x)
}

fn let_else(xs: Slice<int>) -> Option<fn() -> int> {
  let Some(x) = xs.find(|x| x > 0) else { return None }
  Some(|| x + 1)
}

fn let_match(xs: Slice<int>) -> fn() -> int {
  let x = match xs.find(|x| x > 0) { Some(x) => x, None => return || -1 }
  || x * 10
}

fn ok_or(xs: Slice<int>) -> Result<fn() -> int, string> {
  let x = xs.find(|x| x > 0).ok_or("none")?
  Ok(|| x + 100)
}

fn test() {
  match propagated([0, 3]) {
    Some(g) => { if g() != 3 { panic("propagated") } },
    None => panic("propagated found nothing"),
  }
  match let_else([0, 3]) {
    Some(g) => { if g() != 4 { panic("let_else") } },
    None => panic("let_else found nothing"),
  }
  if let_match([0, 4])() != 40 { panic("let_match") }
  match ok_or([0, 5]) {
    Ok(g) => { if g() != 105 { panic("ok_or") } },
    Err(_) => panic("ok_or found nothing"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_get_with_a_call_receiver_pins_it() {
    let input = r#"
fn make_list() -> Slice<int> {
  [3, 4]
}

fn head() -> Option<int> {
  let x = make_list().get(0)?
  Some(x)
}

fn main() {
  let _ = head()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_slice_get_in_a_try_block() {
    let input = r#"
fn main() {
  let xs = [1, 2]
  let r = try {
    let x = xs.get(0)?
    x + 1
  }
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_get_as_a_statement() {
    let input = r#"
fn check(xs: Slice<int>) -> Option<int> {
  xs.get(0)?
  Some(1)
}

fn main() {
  let _ = check([1])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_get_with_a_nullable_return() {
    let input = r#"
fn head_slice(xss: Slice<Slice<int>>) -> Option<Slice<int>> {
  let xs = xss.get(0)?
  Some(xs)
}

fn main() {
  let _ = head_slice([[1], [2]])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_runs_payload_patterns() {
    let input = r#"
struct User { name: string, email: Option<string> }

fn find(users: Slice<User>, name: string) -> Option<User> {
  users.find(|u| u.name == name)
}

fn describe(users: Slice<User>, wanted: string) -> string {
  match find(users, wanted) {
    Some(User { name, email: Some(email) }) => f"{name} <{email}>",
    Some(User { name, email: None }) => f"{name} has no email",
    None => f"no user named {wanted}",
  }
}

fn test() {
  let users = [User { name: "alice", email: Some("a@example.com") }, User { name: "bob", email: None }]
  if describe(users, "alice") != "alice <a@example.com>" {
    panic("wrong description for a user with an email")
  }
  if describe(users, "bob") != "bob has no email" {
    panic("wrong description for a user without an email")
  }
  if describe(users, "carol") != "no user named carol" {
    panic("wrong description for a missing user")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_keeps_transfer_targets() {
    let input = r#"
struct Item { value: int }

fn item(n: int) -> Option<Item> {
  if n < 0 { None } else { Some(Item { value: n }) }
}

fn exercise() -> int {
  let mut total = 0
  for n in [-1, 0, 1, 2] {
    let v = match item(n) {
      None => continue,
      Some(Item { value: 0 }) => continue,
      Some(Item { value: 2 }) => break,
      Some(Item { value }) => value,
    }
    total += v
  }
  total
}

fn test() {
  if exercise() != 1 {
    panic("wrong transfer target")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_keeps_guarded_arm_on_tree() {
    let input = r#"
fn pick(n: int) -> Option<int> { if n < 0 { None } else { Some(n) } }

fn test() -> string {
  match pick(3) {
    Some(v) if v > 2 => "big",
    Some(_) => "small",
    None => "none",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_keeps_outer_catchall_on_tree() {
    let input = r#"
fn pick(n: int) -> Option<int> { if n < 0 { None } else { Some(n) } }

fn test() -> string {
  match pick(3) {
    Some(0) => "zero",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_keeps_outer_or_pattern_on_tree() {
    let input = r#"
fn pick(n: int) -> Option<int> { if n < 0 { None } else { Some(n) } }

fn test() -> int {
  match pick(3) {
    Some(0) | None => 0,
    Some(v) => v,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_leaves_two_arm_fusion_alone() {
    let input = r#"
fn pick(n: int) -> Option<int> { if n < 0 { None } else { Some(n) } }

fn test() -> string {
  match pick(3) {
    Some(_) => "found",
    None => "missing",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_shadows_outer_binding() {
    let input = r#"
struct Wrapped { value: int }

fn pick(n: int) -> Option<Wrapped> { if n < 0 { None } else { Some(Wrapped { value: n }) } }

fn test() {
  let value = 9
  let picked = match pick(3) {
    Some(Wrapped { value }) => value,
    None => 0,
  }
  if picked != 3 || value != 9 {
    panic("shadowed binding leaked")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_option_pair_match_propagates_from_arm() {
    let input = r#"
struct Wrapped { value: int }

fn pick(n: int) -> Option<Wrapped> { if n < 0 { None } else { Some(Wrapped { value: n }) } }

fn checked(n: int) -> Result<int, string> {
  if n > 0 { Ok(n) } else { Err("not positive") }
}

fn run(n: int) -> Result<int, string> {
  match pick(n) {
    Some(Wrapped { value }) => Ok(checked(value)?),
    None => Err("missing"),
  }
}

fn test() {
  match run(3) {
    Ok(v) => { if v != 3 { panic("wrong value") } },
    Err(_) => { panic("unexpected error") },
  }
  match run(0) {
    Ok(_) => { panic("expected an error") },
    Err(e) => { if e != "not positive" { panic("wrong error") } },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_result_call_bound_to_a_local_keeps_its_components() {
    let input = r#"
import "go:strconv"

fn parse(text: string) -> int {
  let parsed = strconv.Atoi(text)
  match parsed { Ok(value) => value, Err(_) => -1 }
}

fn parse_or_default(text: string) -> int {
  let parsed = strconv.Atoi(text)
  parsed.unwrap_or(7)
}

fn failed(text: string) -> bool {
  let parsed = strconv.Atoi(text)
  parsed.is_err()
}

fn test() {
  if parse("41") != 41 { panic("a parsed number should come back") }
  if parse("x") != -1 { panic("a failed parse should return minus one") }
  if parse_or_default("x") != 7 { panic("a failed parse should take the default") }
  if !failed("x") { panic("a failed parse should report failure") }
  if failed("2") { panic("a parsed number should not report failure") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_result_local_reuses_pair_after_status_inspection() {
    let input = r#"
import "go:strconv"

fn consume(result: Result<int, error>) -> int {
  match result { Ok(value) => value, Err(_) => -1 }
}

fn inspect(text: string) -> int {
  let result = strconv.Atoi(text)
  if result.is_ok() { consume(result) } else { consume(result) }
}

fn test() {
  if inspect("41") != 41 { panic("the successful result changed") }
  if inspect("x") != -1 { panic("the failed result changed") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_result_local_read_only_through_its_error_discards_the_value() {
    let input = r#"
import "go:strconv"

fn describe(text: string) -> string {
  let parsed = strconv.Atoi(text)
  match parsed { Ok(_) => "number", Err(e) => e.Error() }
}

fn failure(text: string) -> string {
  let parsed = strconv.Atoi(text)
  if let Err(e) = parsed { e.Error() } else { "" }
}

fn test() {
  if describe("4") != "number" { panic("a parsed number should describe as a number") }
  if failure("4") != "" { panic("a parsed number should have no failure") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_local_matched_against_a_literal_payload_stays_one_value() {
    let input = r#"
import "go:strconv"

fn lookup(m: Map<string, int>, key: string) -> string {
  let found = m.get(key)
  match found {
    Some(1) => "one",
    Some(_) => "other",
    None => "none",
  }
}

fn parse(text: string) -> string {
  let parsed = strconv.Atoi(text)
  if let Ok(1) = parsed { "one" } else { "other" }
}

fn pair(text: string) -> Option<(int, string)> {
  if text == "a" { Some((1, text)) } else { None }
}

fn nested(text: string) -> int {
  let found = pair(text)
  match found {
    Some((n, "a")) => n,
    Some(_) => -1,
    None => 0,
  }
}

fn test() {
  let mut m = Map.new<string, int>()
  m["a"] = 1
  if lookup(m, "a") != "one" { panic("a one should match") }
  if parse("1") != "one" || parse("2") != "other" { panic("a parsed one should match") }
  if nested("a") != 1 || nested("b") != 0 { panic("a nested payload should match") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagating_a_result_local_keeps_one_value() {
    let input = r#"
import "go:strconv"

fn parse(text: string) -> Result<int, error> {
  let parsed = strconv.Atoi(text)
  let n = parsed?
  Ok(n + 1)
}

fn test() {
  match parse("41") {
    Ok(n) => { if n != 42 { panic("a parsed number should gain one") } },
    Err(_) => panic("expected a parsed number"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_shadowing_name_does_not_count_as_a_read_of_the_local() {
    let input = r#"
import "go:strconv"

fn pair() -> (int, string) {
  (1, "a")
}

fn inner_block() -> string {
  let s = pair()
  {
    let s = (9, "z")
    if s.0 != 9 { panic("the inner tuple should be read") }
  }
  s.1
}

fn inner_closure(text: string) -> bool {
  let parsed = strconv.Atoi(text)
  let describe = |parsed: Result<int, error>| match parsed { Ok(v) => v, Err(_) => 0 }
  if describe(Ok(4)) != 4 { panic("the closure parameter should be read") }
  parsed.is_ok()
}

fn test() {
  if inner_block() != "a" { panic("the outer tuple should be read") }
  if !inner_closure("1") { panic("the outer parse should succeed") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_local_read_in_an_assignment_target_keeps_its_value() {
    let input = r#"
fn pair(n: int) -> (int, string) {
  (n, f"p{n}")
}

fn place(m: Map<string, int>) -> Slice<int> {
  let found = m.get("a")
  let mut xs = [0, 0, 0]
  xs[found.unwrap_or(0)] = 9
  xs
}

fn bump() -> Slice<int> {
  let p = pair(1)
  let mut xs = [0, 0, 0]
  xs[p.0] += 4
  xs
}

fn test() {
  if place(Map.from([("a", 2)]))[2] != 9 { panic("the found index should be written") }
  if bump()[1] != 4 { panic("the tuple index should be bumped") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_closure_name_does_not_hide_an_arm_payload() {
    let input = r#"
fn add(m: Map<string, int>) -> int {
  let opt = m.get("a")
  if let Some(v) = opt {
    let f = |opt: int| v + opt
    f(100)
  } else {
    0
  }
}

fn local(m: Map<string, int>) -> int {
  let opt = m.get("a")
  match opt {
    Some(v) => {
      let f = || {
        let opt = 100
        v + opt
      }
      f()
    },
    None => 0,
  }
}

fn test() {
  let m = Map.from([("a", 1)])
  if add(m) != 101 { panic("the closure parameter should not hide the payload") }
  if local(m) != 101 { panic("the closure local should not hide the payload") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_result_local_matched_with_a_guard_stays_one_value() {
    let input = r#"
import "go:strconv"

fn describe(text: string) -> string {
  let parsed = strconv.Atoi(text)
  match parsed {
    Err(_) if text == "" => "empty",
    Err(_) => "bad",
    Ok(_) => "number",
  }
}

fn test() {
  if describe("") != "empty" { panic("an empty text should describe as empty") }
  if describe("x") != "bad" { panic("a bad text should describe as bad") }
  if describe("4") != "number" { panic("a parsed number should describe as a number") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_result_call_used_as_a_value_wraps_its_go_results_in_one_call() {
    let input = r#"
import "go:os"
import "go:strconv"

struct CodeError { code: int }

impl CodeError {
  fn Error(self: Ref<CodeError>) -> string { f"code {self.code}" }
}

fn coded(n: int) -> Result<int, Ref<CodeError>> {
  if n < 0 { return Err(&CodeError { code: n }) }
  Ok(n)
}

fn describe(r: Result<int, error>) -> string {
  match r {
    Ok(n) => f"number {n}",
    Err(_) => "bad",
  }
}

fn failed<T, E>(r: Result<T, E>) -> bool {
  r.is_err()
}

fn both(a: string, b: string) -> bool {
  match (strconv.Atoi(a), strconv.Atoi(b)) {
    (Ok(_), Ok(_)) => true,
    _ => false,
  }
}

fn test() {
  if describe(strconv.Atoi("4")) != "number 4" { panic("a parsed number should describe as a number") }
  if !both("1", "2") || both("1", "x") { panic("both texts should parse") }
  if !failed(coded(-1)) { panic("a negative code should fail") }
  if !failed(os.Open("/nonexistent")) { panic("a missing file should not open") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_local_with_native_and_whole_value_uses_keeps_both() {
    let input = r#"
import "go:fmt"

fn takes(o: Option<int>) -> int {
  o.unwrap_or(0)
}

fn mixed(m: Map<string, int>, key: string) -> int {
  let found = m.get(key)
  if found.is_some() {
    fmt.Println("present")
  }
  takes(found)
}

fn reassigned(m: Map<string, int>, key: string) -> int {
  let mut found = m.get(key)
  found = Some(5)
  found.unwrap_or(0)
}

fn test() {
  let mut m = Map.new<string, int>()
  m["a"] = 1
  if mixed(m, "a") != 1 { panic("a present key should reach the wrapper") }
  if mixed(m, "b") != 0 { panic("a missing key should reach the default") }
  if reassigned(m, "b") != 5 { panic("a reassigned local should keep its wrapper") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_propagated_status_in_a_nested_block_keeps_a_live_component_status() {
    let input = r#"
import "go:strconv"

fn add(s: string, t: string) -> Result<int, error> {
  let r = strconv.Atoi(s)
  if t != "" {
    let y = strconv.Atoi(t)?
    match r {
      Ok(v) => return Ok(v + y),
      Err(e) => return Err(e),
    }
  }
  match r {
    Ok(v) => Ok(v),
    Err(e) => Err(e),
  }
}

fn test() {
  if add("x", "2").is_ok() { panic("a failed first parse should return its error") }
  if add("1", "2").unwrap_or(0) != 3 { panic("two parsed numbers should add up") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn matches_on_two_component_bindings_in_one_block_take_distinct_arm_names() {
    let input = r#"
import "go:strconv"

fn sum(s: string, t: string) -> int {
  let r = strconv.Atoi(s)
  let q = strconv.Atoi(t)
  let a = match q { Ok(n) => n, Err(_) => 0 }
  let b = match r { Ok(n) => n, Err(_) => 0 }
  a + b
}

fn first(m: Map<string, int>) -> int {
  let v = m.get("a")
  let mut seen = 0
  if let Some(n) = v {
    seen = n
  }
  match v {
    Some(n) => seen + n,
    None => seen,
  }
}

fn test() {
  if sum("1", "2") != 3 { panic("both parsed numbers should add up") }
  if first(Map.from([("a", 1)])) != 2 { panic("both reads should see the stored value") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_map_body_binding_named_like_the_result_takes_a_fresh_name() {
    let input = r#"
fn doubled(xs: Slice<int>) -> Slice<int> {
  let n = xs.map(|y| {
    let n = y * 2
    n + 1
  })
  n
}

fn test() {
  let out = doubled([1, 2])
  if out[0] != 3 || out[1] != 5 { panic("each element should be doubled plus one") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unwrap_or_on_a_component_binding_keeps_the_let_name() {
    let input = r#"
fn get_optional(flag: bool) -> Option<int> {
  if flag { Some(42) } else { None }
}

fn pick(flag: bool) -> int {
  let opt = get_optional(flag)
  let result = opt.unwrap_or(-1)
  result
}

fn test() {
  if pick(true) != 42 { panic("a present value should be returned") }
  if pick(false) != -1 { panic("a missing value should use the default") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_component_binding_in_an_assigned_block_keeps_its_components() {
    let input = r#"
fn pick(m: Map<string, int>, c: bool) -> int {
  let x = if c {
    let v = m.get("a")
    if v.is_some() { 1 } else { v.unwrap_or(2) }
  } else {
    0
  }
  x + 1
}

fn test() {
  if pick(Map.from([("a", 1)]), true) != 2 { panic("a present key should take the first arm") }
  if pick(Map.from([("b", 1)]), true) != 3 { panic("a missing key should take the default") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_component_binding_in_a_try_block_keeps_its_components() {
    let input = r#"
import "go:strconv"

fn add(s: string, t: string) -> Result<int, error> {
  try {
    let r = strconv.Atoi(s)
    let k = strconv.Atoi(t)?
    let n = r.unwrap_or(3)
    n + k
  }
}

fn test() {
  if add("x", "1").unwrap_or(0) != 4 { panic("a failed first parse should take the default") }
  if add("2", "x").is_ok() { panic("a failed second parse should return its error") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_component_binding_in_a_recover_block_keeps_its_components() {
    let input = r#"
fn lookup(m: Map<string, int>) -> Result<int, PanicValue> {
  recover {
    let v = m.get("a")
    v.unwrap_or(4)
  }
}

fn test() {
  if lookup(Map.from([("a", 1)])).unwrap_or(0) != 1 { panic("a present key should be returned") }
  if lookup(Map.from([("b", 1)])).unwrap_or(0) != 4 { panic("a missing key should take the default") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_err_propagate_on_go_calls_builds_the_error_on_failure() {
    let input = r#"
import "go:fmt"
import "go:os"
import "go:strconv"

fn parse(s: string) -> Result<int, error> {
  let n = strconv.Atoi(s).map_err(|e| fmt.Errorf("parse %s: %w", s, e))?
  Ok(n + 1)
}

fn remove(path: string) -> Result<(), error> {
  os.Remove(path).map_err(|e| fmt.Errorf("remove: %w", e))?
  Ok(())
}

fn tail(s: string) -> Result<int, error> {
  strconv.Atoi(s).map_err(|e| fmt.Errorf("tail: %w", e))
}

fn test() {
  if parse("1").unwrap_or(0) != 2 { panic("a number should parse") }
  if parse("x").is_ok() { panic("a word should fail") }
  if remove("/nonexistent/lisette").is_ok() { panic("a missing file should fail") }
  if tail("x").is_ok() { panic("a tail map_err should fail") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_err_propagate_keeps_the_prelude_call_for_an_escaping_closure() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn parse(s: string) -> Result<int, error> {
  let n = strconv.Atoi(s).map_err(|e| {
    if s == "" {
      return e
    }
    fmt.Errorf("parse %s: %w", s, e)
  })?
  Ok(n)
}

fn test() {
  if parse("2").unwrap_or(0) != 2 { panic("a number should parse") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_err_propagate_on_tagged_results_maps_the_error_on_failure() {
    let input = r#"
import "go:strconv"

enum Failure {
  Io(string),
  Parse(error),
}

fn failed(message: string) -> string {
  f"failed: {message}"
}

fn load(ok: bool) -> Result<(int, string), string> {
  if ok { Ok((1, "one")) } else { Err("boom") }
}

fn named(ok: bool) -> Result<int, string> {
  let (n, _) = load(ok).map_err(failed)?
  Ok(n)
}

fn variant(ok: bool) -> Result<int, Failure> {
  let (n, _) = load(ok).map_err(Failure.Io)?
  Ok(n)
}

fn lambda(ok: bool) -> Result<int, string> {
  let (n, _) = load(ok).map_err(|e| f"loading: {e}")?
  Ok(n)
}

fn chained(ok: bool) -> Result<int, string> {
  let (n, _) = load(ok).map_err(|e| f"loading: {e}").map_err(failed)?
  Ok(n)
}

fn local(ok: bool) -> Result<int, string> {
  let result = load(ok)
  let (n, _) = result.map_err(failed)?
  Ok(n)
}

fn discarded(ok: bool) -> Result<(), string> {
  let _ = load(ok).map_err(failed)?
  Ok(())
}

fn go_call(s: string) -> Result<int, Failure> {
  let n = strconv.Atoi(s).map_err(Failure.Parse)?
  Ok(n)
}

fn test() {
  if named(true).unwrap_or(0) != 1 { panic("an ok result should pass") }
  if named(false) != Err("failed: boom") { panic("a named mapper should run") }
  if variant(false).is_ok() { panic("a variant mapper should fail") }
  if lambda(false) != Err("loading: boom") { panic("a lambda mapper should run") }
  if chained(false) != Err("failed: loading: boom") { panic("chained mappers should run in order") }
  if local(false) != Err("failed: boom") { panic("a local result should map") }
  if discarded(false).is_ok() { panic("a discarded result should fail") }
  if go_call("x").is_ok() { panic("a word should fail") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_err_propagate_keeps_the_prelude_call_for_a_field_or_bound_method() {
    let input = r#"
struct Handler {
  map: fn(string) -> string,
  label: string,
}

impl Handler {
  fn load(self: mut Ref<Handler>, ok: bool) -> Result<int, string> {
    self.map = |e: string| f"replaced {e}"
    if ok { Ok(1) } else { Err("boom") }
  }

  fn describe(self, e: string) -> string {
    f"{self.label}: {e}"
  }

  fn through_field(self: mut Ref<Handler>, ok: bool) -> Result<int, string> {
    let n = self.load(ok).map_err(self.map)?
    Ok(n)
  }

  fn through_method(self: mut Ref<Handler>, ok: bool) -> Result<int, string> {
    let n = self.load(ok).map_err(self.describe)?
    Ok(n)
  }
}

fn test() {
  let mut h = Handler { map: |e: string| f"original {e}", label: "h" }
  if h.through_field(false) != Err("replaced boom") { panic("the field is read after the call") }
  if h.through_method(false) != Err("h: boom") { panic("the method should run") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_err_propagate_runs_a_mapper_whose_result_the_next_mapper_ignores() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn logged(e: string) -> string {
  fmt.Println("logged:", e)
  e
}

fn load(ok: bool) -> Result<int, string> {
  if ok { Ok(1) } else { Err("boom") }
}

fn wildcard(ok: bool) -> Result<int, string> {
  let n = load(ok).map_err(logged).map_err(|_| "failed")?
  Ok(n)
}

fn unread(ok: bool) -> Result<int, string> {
  let n = load(ok).map_err(logged).map_err(|_e| "failed")?
  Ok(n)
}

fn go_call(s: string) -> Result<int, string> {
  let n = strconv.Atoi(s).map_err(|e| logged(e.Error())).map_err(|_| "not a number")?
  Ok(n)
}

fn test() {
  if wildcard(false) != Err("failed") { panic("the last mapper should win") }
  if unread(false) != Err("failed") { panic("an unread parameter should not bind") }
  if go_call("x") != Err("not a number") { panic("a word should fail") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ok_or_propagate_tests_the_source_in_place() {
    let input = r#"
import "go:errors"

fn lookup(db: Map<int, string>, id: int) -> Result<string, error> {
  let name = db.get(id).ok_or(errors.New("not found"))?
  Ok(name)
}

fn first(xs: Slice<int>) -> Result<int, error> {
  let x = xs.get(0).ok_or_else(|| errors.New(f"empty after {xs.length()}"))?
  Ok(x)
}

fn test() {
  let db = Map.from([(1, "ann")])
  if lookup(db, 1).unwrap_or("") != "ann" { panic("a present key should be found") }
  if lookup(db, 2).is_ok() { panic("a missing key should fail") }
  if first([7]).unwrap_or(0) != 7 { panic("a first element should be found") }
  if first([]).is_ok() { panic("an empty slice should fail") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_propagate_discards_and_binds_the_ok_value() {
    let input = r#"
import "go:errors"
import "go:fmt"
import "go:strconv"

fn option_targets(db: Map<int, string>) -> Option<string> {
  db.get(1)?
  let _ = db.get(2)?
  let name = db.get(3)?
  Some(name)
}

fn mapped_targets(db: Map<int, string>, s: string) -> Result<int, error> {
  strconv.Atoi(s).map_err(|e| fmt.Errorf("first: %w", e))?
  let _ = db.get(1).ok_or(errors.New("missing"))?
  let n = strconv.Atoi(s).map_err(|e| fmt.Errorf("third: %w", e))?
  Ok(n)
}

fn call_targets(s: string) -> Result<int, error> {
  strconv.Atoi(s)?
  let _ = strconv.Atoi(s)?
  let n = strconv.Atoi(s)?
  Ok(n)
}

fn test() {
  let db = Map.from([(1, "a"), (2, "b"), (3, "c")])
  if option_targets(db) != Some("c") { panic("every key is present") }
  if mapped_targets(db, "4").unwrap_or(0) != 4 { panic("a number should parse") }
  if call_targets("x").is_ok() { panic("a word should fail") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ok_arm_payload_patterns_test_the_call_once() {
    let input = r#"
import "go:errors"
import "go:strconv"

fn pair(a: string) -> Result<(int, int), error> {
  if a == "" { return Err(errors.New("empty")) }
  let x = strconv.Atoi(a)?
  Ok((x, x))
}

fn sum(a: string) -> int {
  match pair(a) {
    Ok((x, y)) => x + y,
    Err(_) => -1,
  }
}

fn describe(s: string) -> string {
  match strconv.Atoi(s) {
    Ok(1) => "one",
    Ok(n) => if n > 1 { "many" } else { "few" },
    Err(e) => e.Error(),
  }
}

fn first_or_zero(a: string) -> int {
  if let Ok((x, _)) = pair(a) {
    return x
  }
  0
}

fn test() {
  if sum("2") != 4 { panic("a pair should add up") }
  if sum("") != -1 { panic("a failed pair should return minus one") }
  if describe("1") != "one" { panic("one should match its literal arm") }
  if describe("5") != "many" { panic("five should match the binding arm") }
  if describe("x") == "one" { panic("a word should take the error arm") }
  if first_or_zero("3") != 3 { panic("if let should bind the first element") }
  if first_or_zero("") != 0 { panic("if let should skip a failure") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ok_let_else_destructures_after_the_else_block() {
    let input = r#"
import "go:errors"

fn pair(a: string) -> Result<(int, int), error> {
  if a == "" { Err(errors.New("empty")) } else { Ok((1, 2)) }
}

fn total(a: string) -> int {
  let x = 50
  let Ok((x, y)) = pair(a) else {
    return x
  }
  x + y
}

fn test() {
  if total("a") != 3 { panic("a pair should add up") }
  if total("") != 50 { panic("the else block should read the outer name") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flat_tuple_payloads_wrap_nilable_option_slots() {
    let input = r#"
struct Data { n: int }

fn pair() -> Result<(Option<Ref<Data>>, int), error> {
  let x = Data { n: 7 }
  Ok((Some(&x), 8))
}

fn absent() -> Result<(Option<Ref<Data>>, int), error> {
  Ok((None, 2))
}

fn maybe() -> Option<(Option<Ref<Data>>, int)> {
  let x = Data { n: 7 }
  Some((Some(&x), 8))
}

fn sum() -> Result<int, error> {
  let (a, b) = pair()?
  let Some(x) = a else { return Ok(-1) }
  Ok(x.n + b)
}

fn sum_option() -> Option<int> {
  let (a, b) = maybe()?
  let Some(x) = a else { return Some(-1) }
  Some(x.n + b)
}

fn test() {
  match sum() {
    Ok(n) => if n != 15 { panic("a pair should add up") },
    Err(_) => panic("a pair should succeed"),
  }
  match sum_option() {
    Some(n) => if n != 15 { panic("an option pair should add up") },
    None => panic("an option pair should be present"),
  }
  match absent() {
    Ok((None, 2)) => {},
    _ => panic("a nil slot should become None"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flat_tuple_payloads_of_generic_callables_keep_tagged_option_slots() {
    let input = r#"
struct Data { n: int }

struct Box<T> { value: T }

interface Source<T> {
  fn take() -> Result<(Option<T>, int), error>
}

impl<T> Box<T> {
  fn pair(self) -> Result<(Option<T>, int), error> {
    Ok((Some(self.value), 8))
  }

  fn take(self) -> Result<(Option<T>, int), error> {
    Ok((Some(self.value), 8))
  }

  fn maybe(self) -> Option<(Option<T>, int)> {
    Some((Some(self.value), 8))
  }
}

fn pair<T>(value: T) -> Result<(Option<T>, int), error> {
  Ok((Some(value), 8))
}

fn maybe<T>(value: T) -> Option<(Option<T>, int)> {
  Some((Some(value), 8))
}

fn check(result: Result<(Option<Ref<Data>>, int), error>, label: string) {
  match result {
    Ok((Some(value), n)) => if value.n + n != 15 { panic(label) },
    _ => panic(label),
  }
}

fn through_source(source: Source<Ref<Data>>) -> Result<(Option<Ref<Data>>, int), error> {
  source.take()
}

fn propagate(data: Ref<Data>) -> Result<int, error> {
  let (value, n) = pair(data)?
  let Some(v) = value else { return Ok(-1) }
  Ok(v.n + n)
}

fn propagate_option(data: Ref<Data>) -> Option<int> {
  let (value, n) = maybe(data)?
  let Some(v) = value else { return Some(-1) }
  Some(v.n + n)
}

fn test() {
  let data = Data { n: 7 }
  let boxed = Box { value: &data }
  check(pair(&data), "free")
  check(boxed.pair(), "method")
  let f = pair
  check(f(&data), "function value")
  let g = boxed.pair
  check(g(), "method value")
  check(through_source(boxed), "interface")
  match maybe(&data) {
    Some((Some(value), n)) => if value.n + n != 15 { panic("option free") },
    _ => panic("option free"),
  }
  match boxed.maybe() {
    Some((Some(value), n)) => if value.n + n != 15 { panic("option method") },
    _ => panic("option method"),
  }
  match propagate(&data) {
    Ok(15) => {},
    _ => panic("propagate"),
  }
  if propagate_option(&data) != Some(15) { panic("propagate option") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flat_tuple_payload_tail_call_forwards_only_matching_slots() {
    let input = r#"
struct Data { n: int }

struct Box<T> { value: T }

impl<T> Box<T> {
  fn pair(self) -> Result<(Option<T>, int), error> {
    Ok((Some(self.value), 8))
  }
}

fn generic<T>(value: T) -> Result<(Option<T>, int), error> {
  Ok((Some(value), 8))
}

fn generic_option<T>(value: T) -> Option<(Option<T>, int)> {
  Some((Some(value), 8))
}

fn concrete(value: Ref<Data>) -> Result<(Option<Ref<Data>>, int), error> {
  generic(value)
}

fn concrete_option(value: Ref<Data>) -> Option<(Option<Ref<Data>>, int)> {
  generic_option(value)
}

fn concrete_method(value: Ref<Data>) -> Result<(Option<Ref<Data>>, int), error> {
  Box { value: value }.pair()
}

fn same(value: Ref<Data>) -> Result<(Option<Ref<Data>>, int), error> {
  concrete(value)
}

fn test() {
  let data = Data { n: 7 }
  match concrete(&data) {
    Ok((Some(value), n)) => if value.n + n != 15 { panic("free") },
    _ => panic("free"),
  }
  match concrete_option(&data) {
    Some((Some(value), n)) => if value.n + n != 15 { panic("option") },
    _ => panic("option"),
  }
  match concrete_method(&data) {
    Ok((Some(value), n)) => if value.n + n != 15 { panic("method") },
    _ => panic("method"),
  }
  match same(&data) {
    Ok((Some(value), n)) => if value.n + n != 15 { panic("same") },
    _ => panic("same"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flat_tuple_payloads_test_the_status_without_building_the_result() {
    let input = r#"
import "go:errors"
import "go:strconv"

fn pair(a: string, b: string) -> Result<(int, int), error> {
  Ok((strconv.Atoi(a)?, strconv.Atoi(b)?))
}

fn nested() -> Result<(int, (string, bool)), error> {
  Ok((1, ("s", true)))
}

fn find(n: int) -> Option<(int, string)> {
  if n == 0 { return None }
  Some((n, "found"))
}

fn statements() -> Result<int, error> {
  pair("1", "1")?
  let (_, _) = pair("1", "2")?
  let (n, (s, flag)) = nested()?
  if s != "s" || !flag { return Err(errors.New("nested")) }
  let x = pair("3", "4")?.0 + 1
  let whole = pair("5", "6")?
  let (f, g) = pair("2", "2").map_err(|err| errors.New(f"ctx: {err}"))?
  Ok(n + x + whole.0 + whole.1 + f + g)
}

fn options(n: int) -> Option<int> {
  find(n)?
  let (value, label) = find(n)?
  if label != "found" { return None }
  Some(value + find(n)?.0)
}

fn matched(a: string) -> int {
  match pair(a, "1") {
    Ok((x, y)) => x + y,
    Err(_) => -1,
  }
}

fn test() {
  match statements() {
    Ok(v) => if v != 1 + 4 + 11 + 4 { panic(f"statements {v}") },
    Err(e) => panic(f"statements {e}"),
  }
  match pair("x", "1").map_err(|err| errors.New(f"ctx: {err}")) {
    Ok(_) => panic("map_err ok"),
    Err(e) => if !e.Error().starts_with("ctx: ") { panic("map_err message") },
  }
  if options(3) != Some(6) { panic("options") }
  if options(0) != None { panic("options none") }
  if matched("2") != 3 || matched("x") != -1 { panic("matched") }
  if let Some((v, _)) = find(4) {
    if v != 4 { panic("if let") }
  } else {
    panic("if let none")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn some_tuple_patterns_on_flat_options_test_the_flag() {
    let input = r#"
fn pair() -> Option<(int, int)> { Some((7, 8)) }

fn test() {
  if let Some((a, b)) = pair() { if a + b != 15 { panic("if let") } }
  let Some((c, d)) = pair() else { panic("none") }
  if c + d != 15 { panic("let else") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn some_tuple_payloads_from_lisette_functions_test_the_call_once() {
    let input = r#"
fn split(s: string) -> Option<(string, int)> {
  if s == "" { None } else { Some((s, s.length())) }
}

fn size(s: string) -> int {
  match split(s) {
    Some((_, n)) => n,
    None => -1,
  }
}

fn name(s: string) -> Option<string> {
  let (word, _) = split(s)?
  Some(word)
}

fn fallback(s: string) -> int {
  let pair = split(s).unwrap_or(("none", 0))
  pair.1
}

fn test() {
  if size("abc") != 3 { panic("a word should report its size") }
  if size("") != -1 { panic("an empty word should report minus one") }
  if name("abc").unwrap_or("") != "abc" { panic("a word should keep its name") }
  if name("").is_some() { panic("an empty word should have no name") }
  if fallback("") != 0 { panic("a missing pair should use the default") }
  if fallback("ab") != 2 { panic("a present pair should keep its size") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn operands_read_twice_are_evaluated_once() {
    let input = r#"
fn counted(calls: mut Ref<int>, xs: Slice<int>) -> Slice<int> {
  calls.* += 1
  xs
}

fn position(calls: mut Ref<int>, i: int) -> int {
  calls.* += 1
  i
}

fn test() {
  let mut base_calls = 0
  let mut index_calls = 0
  let Some(v) = counted(&base_calls, [1, 2]).get(position(&index_calls, 1)) else {
    panic("the element was missing")
  }
  if v != 2 || base_calls != 1 || index_calls != 1 { panic("get evaluated an operand twice") }
  let tail = counted(&base_calls, [1, 2, 3])[1..]
  if tail.length() != 2 || base_calls != 2 { panic("slicing evaluated its base twice") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn two_defaults_on_one_local_read_their_own_values() {
    let input = r#"
import "go:strconv"

fn test() {
  let mut m = Map.new<string, int>()
  m["a"] = 1
  let v = m.get("zz")
  let total = v.unwrap_or(1) + v.unwrap_or(2)
  if total != 3 { panic(f"two defaults on a lookup gave {total}") }
  let r = strconv.Atoi("bad")
  let pair = (r.unwrap_or(7), r.unwrap_or(8))
  if pair.0 != 7 || pair.1 != 8 { panic("two defaults on a result read one payload") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_default_on_a_unit_payload_has_nothing_to_assign() {
    let input = r#"
import "go:fmt"

fn test() {
  let mut seen = Map.new<string, ()>()
  seen["a"] = ()
  let marker = seen.get("q").unwrap_or(())
  fmt.Println(marker)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_qualified_option_arms_fuse_like_bare_arms() {
    let input = r#"
type Opt = Option<int>

fn matched(m: Map<string, int>) -> int {
  match m.get("a") {
    Opt.Some(n) => n + 1,
    Opt.None => 0,
  }
}

fn let_else(m: Map<string, int>) -> int {
  let Opt.Some(n) = m.get("a") else { return 0 }
  n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_qualified_result_arms_fuse_like_bare_arms() {
    let input = r#"
import "go:strconv"

type Res = Result<int, error>

fn matched(text: string) -> int {
  match strconv.Atoi(text) {
    Res.Ok(n) => n + 1,
    Res.Err(_) => 0,
  }
}

fn let_else(text: string) -> int {
  let Res.Ok(n) = strconv.Atoi(text) else { return 0 }
  n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_qualified_option_constructors_lower_like_bare_constructors() {
    let input = r#"
type Opt = Option<int>

fn early(n: int) -> Option<int> {
  if n > 0 { return Opt.Some(n) }
  Opt.None
}

fn tail() -> Opt { Opt.Some(1) }

fn bound() -> Option<int> {
  let a = Opt.Some(3)
  a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_qualified_result_constructors_lower_like_bare_constructors() {
    let input = r#"
import "go:errors"

type Res = Result<int, error>
type Text = Result<int, string>

fn lowered(n: int) -> Res {
  if n > 0 { return Res.Ok(n) }
  Res.Err(errors.New("negative"))
}

fn tagged(n: int) -> Text {
  if n > 0 { return Text.Ok(n) }
  Text.Err("negative")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_qualified_partial_constructors_lower_like_qualified_constructors() {
    let input = r#"
type Par = Partial<int, error>

fn read(n: int, e: error) -> Par {
  if n > 0 { return Par.Ok(n) }
  if n < -1 { return Par.Both(n, e) }
  Par.Err(e)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_qualified_err_arm_does_not_bind_the_value_component() {
    let input = r#"
import "go:fmt"
import "go:strconv"

type Res = Result<int, error>

fn parse(text: string) -> int {
  let r = strconv.Atoi(text)
  match r {
    Ok(_) => 1,
    Res.Err(e) => {
      fmt.Println(e)
      0
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_option_match_payload_write() {
    let input = r#"
fn test() {
  let mut rows = [[1]]
  match rows.get(0) {
    Some(row) => { row[0] = 9 },
    None => (),
  }
  if rows[0][0] != 9 { panic("the payload write should reach the original slice") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_option_if_let_payload_write() {
    let input = r#"
fn test() {
  let mut rows = [[1]]
  if let Some(row) = rows.get(0) {
    row[0] = 9
  }
  if rows[0][0] != 9 { panic("the payload write should reach the original slice") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_result_match_payload_write() {
    let input = r#"
fn fetch(xs: mut Slice<int>) -> Result<mut Slice<int>, error> {
  Ok(xs)
}

fn test() {
  let mut xs = [1]
  match fetch(xs) {
    Ok(row) => { row[0] = 9 },
    Err(_) => (),
  }
  if xs[0] != 9 { panic("the payload write should reach the original slice") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_go_result_binding_shares_a_struct_field_name() {
    let input = r#"
import "go:strconv"

struct Target {
  name: string,
  value: int,
}

fn compile(name: string) -> Result<Target, error> {
  let ready: Result<(), error> = Ok(())
  match ready {
    Result.Err(error) => Err(error),
    Result.Ok(_) => {
      match strconv.Atoi(name) {
        Result.Ok(value) => Ok(Target { name, value }),
        Result.Err(error) => Err(error),
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_test_after_logical_and_nests_the_if() {
    let input = r#"
struct Field { name: string, required: bool }

fn missing(fields: Slice<Field>, values: Map<string, string>) -> Slice<string> {
  let mut names = []
  for field in fields {
    if field.required && values.get(field.name).is_none() {
      names = names.append(field.name)
    }
  }
  names
}

fn label(values: Map<string, string>, strict: bool) -> string {
  if strict && values.get("mode").is_some() {
    "set"
  } else {
    "unset"
  }
}

fn test() {
  let fields = [
    Field { name: "host", required: true },
    Field { name: "port", required: true },
    Field { name: "tag", required: false },
  ]
  let values = Map.from([("host", "localhost")])
  let names = missing(fields, values)
  if names.length() != 1 || names[0] != "port" { panic("only port should be missing") }
  if label(values, true) != "unset" { panic("mode is not set") }
  if label(Map.from([("mode", "fast")]), true) != "set" { panic("mode is set") }
  if label(Map.from([("mode", "fast")]), false) != "unset" { panic("strict is false") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_lisette_ref_result_has_no_nil_check() {
    let input = r#"
struct Point { x: int }

fn f() -> Result<Ref<Point>, error> {
  Ok(&Point { x: 1 })
}

fn g() -> Result<int, error> {
  let p = f()?
  Ok(p.x)
}

fn h() -> int {
  match f() {
    Ok(p) => p.x,
    Err(_) => 0,
  }
}

fn main() {
  let _ = g()
  let _ = h()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_bound_go_pair_match_with_unused_ok_payload() {
    let input = r#"
import "go:strconv"

fn main() {
  let r = strconv.Atoi("1")
  match r {
    Ok(v) => {},
    Err(e) => { let _ = e },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_bound_go_pair_match_with_empty_arms() {
    let input = r#"
import "go:strconv"

fn main() {
  let r = strconv.Atoi("1")
  match r {
    Ok(_) => {},
    Err(_) => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn discard_of_payload_with_unresolved_type() {
    let input = r#"
fn test() -> int {
  let r = Ok(1)
  let total = match r {
    Ok(v) => v,
    Err(e) => {
      let _ = e
      0
    },
  }
  let o = None
  match o {
    Some(x) => {
      let _ = x
      total
    },
    None => total + 1,
  }
}
"#;
    assert_emit_snapshot!(input);
}
