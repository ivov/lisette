use crate::_harness::infer::infer;
use crate::{assert_emit_snapshot, assert_emit_snapshot_with_go_typedefs};

#[test]
fn binary_addition() {
    let input = r#"
fn test() -> int {
  1 + 2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_subtraction() {
    let input = r#"
fn test() -> int {
  10 - 5
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_multiplication() {
    let input = r#"
fn test() -> int {
  3 * 4
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_division() {
    let input = r#"
fn test() -> int {
  20 / 4
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_modulo() {
    let input = r#"
fn test() -> int {
  10 % 3
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_equality() {
    let input = r#"
fn test() -> bool {
  5 == 5
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_inequality() {
    let input = r#"
fn test() -> bool {
  5 != 3
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_less_than() {
    let input = r#"
fn test() -> bool {
  3 < 5
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn less_than_negative_number() {
    let input = r#"
fn test() -> bool {
  let n = 5;
  n < -3
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_greater_than() {
    let input = r#"
fn test() -> bool {
  7 > 2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_less_than_or_equal() {
    let input = r#"
fn test() -> bool {
  5 <= 5
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_greater_than_or_equal() {
    let input = r#"
fn test() -> bool {
  10 >= 5
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_logical_and() {
    let input = r#"
fn test() -> bool {
  true && false
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_logical_or() {
    let input = r#"
fn test() -> bool {
  true || false
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_logical_and_short_circuits_rhs_with_setup() {
    let input = r#"
fn track(flag: mut Ref<bool>) -> Result<int, error> {
  flag.* = true
  Ok(1)
}

fn test() {
  let mut ran = false
  if false && track(&ran).is_ok() {
    panic("body should not run")
  }
  if ran {
    panic("rhs evaluated despite short-circuit")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_logical_or_short_circuits_rhs_with_setup() {
    let input = r#"
fn track(flag: mut Ref<bool>) -> Result<int, error> {
  flag.* = true
  Ok(1)
}

fn test() {
  let mut ran = false
  if true || track(&ran).is_ok() {
    if ran {
      panic("rhs evaluated despite short-circuit")
    }
    return
  }
  panic("if-body should run")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn logical_operand_with_one_temp_folds_into_the_expression() {
    let input = r#"
import "go:encoding/json"
import "go:net/url"

fn has_user(u: Ref<url.URL>) -> bool {
  u.Host == "" || u.User.is_some()
}

fn decodes(text: string, items: mut Ref<Slice<int>>) -> bool {
  text.starts_with("[") && json.Unmarshal(text as Slice<byte>, items).is_ok()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_logical_operands_with_setup_nest_their_ifs() {
    let input = r#"
fn both(m: Map<string, int>, a: string, b: string) -> bool {
  m.get(a).is_some() || (b != "" && m.get(b).is_some())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn logical_operand_with_setup_in_a_while_condition_reruns_each_pass() {
    let input = r#"
fn count(xs: Slice<string>) -> int {
  let mut i = 0
  while i < xs.length() && xs[i].runes().all(|r| r >= '0' && r <= '9') {
    i += 1
  }
  i
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unary_negation() {
    let input = r#"
fn test() -> int {
  -42
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unary_double_negation_cannot_lex_as_decrement() {
    let input = r#"
fn test(x: int) -> int {
  - -x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unary_logical_not() {
    let input = r#"
fn test() -> bool {
  !true
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_struct_named_like_a_builtin_collection_is_comparable() {
    let input = r#"
import "go:go/types"

fn same(a: types.Slice, b: types.Slice, c: types.Map, d: types.Map) -> bool {
  a == b && c != d
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn negated_float_comparison_keeps_not() {
    let input = r#"
type Score = float64

fn test(a: float64, b: float64, c: Score, d: Score) -> bool {
  !(a < b) && !(c <= d)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn negated_generic_comparison_keeps_not() {
    let input = r#"
fn test<T: Ordered>(a: T, b: T) -> bool {
  !(a > b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn negated_int_comparison_flips() {
    let input = r#"
fn test(a: int, b: int, s: string, t: string) -> bool {
  !(a < b) && !(s < t)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn negated_float_equality_flips() {
    let input = r#"
fn test(a: float64, b: float64) -> bool {
  !(a == b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unary_not_skips_operator_text_inside_string_literal() {
    let input = r#"
fn test(s: string) -> bool {
  !("x == y" == s)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unary_not_does_not_flip_comparison_inside_call_argument() {
    let input = r#"
fn always_false(b: bool) -> bool { false }

fn test(x: int, y: int) -> bool {
  !always_false(x == y)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_expression() {
    let input = r#"
fn test() -> int {
  (1 + 2) * 3
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_indexing() {
    let input = r#"
fn test(arr: Slice<int>) {
  arr[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_field_access() {
    let input = r#"
struct Point { x: int, y: int }

fn test(p: Point) {
  p.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_autofill_lisette_primitives() {
    let input = r#"
struct Conf { name: string, count: int, on: bool }

fn test() -> Conf {
  Conf { name: "x", .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_autofill_lisette_option_emits_none() {
    let input = r#"
struct Conf { name: string, opt: Option<int> }

fn test() -> Conf {
  Conf { name: "x", .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_autofill_nested_user_struct_recurses() {
    let input = r#"
struct Inner { opt: Option<int>, items: Slice<int> }
struct Outer { inner: Inner }

fn test() -> Outer {
  Outer { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_autofill_omits_nested_structs_that_hold_go_zeros() {
    let input = r#"
enum Mode {
  #[default]
  Clean,
  Dirty,
}

struct Member { id: string, name: string, admin: bool }
struct Tagged { name: string, tags: Map<string, int> }
struct Moded { name: string, mode: Mode }

struct Response {
  token: string,
  member: Member,
  tagged: Tagged,
  moded: Moded,
}

fn test() -> Response {
  Response { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_autofill_lisette_slice_omitted_map_non_nil() {
    let input = r#"
struct Conf { items: Slice<int>, lookup: Map<string, int> }

fn test() -> Conf {
  Conf { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_autofill_enum_struct_variant() {
    let input = r#"
enum Action {
  Move { x: int, y: int, dist: int },
  Stop,
}

fn test() -> Action {
  Action.Move { x: 5, .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_of_nested_ref_keeps_one_dereference() {
    let input = r#"
struct P { a: int }

impl P {
  fn get(self: Ref<P>) -> int { self.a }
}

fn borrow<U>(value: U) -> Ref<U> { &value }

fn read(x: Ref<Ref<P>>) -> int { x.*.a + x.*.get() }

fn write(x: mut Ref<mut Ref<P>>) { x.*.a = 4 }

fn main() {
  let p = P { a: 3 }
  if read(borrow(&p)) != 6 {
    panic("read through a nested reference")
  }
  let _ = write
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_at_line_end_ends_the_statement() {
    let input = r#"
import "go:fmt"

fn main() {
  let n = 5
  let r = &n
  let m = r.*
  (|| fmt.Println(m))()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn qualified_method_call_emits_as_method_call() {
    let input = r#"
import "go:fmt"

struct Counter { n: int }

impl Counter {
  fn get(self) -> int { self.n }
  fn add(self: mut Ref<Counter>, k: int) { self.n += k }
}

fn main() {
  let m = Map.from([("a", 1)])
  let x = Map.get(m, "a")
  let y = Option.unwrap_or(x, 0)
  let mut c = Counter { n: 1 }
  Counter.add(&c, 2)
  let r = &c
  let z = Counter.get(r.*)
  fmt.Println(y, z, Counter.get(c))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn qualified_method_call_with_spread_and_alias() {
    let input = r#"
import "go:fmt"

type MyString = string

struct Logger { lines: Slice<string> }

impl Logger {
  fn push(self: mut Ref<Logger>, parts: VarArgs<string>) {
    self.lines = self.lines.append(parts...)
  }
}

fn main() {
  let mut l = Logger { lines: [] }
  let parts = ["a", "b"]
  Logger.push(&l, parts...)
  fmt.Println(l.lines, MyString.length("hi"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn qualified_method_call_on_reference_to_call_result() {
    let input = r#"
import "go:fmt"

struct Foo { v: int }

impl Foo {
  fn inc(self: mut Ref<Foo>) -> int {
    self.v += 1
    self.v
  }
  fn get(self) -> int { self.v }
}

fn make() -> Foo { Foo { v: 1 } }

fn main() {
  let a = Foo.inc(&make())
  let b = make().inc()
  let c = (&make()).inc()
  let d = (&make()).get()
  fmt.Println(a, b, c, d)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn qualified_method_call_with_reference_to_assignment_target() {
    let input = r#"
struct H { ptr: mut Ref<int> }

impl H {
  fn repoint(self: mut Ref<H>, q: mut Ref<int>) -> int {
    self.ptr = q
    9
  }
}

fn main() {
  let mut a = 1
  let mut b = 2
  let mut h = H { ptr: &a }
  h.ptr.* += H.repoint(&h, &b)
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_field_access() {
    let input = r#"
struct Counter { value: int }

impl Counter {
  fn increment(self: mut Ref<Counter>) {
    self.*.value = self.*.value + 1
  }

  fn get(self: Ref<Counter>) -> int {
    self.*.value
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_access() {
    let input = r#"
fn test() {
  let tuple = (42, "hello");
  tuple.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_access_both_elements() {
    let input = r#"
fn test() -> int {
  let tuple = (42, "hello");
  tuple.0 + 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_field_access_through_alias() {
    let input = r#"
import "go:fmt"

struct Flag(bool)
struct Ticket(int)
type FlagAlias = Flag
type TicketAlias = Ticket
type Deep = TicketAlias

fn read(x: FlagAlias) -> bool { x.0 }
fn deep(t: Deep) -> int { t.0 }

fn main() {
  let f: FlagAlias = Flag(true)
  let t: TicketAlias = Ticket(3)
  let o: Option<FlagAlias> = Some(Flag(false))
  fmt.Println(f.0, t.0, read(f), deep(t), o.unwrap_or(Flag(true)).0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_field_assignment() {
    let input = r#"
fn test() -> int {
  let mut pair = (10, 20);
  pair.0 = 99;
  pair.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn index_of_a_call_result_with_a_fixed_index_reads_in_place() {
    let input = r#"
import "go:strings"

fn parts(s: string) -> Slice<string> { strings.Split(s, ",") }

fn first(topic: string) -> string {
  strings.SplitN(topic, "?", 2)[0]
}

fn at(s: string, i: int) -> string {
  parts(s)[i]
}

fn moving(s: string) -> string {
  let mut i = 0
  let mut bump = || -> int {
    i += 1
    i
  }
  let x = parts(s)[i]
  x + parts(s)[bump()]
}

fn split_at(s: string, a: int, b: int) -> string {
  parts(s)[a / b]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_simple() {
    let input = r#"
fn might_fail() -> Result<int, string> {
  Ok(42)
}

fn get_value() -> Result<int, string> {
  let result = might_fail()?;
  Ok(result)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_parenthesized_operand_returns_the_result_itself() {
    let input = r#"
fn get_value(r: Result<int, string>) -> Result<int, string> {
  let x = (r)?
  Ok(x + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_chained() {
    let input = r#"
fn first() -> Result<int, string> {
  Ok(10)
}

fn second() -> Result<int, string> {
  Ok(20)
}

fn test() -> Result<int, string> {
  let x = first()?;
  let y = second()?;
  Ok(x + y)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_expression() {
    let input = r#"
fn get_value() -> Result<int, string> {
    Ok(100)
}

fn test() -> Result<int, string> {
    Ok(get_value()?
 + 10)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_struct_literal_field() {
    let input = r#"
struct User {
  id: int,
  name: string,
}

fn get_id() -> Result<int, string> { Ok(1) }
fn get_name() -> Result<string, string> { Ok("Ada") }

fn make_user() -> Result<User, string> {
  Ok(User {
    id: get_id()?,
    name: get_name()?,
  })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_on_values_in_struct_literal_fields_reads_payloads_in_place() {
    let input = r#"
struct Pair {
  a: int,
  b: int,
}

fn from_params(x: Result<int, string>, y: Result<int, string>) -> Result<Pair, string> {
  Ok(Pair { a: x?, b: y? })
}

fn from_rebound_local() -> Result<Pair, string> {
  let mut r: Result<int, string> = Ok(1)
  let mut next = || -> Result<int, string> {
    r = Ok(2)
    Ok(3)
  }
  Ok(Pair { a: r?, b: next()? })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_struct_literal_spread_base() {
    let input = r#"
struct User {
  id: int,
  name: string,
}

fn get_base() -> Result<User, string> {
  Ok(User { id: 1, name: "a" })
}

fn override_id() -> Result<User, string> {
  Ok(User { id: 2, ..get_base()? })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_match_subject() {
    let input = r#"
fn g() -> Result<int, string> { Ok(1) }

fn f() -> Result<int, string> {
  match g()? {
    0 => Ok(10),
    x => Ok(x),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_range_start() {
    let input = r#"
fn g() -> Result<int, string> { Ok(0) }

fn f() -> Result<int, string> {
  let mut s = 0
  for i in g()?..5 { s = s + i }
  Ok(s)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_range_end() {
    let input = r#"
fn g() -> Result<int, string> { Ok(5) }

fn f() -> Result<int, string> {
  let mut s = 0
  for i in 0..g()? { s = s + i }
  Ok(s)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_for_iterable() {
    let input = r#"
fn g() -> Result<Slice<int>, string> { Ok([1, 2, 3]) }

fn f() -> Result<int, string> {
  let mut s = 0
  for i in g()? { s = s + i }
  Ok(s)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_loop_break_value() {
    let input = r#"
fn g() -> Result<int, string> { Ok(5) }

fn f() -> Result<int, string> {
  let x = loop { break g()? }
  Ok(x)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_in_if_let_subject() {
    let input = r#"
fn g() -> Result<Option<int>, string> { Ok(Some(1)) }

fn f() -> Result<int, string> {
  if let Some(n) = g()? { Ok(n) } else { Ok(0) }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_chained_double() {
    let input = r#"
fn h() -> Result<Result<int, string>, string> { Ok(Ok(1)) }

fn f() -> Result<int, string> {
  Ok(h()??)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_simple() {
    let input = r#"
const MAX_SIZE = 100

fn test() -> int {
  MAX_SIZE
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_string() {
    let input = r#"
import "go:fmt"

const GREETING = "Hello, World!"

fn test() {
  fmt.Print(GREETING)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_expression() {
    let input = r#"
const RESULT = 10 + 20

fn test() -> int {
  RESULT * 2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_inside_function_body() {
    let input = r#"
fn main() {
  const MAX = 100
  let x = MAX + 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_reference_to_const_stays_const() {
    let input = r#"
import "go:fmt"

const X = 10
const Y = X + 5

fn main() {
  fmt.Println(Y)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_of_runtime_value_is_rejected() {
    let input = r#"
import "go:fmt"

fn double(x: int) -> int { x * 2 }

const N: Option<int> = None
const EMPTY: bool = N == None
const HANDLER: fn(int) -> int = double
const LIMIT = 10
const NEXT = LIMIT + 1

fn main() {
  fmt.Println(N, EMPTY, HANDLER(NEXT))
}
"#;
    infer(input).assert_infer_code_count("const_requires_simple_expression", 3);
}

#[test]
fn const_bitwise_not_stays_const() {
    let input = r#"
const MASK = ^1

fn main() {
  let _ = MASK
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn const_imported_constant_stays_const() {
    let input = r#"
import "go:fmt"
import "go:time"

const DELAY = time.Second / 12

fn main() {
  fmt.Println(DELAY)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn shift_by_imported_constant_not_pinned() {
    let typedef = "pub const SHIFT: int = 68\n";
    let input = r#"
import "go:example.com/consts"

fn main() {
  let _ = (1 << consts.SHIFT) as float64
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/consts", typedef)]);
}

#[test]
fn const_eligibility_does_not_leak_out_of_block() {
    let input = r#"
import "go:fmt"

fn make() -> int {
  2
}

fn main() {
  {
    const X = 1
    fmt.Println(X)
  }
  let x = make()
  const Y = x
  fmt.Println(Y)
}
"#;
    infer(input).assert_infer_code("const_requires_simple_expression");
}

#[test]
fn const_eligibility_does_not_leak_across_functions() {
    let input = r#"
import "go:fmt"

fn make() -> int {
  2
}

fn a() {
  const X = 1
  fmt.Println(X)
}

fn main() {
  a()
  let x = make()
  const Y = x
  fmt.Println(Y)
}
"#;
    infer(input).assert_infer_code("const_requires_simple_expression");
}

#[test]
fn format_string_simple() {
    let input = r#"
import "go:fmt"

fn test() {
  let name = "Alice";
  fmt.Print(f"Hello, {name}!")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_function_value_prints_its_address() {
    let input = r#"
fn double(x: int) -> int { x * 2 }

fn describe() -> string {
  let f = double
  f"fn={f} {double}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_multiple() {
    let input = r#"
import "go:fmt"

fn test() {
  let x = 10;
  let y = 20;
  fmt.Print(f"x = {x}, y = {y}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_escaped_quote_before_interp() {
    let input = r#"
import "go:fmt"

fn test() {
  let x = 7;
  fmt.Println(f"prefix \", {x}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_variable() {
    let input = r#"
import "go:fmt"

fn test() {
  let result = 15;
  fmt.Print(f"Result: {result}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_percent_sign() {
    let input = r#"
import "go:fmt"

fn test() {
  let pct = 50;
  fmt.Print(f"{pct}% complete")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_percent_no_interpolation() {
    let input = r#"
fn test() -> string {
  f"100% done"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_rune() {
    let input = r#"
import "go:fmt"

fn test() {
  let c = 'A';
  fmt.Print(f"char: {c}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_solo_rune() {
    let input = r#"
import "go:fmt"

fn test() {
  let c = 'A';
  fmt.Print(f"{c}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_rune_alias() {
    let input = r#"
import "go:fmt"

type Ch = rune

fn test() {
  let c: Ch = 'A';
  fmt.Print(f"{c}")
  fmt.Print(f"char: {c}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_display_rune_newtype_keeps_stringer() {
    let input = r#"
import "go:fmt"

#[display]
struct Grade(rune)

fn test() {
  let g = Grade('B');
  fmt.Print(f"{g}")
  fmt.Print(f"grade: {g}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_assignment() {
    let input = r#"
fn test() -> int {
  let mut x = 100;
  x += 10;
  x -= 5;
  x *= 2;
  x /= 3;
  x %= 7;
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_assignment() {
    let input = r#"
fn mutate(r: mut Ref<int>) {
  r.* = 99
}

fn test() -> int {
  let mut x = 1;
  mutate(&x);
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_self_in_ref_receiver() {
    let input = r#"
struct Foo { x: int }

impl Foo {
  fn copy_out(self: Ref<Foo>) -> Foo {
    let copy = self.*
    Foo { x: copy.x }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_assignment_target_captured_before_rhs() {
    let input = r#"
struct H { ptr: mut Ref<int> }

impl H {
  fn repoint(self: mut Ref<H>, q: mut Ref<int>) -> int {
    self.ptr = q
    9
  }
}

fn main() {
  let mut a = 1
  let mut b = 2
  let mut h = H { ptr: &a }

  h.ptr.* = h.repoint(&b)

  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_deref_assignment_target_captured() {
    let input = r#"
struct H { ptr: mut Ref<int> }

impl H {
  fn repoint(self: mut Ref<H>, q: mut Ref<int>) -> int {
    self.ptr = q
    9
  }
}

fn main() {
  let mut a = 1
  let mut b = 2
  let mut h = H { ptr: &a }
  h.ptr.* += h.repoint(&b)
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn dot_field_through_ref_assignment_captured() {
    let input = r#"
struct P { x: int }
struct H { ptr: mut Ref<P> }

impl H {
  fn repoint(self: mut Ref<H>, q: mut Ref<P>) -> int {
    self.ptr = q
    9
  }
}

fn main() {
  let mut a = P { x: 1 }
  let mut b = P { x: 2 }
  let mut h = H { ptr: &a }
  h.ptr.x = h.repoint(&b)
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn binary_left_hoisted_when_right_is_call() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let z = i + bump(&i)
  let _ = z
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_args_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn sum(a: int, b: int) -> int { a + b }

fn main() {
  let mut i = 0
  let z = sum(i, bump(&i))
  let _ = z
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let t = (i, bump(&i))
  let _ = t
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_field_eval_order_captured() {
    let input = r#"
struct Pair { a: int, b: int }

fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let p = Pair { a: i, b: bump(&i) }
  let _ = p
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let s = f"{i},{bump(&i)}"
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_literal_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let s = [i, bump(&i)]
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_value_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let r = i..bump(&i)
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn regular_call_callee_eval_order_captured() {
    let input = r#"
fn f0(x: int) -> int { x + 10 }
fn f1(x: int) -> int { x + 20 }

fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  0
}

fn main() {
  let mut i = 0
  let fs = [f0, f1]
  let r = fs[i](bump(&i))
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn callee_with_setup_evaluates_before_argument_setup() {
    let input = r#"
import "go:fmt"

struct Box { n: int }

impl Box {
  fn put(self, s: string) {}
}

fn mark(s: string) {
  fmt.Println(s)
}

fn make_box(_u: ()) -> Box {
  fmt.Println("receiver")
  Box { n: 1 }
}

fn value(_u: ()) -> string { "v" }

fn main() {
  make_box(mark("receiver argument")).put(value(mark("method argument")))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_callee_call_arg_stays_inline() {
    let input = r#"
struct O {}

impl O {
  fn a(self, num: int) -> O { self }
  fn b(self, num: int) -> O { self }
  fn c(self) {}
}

fn one() -> int { 1 }

fn main() {
  let o = O {}
  o.a(1).b(one()).c()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn chained_callee_constructor_args_stay_inline() {
    let input = r#"
struct O {}
struct P(int)

enum Color {
  Red(int),
  Blue,
}

impl O {
  fn p(self, p: P) -> O { self }
  fn col(self, c: Color) -> O { self }
  fn c(self) {}
}

fn main() {
  let o = O {}
  o.p(P(2)).col(Color.Red(3)).col(Color.Blue).c()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn errors_new_format_string_collapses_to_errorf() {
    let input = r#"
import "go:errors"

fn fail(line: string) -> error {
  errors.New(f"malformed line: {line}")
}

fn percent(rate: int) -> error {
  errors.New(f"{rate}% failed")
}

fn main() {
  let _ = fail("x")
  let _ = percent(3)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn errors_new_non_sprintf_args_stay() {
    let input = r#"
import "go:errors"

fn plain() -> error {
  errors.New("plain message")
}

fn no_interpolation() -> error {
  errors.New(f"nothing to fill in")
}

fn solo(msg: string) -> error {
  errors.New(f"{msg}")
}

fn main() {
  let _ = plain()
  let _ = no_interpolation()
  let _ = solo("y")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_callee_pure_constructor_arg_not_captured() {
    let input = r#"
struct P(int)
fn f0(p: P) -> int { 0 }
fn f1(p: P) -> int { 1 }

fn main() {
  let fs = [f0, f1]
  let i = 0
  let r = fs[i](P(2))
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn index_access_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let items = [100, 200, 300]
  let mut i = 0
  let v = items[bump(&i)]
  let _ = v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let items = [10, 20, 30, 40, 50]
  let mut i = 1
  let s = items[i..bump(&i)]
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_receiver_method_eval_order_captured() {
    let input = r#"
struct Adder { base: int }

impl Adder {
  fn add(self, a: int, b: int) -> int {
    self.base + a + b
  }
}

fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let adder = Adder { base: 5 }
  let v = adder.add(i, bump(&i))
  let _ = v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_call_receiver_eval_order_captured() {
    let input = r#"
struct Counter { n: int }

impl Counter {
  fn get(self) -> int { self.n }
}

fn bump_and_get(c: mut Ref<Counter>) -> int {
  c.*.n = c.*.n + 1
  c.*.n
}

fn sum(a: int, b: int) -> int { a + b }

fn main() {
  let mut c = Counter { n: 0 }
  let v = sum(c.get(), bump_and_get(&c))
  let _ = v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn native_method_dot_access_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let items = [10, 20, 30]
  let v = items.contains(bump(&i))
  let _ = v
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn native_method_identifier_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> string {
  i.* = 1
  ","
}

fn main() {
  let mut i = 0
  let items = ["a", "b", "c"]
  let joined = items.join(bump(&i))
  let _ = joined
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_call_eval_order_captured() {
    let input = r#"
struct Pair(int, int)

fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let p = Pair(i, bump(&i))
  let _ = p
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn append_args_eval_order_captured() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  10
}

fn main() {
  let mut i = 0
  let mut items: Slice<int> = []
  items = items.append(i, bump(&i))
  let _ = items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_args_prebound_ref_eval_order() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  9
}

fn first(a: int, _b: int) -> int { a }

fn main() {
  let mut i = 0
  let m = [[10], [20]]
  let mut ip = &i
  let x = first(m[i][0], [bump(ip)][0])
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_args_carrier_struct_ref_eval_order() {
    let input = r#"
struct Carrier { p: mut Ref<int> }

fn bump(c: mut Carrier) -> int {
  c.p.* = 1
  9
}

fn first(a: int, _b: int) -> int { a }

fn main() {
  let mut i = 0
  let m = [[10], [20]]
  let mut c = Carrier { p: &i }
  let x = first(m[i][0], [bump(c)][0])
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assignment_deref_target_frozen_prebound_ref() {
    let input = r#"
struct Holder { p: mut Ref<int> }

fn retarget(h: mut Ref<Holder>, np: mut Ref<int>) -> int {
  h.p = np
  9
}

fn main() {
  let mut a = 1
  let mut b = 2
  let mut h = Holder { p: &a }
  let mut hp = &h
  let mut np = &b
  h.p.* = retarget(hp, np)
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assignment_deref_target_frozen_carrier_ref() {
    let input = r#"
struct Holder { p: mut Ref<int> }
struct Carrier { h: mut Ref<Holder>, np: mut Ref<int> }

fn retarget(c: mut Carrier) -> int {
  c.h.p = c.np
  9
}

fn main() {
  let mut a = 1
  let mut b = 2
  let mut h = Holder { p: &a }
  let mut c = Carrier { h: &h, np: &b }
  h.p.* = retarget(c)
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_args_carrier_enum_ref_eval_order() {
    let input = r#"
enum Carrier {
  C { p: mut Ref<int> },
}

fn bump(c: mut Carrier) -> int {
  match c {
    Carrier.C { p } => {
      p.* = 1
      9
    },
  }
}

fn first(a: int, _b: int) -> int { a }

fn main() {
  let mut i = 0
  let m = [[10], [20]]
  let mut c = Carrier.C { p: &i }
  let x = first(m[i][0], [bump(c)][0])
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assignment_deref_target_frozen_match_hidden_ref() {
    let input = r#"
struct Holder { p: mut Ref<int> }
struct Carrier { h: mut Ref<Holder>, np: mut Ref<int> }

fn retarget(c: mut Carrier) -> int {
  c.h.*.p = c.np
  9
}

fn main() {
  let mut a = 1
  let mut b = 2
  let mut h = Holder { p: &a }
  let mut c = Carrier { h: &h, np: &b }
  h.p.* = match 0 {
    0 => retarget(c),
    _ => 0,
  }
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_pattern_match() {
    let input = r#"
fn test() -> int {
  let arr = [1, 2, 3];
  match arr {
    [a, b, c] => a + b + c,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_pattern_match_with_rest() {
    let input = r#"
fn test() -> int {
  let arr = [1, 2, 3, 4, 5];
  match arr {
    [first, ..rest] => first + rest[0],
    [] => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn named_function_as_value() {
    let input = r#"
fn test() -> int {
  let f = |x: int| -> int { x + 1 };
  f(5)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_vs_struct_disambiguation() {
    let input = r#"
struct Point { x: int }

fn test_if() -> int {
  let x = 1;
  if true { x } else { 0 }
}

fn test_struct() -> Point {
  let x = 42;
  Point { x }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn discard_unit_function_call() {
    let input = r#"
fn do_something() {
  // unit return
}

fn test() {
  let _ = do_something();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_shadows_go_builtin() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  let len = items.length();
  len
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn shadowing_let_keeps_its_annotated_type() {
    let input = r#"
fn take(v: int64) -> int64 {
  v
}

fn test() {
  let x = 1
  if x != 1 {
    panic("outer binding was clobbered")
  }
  let x: int64 = 5
  if take(x) != 5 {
    panic("shadowing binding lost its annotated type")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn rebinding_a_dead_parameter_writes_the_parameter() {
    let input = r#"
struct P { a: int }

impl P {
  fn ptr(self: Ref<P>) -> Ref<P> { self }
}

fn top(names: Slice<string>) -> Slice<string> {
  let mut names = names
  names = names.append("t")
  names
}

fn local(n: int) -> int {
  let total = n * 2
  let mut total = total
  total += 1
  total
}

fn closure_before(names: Slice<string>) -> int {
  let count = || names.length()
  let mut names = names
  names = names.append("x")
  count() + names.length()
}

fn address_before(p: P) -> int {
  let r = p.ptr()
  let mut p = p
  p.a = 99
  r.a + p.a
}

fn nested(n: int) -> int {
  if n > 0 {
    let mut n = n
    n += 100
    let _ = n
  }
  n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parameter_shadows_go_builtin() {
    let input = r#"
fn test(len: int) -> int {
  len + 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_shadows_go_predeclared_type() {
    let input = r#"
import "go:strconv"

fn parse(s: string) -> Result<int, error> {
  let error = "context"
  let result = strconv.Atoi(s)
  match result {
    Ok(n) => Ok(n),
    Err(e) => Err(e),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_discard_empty_block() {
    let input = r#"
fn test() {
  let _ = {}
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_discard_shadowed_unit_struct() {
    let input = r#"
struct Blank {}

fn test() {
  let _ = Blank {}
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn local_enum_definition_in_function_body() {
    let input = r#"
enum Color { Red, Green, Blue }

fn main() {
  let c = Color.Red
  let _ = match c {
    Color.Red => 1,
    Color.Green => 2,
    Color.Blue => 3,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn local_named_like_a_variant_of_its_enum_reads_the_local() {
    let input = r#"
enum Color { red, blue }

fn pick(red: Color) -> Color { red }

fn test() -> Color {
  let f = |red: Color| red
  f(pick(Color.blue))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn function_named_like_a_variant_of_its_return_enum_calls_the_function() {
    let input = r#"
enum Shade { Light, Dark }

fn Light() -> Shade { Shade.Dark }

fn test() -> Shade {
  Light()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_index_chained_with_method_call() {
    let input = r#"
fn test() -> Option<int> {
  let items = ([1, 2, 3], [4, 5, 6])
  items.0.get(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn closure_tail_expr_captures_mutable() {
    let input = r#"
fn make_counter(start: int) -> fn() -> int {
  let mut n = start;
  || {
    n += 1;
    n
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_index_assign_closure_type_propagation() {
    let input = r#"
fn test() {
  let mut m: mut Map<string, fn(int) -> int> = Map.new()
  m["square"] = |x| x * x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_then_index() {
    let input = r#"
fn first(items: Ref<Slice<int>>) -> int {
  items.*[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_then_slice() {
    let input = r#"
fn rest(items: Ref<Slice<int>>) -> Slice<int> {
  items.*[1..]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_map_value_method_call() {
    let input = r#"
struct Counter { count: int }

impl Counter {
  fn increment(self: mut Ref<Counter>) {
    self.*.count += 1
  }
}

fn test(m: mut Map<string, mut Ref<Counter>>) {
  let Some(c) = m.get("a") else { return; };
  c.*.increment()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn address_of_enum_variant() {
    let input = r#"
enum List {
  Cons(int, Ref<List>),
  Nil,
}

fn test() -> List {
  List.Cons(42, &List.Nil)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn address_of_function_call() {
    let input = r#"
struct Foo { value: int }

fn make_foo() -> Foo {
  Foo { value: 42 }
}

fn takes_ref(f: Ref<Foo>) -> int {
  f.value
}

fn test() -> int {
  let tmp = make_foo()
  takes_ref(&tmp)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn auto_address_function_call_receiver() {
    let input = r#"
struct Foo { value: int }

impl Foo {
  fn increment(self: mut Ref<Foo>) {
    self.value = self.value + 1
  }
}

fn make_foo() -> Foo {
  Foo { value: 42 }
}

fn test() {
  make_foo().increment()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn auto_address_parenthesized_function_call_receiver() {
    let input = r#"
struct Foo { value: int }

impl Foo {
  fn increment(self: mut Ref<Foo>) {
    self.value = self.value + 1
  }
}

fn make_foo() -> Foo {
  Foo { value: 42 }
}

fn test() {
  (make_foo()).increment()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn auto_address_struct_literal_receiver() {
    let input = r#"
struct Foo { value: int }

impl Foo {
  fn increment(self: mut Ref<Foo>) {
    self.value = self.value + 1
  }
}

fn test() {
  Foo { value: 42 }.increment()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn auto_address_parenthesized_struct_literal_receiver() {
    let input = r#"
struct Foo { value: int }

impl Foo {
  fn increment(self: mut Ref<Foo>) {
    self.value = self.value + 1
  }
}

fn test() {
  (Foo { value: 42 }).increment()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn auto_address_empty_struct_literal_receiver() {
    let input = r#"
struct Foo {}

impl Foo {
  fn need_ref(self: Ref<Foo>) {}
}

fn test() {
  Foo {}.need_ref()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_value_receiver_call_receiver_needs_no_temp() {
    let input = r#"
import "go:net/http"

fn handle(w: http.ResponseWriter) {
  w.Header().Set("Cache-Control", "no-store")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_map_index_assignment() {
    let input = r#"
fn update(m: mut Ref<mut Map<string, int>>, key: string, val: int) {
  m.*[key] = val
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn user_var_named_subject_no_collision() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let subject_1 = 42
  let val = match opt {
    Some(v) => v,
    None => 0,
  }
  subject_1 + val
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_expr_same_name_as_let_binding() {
    let input = r#"
fn extract(opt: Option<int>) -> int {
  let x = match opt {
    Some(x) => x,
    None => 0,
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expr_same_name_as_let_binding() {
    let input = r#"
fn test() -> int {
  let result = {
    let result = 42;
    result * 2
  }
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_expr_same_name_as_let_binding() {
    let input = r#"
fn test() -> int {
  let val = if true {
    let val = 100;
    val + 1
  } else {
    0
  }
  val
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn some_unit_value() {
    let input = r#"
fn test() -> Option<()> {
  Some(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assignment_in_let_discard_block() {
    let input = r#"
fn test() {
  let mut x = 0
  let _ = {
    x = 10
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_through_deref_ref_fn() {
    let input = r#"
type IntFn = fn(int) -> int

fn apply(f: Ref<IntFn>, x: int) -> int {
  f.*(x)
}

fn test() -> int {
  let double: IntFn = |x: int| x * 2;
  apply(&double, 3)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_struct_field_assignment() {
    let input = r#"
struct Player {
  name: string,
  score: int,
}

fn test() {
  let mut players = Map.new<string, Player>()
  players["alice"] = Player { name: "Alice", score: 0 }
  let mut entry = players["alice"]
  entry.score = 100
  players["alice"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_map_struct_field_assignment() {
    let input = r#"
struct Inner {
  value: int,
}

struct Outer {
  inner: Inner,
  name: string,
}

fn test() {
    let mut m = Map.new<string, Outer>()
    m["test"] = Outer { inner: Inner { value: 0 }, name: "test" }
    let mut entry = m["test"]
    entry.name = "updated"
    entry.inner.value = 42
    m["test"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_struct_field_assignment_go_keyword() {
    let input = r#"
struct Config {
  range: int,
  name: string,
}

fn test() {
    let mut m = Map.new<string, Config>()
    m["a"] = Config { range: 10, name: "first" }
    let mut entry = m["a"]
    entry.range = 20
    m["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_as_last_expression_in_block() {
    let input = r#"
import "go:fmt"

fn test() {
  let _ = {
    let _ = fmt.Println("")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_loop_as_last_expression_in_block() {
    let input = r#"
fn test() {
  let _ = {
    let mut i = 0
    while i < 3 {
      i = i + 1
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_as_last_expression_in_block() {
    let input = r#"
fn test() {
  let _ = {
    for x in [1, 2, 3] {
      let _ = x
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_index_evaluated_once() {
    let input = r#"
import "go:fmt"

fn make_range() -> Range<int> {
  fmt.Println("range")
  1..3
}

fn main() {
  let items = [0, 1, 2, 3, 4]
  let sub = items[make_range()]
  fmt.Println(sub.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_value_eval_order() {
    let input = r#"
import "go:fmt"

fn make_items() -> Slice<int> {
  fmt.Println("receiver")
  [10, 20, 30, 40]
}

fn make_range() -> Range<int> {
  fmt.Println("range")
  1..3
}

fn main() {
  let xs = make_items()[make_range()]
  fmt.Println(xs.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_expression_position() {
    let input = r#"
import "go:fmt"

struct Config {
  value: int,
}

fn main() {
  let mut m: mut Map<string, Config> = Map.new()
  m["a"] = Config { value: 1 }
  let _ = {
    let mut entry = m["a"]
    entry.value = 2
    m["a"] = entry
  }
  fmt.Println(m["a"].value)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn declare_result_var_tracked_as_declared() {
    let input = r#"
fn main() {
  let _ = if true { 1 } else { 2 }
  let tmp2 = 3
  let _ = tmp2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn emit_or_capture_no_collision_with_user_vars() {
    let input = r#"
import "go:fmt"

fn main() {
  let bound_0 = 10
  for i in 0..(1 + 2) {
    fmt.Println(i)
  }
  fmt.Println(bound_0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_field_assignment_expression_position() {
    let input = r#"
import "go:fmt"

struct New(int)

fn main() {
  let mut n = New(1)
  let _ = { n = New(2) }
  fmt.Println(n.0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_dot_access_key_evaluated_once() {
    let input = r#"
import "go:fmt"

struct Key { k: string }
struct Box { x: int }

fn make_key(counter: mut Ref<int>) -> Key {
  counter.* = counter.* + 1
  Key { k: "a" }
}

fn main() {
  let mut counter = 0
  let mut m = Map.from([("a", Box { x: 1 })])
  let key = make_key(&counter).k
  let mut entry = m[key]
  entry.x = 2
  m[key] = entry
  fmt.Println(counter)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_key_evaluated_once() {
    let input = r#"
import "go:fmt"

struct C { value: int }

fn make_key() -> string {
  fmt.Println("key")
  "a"
}

fn main() {
  let mut m: mut Map<string, C> = Map.new()
  m["a"] = C { value: 1 }
  let key = make_key()
  let mut entry = m[key]
  entry.value = 2
  m[key] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_function_value_result_wrapper() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn parse_with(f: fn(string) -> Result<int, error>, s: string) -> int {
  match f(s) {
    Ok(n) => n,
    Err(_) => 0,
  }
}

fn main() {
  let n = parse_with(strconv.Atoi, "42")
  fmt.Println(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_temp_var_no_collision() {
    let input = r#"
import "go:fmt"

struct Box { x: int }

fn main() {
  let mut m = Map.from([("a", Box { x: 1 })])
  let mut entry = m["a"]
  entry.x = 2
  m["a"] = entry
  let entry_1 = 3
  fmt.Println(entry_1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_on_deref_map() {
    let input = r#"
struct Box { x: int }

fn main() {
  let mut m = Map.from([("k", Box { x: 0 })])
  let mut r = &m
  let mut entry = r.*["k"]
  entry.x = 1
  r.*["k"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_map_expr_evaluated_once() {
    let input = r#"
import "go:fmt"

struct Box { x: int }

fn make_i() -> int {
  fmt.Println("i")
  0
}

fn main() {
  let mut inner = Map.new<string, Box>()
  inner["k"] = Box { x: 0 }
  let mut maps: mut Slice<mut Map<string, Box>> = [inner]
  let i = make_i()
  let mut entry = maps[i]["k"]
  entry.x = 1
  maps[i]["k"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_tuple_field() {
    let input = r#"
import "go:fmt"

fn main() {
  let mut m = Map.new<string, (int, int)>()
  m["k"] = (0, 0)
  let mut entry = m["k"]
  entry.0 = 1
  m["k"] = entry
  let v = m["k"].0
  fmt.Println(v)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_parenthesized() {
    let input = r#"
struct Box { x: int }

fn main() {
  let mut m = Map.from([("a", Box { x: 1 })])
  let mut entry = m["a"]
  entry.x = 2
  m["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_newtype() {
    let input = r#"
struct New(int)

fn main() {
  let mut m: mut Map<string, New> = Map.new()
  m["a"] = New(0)
  m["a"] = New(5)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_newtype_inner_field() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)

fn main() {
  let mut m = Map.new<string, Wrap>()
  m["a"] = Wrap(Inner { x: 1 })
  let mut inner = m["a"].0
  inner.x = 2
  m["a"] = Wrap(inner)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assignment_double_newtype() {
    let input = r#"
struct Inner { x: int }
struct A(Inner)
struct B(A)

fn main() {
  let mut m = Map.new<string, B>()
  m["k"] = B(A(Inner { x: 1 }))
  let mut inner = m["k"].0.0
  inner.x = 2
  m["k"] = B(A(inner))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append() {
    let input = r#"
struct Box {
  items: Slice<int>,
}

fn main() {
  let mut m = Map.new<string, Box>()
  m["a"] = Box { items: [] }
  let mut entry = Box { items: m["a"].items.clone() }
  entry.items = entry.items.append(1)
  m["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_append_value_position() {
    let input = r#"
struct Box {
  items: Slice<int>,
}

fn main() {
  let mut m = Map.new<string, Box>()
  m["a"] = Box { items: [1] }
  let xs = m["a"].items.append(2)
  let _ = xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append_tuple_field() {
    let input = r#"
fn main() {
  let mut m = Map.new<string, (Slice<int>, int)>()
  m["a"] = ([1], 2)
  let mut entry = (m["a"].0.clone(), m["a"].1)
  entry.0 = entry.0.append(3)
  m["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append_tuple_struct_field() {
    let input = r#"
struct Wrap(Slice<int>, int)

fn main() {
  let mut m = Map.new<string, Wrap>()
  m["a"] = Wrap([], 0)
  let mut entry = Wrap(m["a"].0.clone(), m["a"].1)
  entry.0 = entry.0.append(2)
  m["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append_newtype() {
    let input = r#"
struct Wrap(Slice<int>)

fn main() {
  let mut m = Map.new<string, Wrap>()
  m["a"] = Wrap([])
  m["a"] = Wrap(m["a"].0.append(1))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append_newtype_inner_field() {
    let input = r#"
struct Inner {
  items: Slice<int>,
}
struct Wrap(Inner)

fn main() {
  let mut m = Map.new<string, Wrap>()
  m["a"] = Wrap(Inner { items: [] })
  let mut inner = Inner { items: m["a"].0.items.clone() }
  inner.items = inner.items.append(1)
  m["a"] = Wrap(inner)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append_map_expr_evaluated_once() {
    let input = r#"
struct Box {
  items: Slice<int>,
}

fn get_map(m: mut Map<string, Box>) -> mut Map<string, Box> {
  m
}

fn main() {
  let mut m = Map.new<string, Box>()
  m["a"] = Box { items: [] }
  let mut map = get_map(m)
  let mut entry = Box { items: map["a"].items.clone() }
  entry.items = entry.items.append(1)
  map["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_entry_slice_append_deref_map() {
    let input = r#"
struct Box {
  items: Slice<int>,
}

fn main() {
  let mut m = Map.new<string, Box>()
  m["a"] = Box { items: [] }
  let mut r = &m
  let mut entry = Box { items: r.*["a"].items.clone() }
  entry.items = entry.items.append(1)
  r.*["a"] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_to_newtype_field() {
    let input = r#"
import "go:fmt"

struct Wrap(int)

fn main() {
  let w = Wrap(1)
  let inner = w.0
  let r = &inner
  fmt.Println(r.*)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lvalue_capturing_tuple_field() {
    let input = r#"
import "go:fmt"

fn make_i() -> int {
  fmt.Println("i")
  0
}

fn main() {
  let mut items = [(0, 0)]
  items[make_i()].0 = if true { 1 } else { 2 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_field_assignment_no_temp_for_trivial_rhs() {
    let input = r#"
struct Pos { x: int, y: int }

struct Snake {
  parts: mut Slice<Pos>,
  head:  int
}

impl Snake {
  fn set_head(self: mut Ref<Snake>, x: int, y: int) {
    self.parts[self.head].x = x
    self.parts[self.head].y = y
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_indexed_field_assignment_no_temp_for_trivial_rhs() {
    let input = r#"
struct Pos { x: int, y: int }

struct Snake {
  parts: mut Slice<Pos>,
  head:  int
}

impl Snake {
  fn grow(self: mut Ref<Snake>) {
    self.parts[self.head].x += 1
    self.parts[self.head].y -= 2
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_lvalue_pins_base_before_call_index() {
    let input = r#"
fn main() {
  let mut xss = [[10, 11], [20, 21]]
  let mut i = 0
  let bump = || -> int { i += 1; i }
  xss[i][bump()] = 9
  let _ = xss
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_lvalue_pins_call_base_before_index() {
    let input = r#"
fn main() {
  let mut xs = [10, 20]
  let mut i = 0
  let make = || -> mut Slice<int> { i += 1; xs }
  make()[i] = 99
  let _ = xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_index_captured_before_rhs_setup() {
    let input = r#"
fn main() {
  let mut m = Map.new<string, int>()
  m["0"] = 100
  let mut i = 0
  m[f"{i}"] = if true { i += 1; 7 } else { 0 }
  let _ = m
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_lvalue_pins_call_base_before_format_string_index() {
    let input = r#"
fn main() {
  let mut m = Map.new<string, int>()
  m["0"] = 100
  let mut i = 0
  let make = || -> mut Map<string, int> { i += 1; m }
  make()[f"{i}"] = 99
  let _ = m
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn expr_position_indexed_assign_pins_base_before_call_rhs() {
    let input = r#"
fn main() {
  let mut xss = [[10, 11], [20, 21]]
  let mut i = 0
  let bump = || -> int { i += 1; i }
  let _ = if true { xss[i][0] = bump() } else {}
  let _ = xss
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_temp_var_no_collision() {
    let input = r#"
import "go:fmt"

struct Box { x: int }

fn make_box() -> Box {
  Box { x: 1 }
}

fn main() {
  let r = &make_box()
  let ref2 = 3
  fmt.Println(r.*.x, ref2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_ptr_temp_var_no_collision() {
    let input = r#"
import "go:fmt"

enum Node {
  Leaf { value: int },
  Branch { left: Node, right: Node },
}

fn main() {
  let n = Node.Branch { left: Node.Leaf { value: 1 }, right: Node.Leaf { value: 2 } }
  let ptr_1 = 3
  fmt.Println(n)
  fmt.Println(ptr_1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_multi_return_ret_temp_var_no_collision() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let n = strconv.Atoi("42")
  let ret2 = 7
  fmt.Println(n)
  fmt.Println(ret2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_tuple_ptr_temp_var_no_collision() {
    let input = r#"
import "go:fmt"

enum Node {
  Leaf(int),
  Branch(Node, Node),
}

fn main() {
  let n = Node.Branch(Node.Leaf(1), Node.Leaf(2))
  let ptr_1 = 3
  fmt.Println(n)
  fmt.Println(ptr_1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn auto_address_receiver_ref_temp_var_no_collision() {
    let input = r#"
struct Box { x: int }

impl Box {
  fn inc(self: mut Ref<Box>) -> int {
    self.*.x = self.*.x + 1
    self.*.x
  }
}

fn make_box() -> Box {
  Box { x: 1 }
}

fn main() {
  let v = make_box().inc()
  let ref2 = 7
  let _ = v
  let _ = ref2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_subject_temp_var_no_collision() {
    let input = r#"
fn main() {
  let opt = Some(1);
  match opt {
    Some(x) => { let _ = x; },
    None => { let _ = 0; },
  }
  let subject_1 = 7;
  let _ = subject_1;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn emit_or_capture_range_loop_bound_temp_no_collision() {
    let input = r#"
fn make_bound() -> int { 3 }

fn main() {
  let mut sum = 0;
  for i in 0..make_bound() {
    sum = sum + i;
  }
  let bound_1 = 7;
  let _ = sum;
  let _ = bound_1;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_variable_named_like_bound_temp_no_collision() {
    let input = r#"
fn make_bound() -> int { 3 }

fn main() {
  let mut sum = 0;
  for bound_1 in 0..=make_bound() {
    sum = sum + bound_1;
  }
  let _ = sum;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_variable_named_like_range_temp_no_collision() {
    let input = r#"
fn make_range() -> Range<int> { 0..3 }

fn main() {
  let mut sum = 0;
  for range_1 in make_range() {
    sum = sum + range_1;
  }
  let _ = sum;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn emit_or_capture_range_temp_var_no_collision() {
    let input = r#"
fn make_range() -> Range<int> { 0..2 }

fn main() {
  let s = [1, 2, 3];
  let sub = s[make_range()];
  let range_1 = 7;
  let _ = sub;
  let _ = range_1;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_subject_temp_no_collision() {
    let input = r#"
fn main() {
  let opt = Some(1);
  let Some(x) = opt else { return; };
  let subject_1 = 7;
  let _ = x;
  let _ = subject_1;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn complex_pattern_temp_no_collision() {
    let input = r#"
fn main() {
  let (a, (b, c)) = (1, (2, 3));
  let tmp2 = 7;
  let _ = a;
  let _ = b;
  let _ = c;
  let _ = tmp2;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_call_to_receiver_method() {
    let input = r#"
struct Box { x: int }

impl Box {
  fn add(self, y: int) -> int { self.x + y }
}

fn make_box() -> Box { Box { x: 1 } }

fn main() {
  let v = Box.add(make_box(), 1);
  let _ = v;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_call_to_public_snake_case_receiver_method() {
    let input = r#"
pub struct Service {}

impl Service {
  pub fn get_session(self) -> int { 42 }
}

fn main() {
  let s = Service {};
  let _ = Service.get_session(s);
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_unit_callback_adapts_to_generic_result() {
    let input = r#"
struct Holder {}

impl Holder {
  fn run<U>(self, f: fn() -> U) -> U {
    f()
  }
}

fn noop() {}

fn main() {
  let h = Holder {}
  h.run(noop)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_call_return_only_type_args() {
    let input = r#"
struct Box<T> { value: T }

impl<T> Box<T> {
  fn make<U>(self) -> U { panic("boom") }
}

fn main() {
  let b = Box { value: 1 };
  let x: string = b.make();
  let _ = x;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_receiver_method_deref_parenthesized() {
    let input = r#"
struct Box { x: int }

impl Box {
  fn add(self, y: int) -> int { self.x + y }
}

fn make_ref() -> Ref<Box> { &Box { x: 1 } }

fn main() {
  let _ = Box.add(make_ref().*, 1);
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn eval_order_assignment_call_target_if_value() {
    let input = r#"
fn get_items() -> Slice<int> { [1, 2, 3] }

fn main() {
  let mut items = [0, 0, 0]
  items[get_items()[0]] = if true { 42 } else { 0 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn eval_order_no_hoist_when_no_temps() {
    let input = r#"
fn a() -> int { 1 }
fn b() -> int { 2 }

fn main() {
  let x = a() + b()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn address_of_function_identifier() {
    let input = r#"
fn add1(x: int) -> int { x + 1 }

fn main() {
  let f = &add1
  let _ = f
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn method_expression_as_value_public() {
    let input = r#"
struct Box { x: int }

impl Box {
  pub fn add(self, y: int) -> int { self.x + y }
}

fn main() {
  let f = Box.add
  let _ = f(Box { x: 1 }, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn static_method_as_value() {
    let input = r#"
struct Box { x: int }

impl Box {
  fn new(x: int) -> Box { Box { x } }
}

fn main() {
  let f = Box.new
  let _ = f(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_method_expression_value_receiver() {
    let input = r#"
struct Base { pub id: int }

impl Base {
  pub fn describe(self) -> string { "base" }
}

struct Mid { embed Base }
struct Top { embed Mid }

fn main() {
  let f = Top.describe
  let _ = f(Top { Mid: Mid { Base: Base { id: 1 } } })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_method_expression_on_predeclared_type_name() {
    let input = r#"
import "go:fmt"

struct Base { pub v: int }

impl Base {
  pub fn value(self) -> int { self.v }
}

struct len { embed Base }

fn main() {
  let f = len.value
  fmt.Println(f(len { Base: Base { v: 3 } }))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_method_expression_pointer_receiver() {
    let input = r#"
struct Base { pub id: int }

impl Base {
  pub fn bump(self: mut Ref<Base>) { self.id += 1 }
}

struct Outer { embed Base }

fn main() {
  let g = Outer.bump
  let mut o = Outer { Base: Base { id: 1 } }
  g(&o)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_pointer_method_through_writable_embed() {
    let input = r#"
struct Counter { counts: mut Slice<int> }

impl Counter {
  fn bump(self: mut Ref<Counter>) { self.counts[0] += 1 }
}

struct Tally { embed mut Counter }

fn bump_tally(tally: mut Ref<mut Tally>) {
  tally.bump()
}

fn main() {
  let mut tally = Tally { Counter: Counter { counts: [0] } }
  bump_tally(&tally)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_tuple_struct_method_expression() {
    let input = r#"
import "go:fmt"
import "go:time"

fn main() {
  let show = time.Duration.String
  fmt.Println(show(time.Second))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_tuple_struct_conversion_as_member_access_base() {
    let input = r#"
import "go:fmt"
import "go:time"

fn main() {
  fmt.Println(time.Duration(1000).String())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_pointer_method_expression_with_writable_receiver() {
    let input = r#"
import "go:archive/zip"
import "go:io/fs"

fn main() {
  let mut header = zero<mut zip.FileHeader>()
  let set_mode = zip.FileHeader.SetMode
  set_mode(&header, fs.FileMode(0o644))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_generic_method_value() {
    let input = r#"
import "go:encoding/json"
import "go:fmt"
import "go:strings"

fn main() {
  let mut decoder = json.NewDecoder(strings.NewReader("1"))
  let decode = decoder.Decode
  let mut n = 0
  let result = decode(&n)
  fmt.Println(result.is_ok(), n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn cast_in_statement_position_uses_discard() {
    let input = r#"
fn main() {
  let x = 1
  x as float64
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn an_accumulator_assignment_folds_into_a_compound_operator() {
    let input = r#"
fn test() {
  let mut total = 0
  let other = 5
  for x in [1, 2, 3] {
    total = total + x
  }
  total = total + 1
  total = total - 1
  total = other + total
  let mut counts = Map.new<string, int>()
  counts["a"] = counts["a"] + 1
  if total != 11 { panic("the accumulator should total eleven") }
  if counts["a"] != 1 { panic("the map entry should hold one") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_discarded_call_stands_as_a_statement() {
    let input = r#"
struct Meters(int)

fn bump(counter: mut Ref<int>) -> int {
  counter.* += 1
  counter.*
}

fn test() {
  let mut counter = 0
  let _ = bump(&counter)
  let _ = Meters(2)
  let xs = [1, 2]
  let _ = xs.length()
  let _ = xs.append(3)
  if counter != 1 { panic("the discarded call should still run once") }
  if xs.length() != 2 { panic("append should not change the original") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_match_receive_unused_binding() {
    let input = r#"
fn main() {
  let ch = Channel.new<int>()
  select {
    match ch.receive() {
      Some(_) => { let _ = 0; },
      None => { let _ = 1; },
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_send_value_eval_order() {
    let input = r#"
fn make_ch() -> Channel<int> { Channel.new<int>() }

fn main() {
  let to_send = if true { 1 } else { 0 }
  select {
    make_ch().send(to_send) => { let _ = 0; },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_complex_pattern_binding_nothing() {
    let input = r#"
struct Foo { x: int }

fn main() {
  let items = [Foo { x: 1 }, Foo { x: 2 }]
  for Foo { x: _ } in items {
    let _ = 0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_for_loop_end_before_start() {
    let input = r#"
fn start() -> int { 0 }
fn bound() -> int { 3 }

fn main() {
  for i in start()..bound() {
    let _ = i
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_for_loop_binding_before_start() {
    let input = r#"
fn main() {
  let start = 0
  for start in start..3 {
    let _ = start
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_start_after_end_temps() {
    let input = r#"
fn start() -> int { 0 }
fn items() -> Slice<int> { [1, 2, 3] }

fn main() {
  let end = if true { 2 } else { 3 }
  let s = items()[start()..end]
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assignment_lvalue_side_effects_with_temp_rhs() {
    let input = r#"
fn make_a() -> int { 0 }
fn make_b() -> int { 1 }

fn main() {
  let mut s = [0, 0, 0]
  s[make_a()] = if true { make_b() } else { 0 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_append_side_effecting_receiver() {
    let input = r#"
fn make_i() -> int { 0 }

fn main() {
  let mut outer = [[1], [2], [3]]
  outer[make_i()] = outer[make_i()].append(4)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_nested_parens_no_hoist() {
    let input = r#"
struct S { x: int }

impl S {
  fn inc(self: mut Ref<S>) { self.x = self.x + 1 }
}

fn main() {
  let mut s = S { x: 1 }
  let mut r = &((s))
  r.inc()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_go_function_value_wrapping() {
    let input = r#"
import "go:strconv"

fn main() {
  let r: Ref<fn(string) -> Result<int, error>> = &strconv.Atoi
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_address_of_receiver_parens() {
    let input = r#"
struct Counter { x: int }

impl Counter {
  fn inc(self: mut Ref<Counter>) -> int {
    self.x = self.x + 1
    self.x
  }
}

fn main() {
  let mut c = Counter { x: 0 }
  let _ = Counter.inc(&c)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_address_of_struct_literal_receiver() {
    let input = r#"
struct Counter { x: int }

impl Counter {
  fn inc(self: mut Ref<Counter>) -> int {
    self.x = self.x + 1
    self.x
  }
}

fn main() {
  let _ = Counter.inc(&Counter { x: 0 })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn private_field_not_capitalized_by_method_export() {
    let input = r#"
pub interface IFoo {
  fn foo() -> int
}

struct S {
  foo: int,
}

fn main() {
  let s = S { foo: 1 }
  let _ = s.foo
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_read_once_emits_its_operand() {
    let input = r#"
struct Point { x: int }

impl Point {
  fn bump(self: mut Ref<Point>) {
    self.x += 1
  }
}

fn test(r: Ref<Point>) -> int {
  let mut p = Point { x: 1 }
  (&p).bump()
  let copy = (&p).*
  let same = &r
  copy.x + (&p).x + same.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn closure_write_through_reference_read_once_pins_receiver() {
    let input = r#"
struct Holder {
  slc: Slice<()>,
}

fn main() {
  let mut h = Holder { slc: [] }
  let bump = || { (&h).slc = [(), (), ()] }
  let ys = {
    h.slc.append(bump())
  }
  if ys.length() != 1 {
    panic("the receiver must be read before argument effects run")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn explicit_and_implicit_dereference_name_one_field() {
    let input = r#"
struct Counter { value: int }

impl Counter {
  fn increment(self: mut Ref<Counter>) {
    self.*.value = self.value + 1
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_receiver_of_component_binding_reads_the_binding() {
    let input = r#"
fn lookup(m: Map<string, int>) -> Result<int, PanicValue> {
  recover {
    let v = m.get("a")
    (&v).unwrap_or(4)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn dereferenced_reference_to_tuple_field_reads_the_field() {
    let input = r#"
fn use_f(f: fn(int) -> ()) { f(3) }

fn main() {
  let mut n = 0
  let p = (|x: int| { n += x }, 7)
  let f = (&p.0).*
  use_f(f)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_dot_assignment_on_call_result() {
    let input = r#"
struct Box { x: int }

fn main() {
  let mut b = Box { x: 1 }
  let get = || &b
  get().*.x = 2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_append_parenthesized_receiver() {
    let input = r#"
fn main() {
  let mut s = [1]
  s = (s).append(2)
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_slice_append_statement_rewrite() {
    let input = r#"
fn main() {
  let mut s = [1]
  let mut r: mut Ref<mut Slice<int>> = &s
  r.* = r.*.append(2)
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn eval_order_assignment_index_target_if_value() {
    let input = r#"
fn main() {
  let mut items = [10, 20]
  let mut i = 0
  items[i] = if true { i = 1; 9 } else { 0 }
  let _ = items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_nested_tuple_field_assignment() {
    let input = r#"
struct Pair(int, int)
struct Wrap(Pair)

fn main() {
  let mut w = Wrap(Pair(0, 0))
  let mut p = w.0
  p.1 = 9
  w = Wrap(p)
  let _ = w.0.1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deref_field_assignment_parens() {
    let input = r#"
struct Item { x: int }

fn main() {
  let mut v = Item { x: 0 }
  let mut r = &v
  r.*.x = 1
  let _ = v.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_nested_field_assign_eval_order() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)

fn bump(i: mut Ref<int>) -> int {
  i.* = i.* + 1
  i.*
}

fn main() {
  let mut items = [Wrap(Inner { x: 0 })]
  let mut i = 0
  let mut inner = items[i].0
  inner.x = if true { bump(&i) } else { 0 }
  items[i] = Wrap(inner)
  let _ = items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_nested_field_ref() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)

fn main() {
  let mut w = Wrap(Inner { x: 1 })
  let inner = w.0
  let r = &inner.x
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_nested_field_assign_expr_position() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)

fn main() {
  let mut w = Wrap(Inner { x: 0 })
  let mut inner = w.0
  let _ = { inner.x = 1 }
  w = Wrap(inner)
  let _ = w.0.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_field_assign_ref_expr_position() {
    let input = r#"
struct Wrap(int)

fn main() {
  let mut w = Wrap(0)
  let mut r = &w
  let _ = { r.* = Wrap(1) }
  let _ = w.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn append_non_lvalue_receiver_discards() {
    let input = r#"
struct Items { items: Slice<int> }

fn get() -> Items { Items { items: [1] } }

fn main() {
  get().items.append(2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_append_discards_without_writeback() {
    let input = r#"
fn main() {
  let items: Slice<int> = []
  items.append(1)
  let _ = items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_call_field_assignment() {
    let input = r#"
struct Item { x: int }

fn get() -> mut Ref<Item> { &Item { x: 0 } }

fn main() {
  get().x = 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_tuple_field_append() {
    let input = r#"
struct Pair(Slice<int>, int)
struct Wrap(Pair)

fn main() {
  let mut w = Wrap(Pair([1], 0))
  let mut p = Pair(w.0.0.clone(), w.0.1)
  p.0 = p.0.append(2)
  w = Wrap(p)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_assign_captures_key() {
    let input = r#"
struct Pair { x: int }

fn set_key(k: mut Ref<string>) -> int {
  k.* = "b"
  1
}

fn main() {
  let mut m = Map.new<string, Pair>()
  m["a"] = Pair { x: 0 }
  let mut k = "a"
  let captured_key = k
  let mut entry = m[captured_key]
  entry.x = set_key(&k)
  m[captured_key] = entry
  let _ = m
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_newtype_slice_append() {
    let input = r#"
struct Wrap(Slice<int>)

fn main() {
  let mut w = Wrap([1])
  let mut r = &w
  r.* = Wrap(r.0.append(2))
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_ref_slice_append() {
    let input = r#"
struct Outer { items: mut Ref<Slice<int>> }

fn main() {
  let mut items = [1]
  let mut m = Map.new<string, mut Outer>()
  m["a"] = Outer { items: &items }
  let Some(o) = m.get("a") else { return; };
  o.items.* = o.items.*.append(2)
  let _ = items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_ref_newtype_field_assign() {
    let input = r#"
struct Wrap(int)

fn main() {
  let mut w = Wrap(1)
  let mut m = Map.new<string, mut Ref<Wrap>>()
  m["a"] = &w
  let Some(r) = m.get("a") else { return; };
  r.* = Wrap(2)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_ref_newtype_nested_field_assign() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)

fn main() {
  let mut w = Wrap(Inner { x: 0 })
  let mut m = Map.new<string, mut Ref<Wrap>>()
  m["a"] = &w
  let Some(r) = m.get("a") else { return; };
  let mut inner = r.0
  inner.x = 1
  r.* = Wrap(inner)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_ref_newtype_slice_append() {
    let input = r#"
struct Wrap(Slice<int>)

fn main() {
  let mut w = Wrap([1])
  let mut m = Map.new<string, mut Ref<Wrap>>()
  m["a"] = &w
  let Some(r) = m.get("a") else { return; };
  r.* = Wrap(r.0.append(2))
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_ref_newtype_nested_field_append() {
    let input = r#"
struct Inner { items: Slice<int> }
struct Wrap(Inner)

fn main() {
  let mut w = Wrap(Inner { items: [1] })
  let mut m = Map.new<string, mut Ref<Wrap>>()
  m["a"] = &w
  let Some(r) = m.get("a") else { return; };
  let mut inner = Inner { items: r.0.items.clone() }
  inner.items = inner.items.append(2)
  r.* = Wrap(inner)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_field_ref_slice_append_expr_position() {
    let input = r#"
struct Outer { items: Ref<Slice<int>> }

fn main() {
  let mut items = [1]
  let mut m = Map.new<string, Outer>()
  m["a"] = Outer { items: &items }
  let Some(o) = m.get("a") else { return; };
  let _ = { o.items.*.append(2) }
  let _ = items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_ref_newtype_mid_chain_field_assign() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)
struct Outer { w: mut Ref<Wrap> }

fn main() {
  let mut w = Wrap(Inner { x: 0 })
  let mut m = Map.new<string, mut Outer>()
  m["a"] = Outer { w: &w }
  let Some(o) = m.get("a") else { return; };
  let mut inner = o.w.0
  inner.x = 2
  o.w.* = Wrap(inner)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_ref_newtype_mid_chain_field_append() {
    let input = r#"
struct Inner { items: Slice<int> }
struct Wrap(Inner)
struct Outer { w: mut Ref<Wrap> }

fn main() {
  let mut w = Wrap(Inner { items: [1] })
  let mut m = Map.new<string, mut Outer>()
  m["a"] = Outer { w: &w }
  let Some(o) = m.get("a") else { return; };
  let mut inner = Inner { items: o.w.0.items.clone() }
  inner.items = inner.items.append(2)
  o.w.* = Wrap(inner)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn append_non_lvalue_preserves_args() {
    let input = r#"
import "go:fmt"

fn get() -> Slice<int> { [1] }
fn arg() -> int { let _ = fmt.Println(1); 2 }

fn main() {
  get().append(arg())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_call_append_no_double_eval() {
    let input = r#"
import "go:fmt"

fn get() -> Ref<Slice<int>> {
  let _ = fmt.Println("get")
  let mut s = [1]
  &s
}

fn arg() -> int { let _ = fmt.Println("arg"); 2 }

fn main() {
  get().*.append(arg())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_call_newtype_append_no_double_eval() {
    let input = r#"
import "go:fmt"

struct Wrap(Slice<int>)

fn get() -> Ref<Wrap> {
  let _ = fmt.Println("get")
  let mut w = Wrap([1])
  &w
}

fn main() {
  get().0.append(2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_call_newtype_nested_assign_no_double_eval() {
    let input = r#"
import "go:fmt"

struct Inner { x: int }
struct Wrap(Inner)

fn get() -> mut Ref<Wrap> {
  let _ = fmt.Println("get")
  let mut w = Wrap(Inner { x: 1 })
  &w
}

fn main() {
  let mut r = get()
  let mut inner = r.0
  inner.x = 2
  r.* = Wrap(inner)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_call_field_assign_eval_order() {
    let input = r#"
import "go:fmt"

struct S { x: int }

fn get() -> mut Ref<S> {
  let _ = fmt.Println("get")
  let mut s = S { x: 1 }
  &s
}

fn arg() -> int { let _ = fmt.Println("arg"); 2 }

fn main() {
  get().x = if arg() > 0 { 3 } else { 4 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn expr_position_assign_preserves_lvalue() {
    let input = r#"
import "go:fmt"

fn idx() -> int { let _ = fmt.Println("idx"); 0 }
fn cond() -> bool { let _ = fmt.Println("cond"); true }

fn main() {
  let mut s = [1]
  let _ = { s[idx()] = if cond() { 2 } else { 3 } }
  let _ = fmt.Println(s[0])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_unit_call_shadow() {
    let input = r#"
fn foo() { }

fn main() {
  let x = foo()
  let _ = x
  let x = foo()
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn cast_to_func_type_parenthesizes() {
    let input = r#"
type Handler = fn(int) -> ()

fn test(h: Handler) -> fn(int) -> () {
  h as fn(int) -> ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_over_ref_pointer_cast() {
    let input = r#"
struct Wrap(Ref<int>)

fn main() {
  let mut x = 1
  let w = Wrap(&x)
  let r = w.0
  let _ = r.*
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expr_append_map_entry_no_double_eval() {
    let input = r#"
struct Outer { items: Slice<int> }

fn key() -> string { "a" }

fn main() {
  let mut m = Map.new<string, Outer>()
  m["a"] = Outer{ items: [1] }
  let k = key()
  let mut entry = Outer { items: m[k].items.clone() }
  entry.items = entry.items.append(2)
  m[k] = entry
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expr_append_non_lvalue_captures_result() {
    let input = r#"
fn get() -> Slice<int> { [1] }
fn arg() -> int { 2 }

fn main() {
  let x = { get().append(arg()) }
  let _ = x[1]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expr_append_ref_slice_non_lvalue() {
    let input = r#"
fn get() -> Ref<Slice<int>> {
  let mut s = [1]
  &s
}
fn arg() -> int { 2 }

fn main() {
  let x = { get().*.append(arg()) }
  let _ = x[1]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_slice_append_statement_writeback() {
    let input = r#"
fn main() {
  let mut s = [1]
  s = Slice.append(s, 2)
  let _ = s[1]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_returning_map_delete_in_tuple() {
    let input = r#"
fn main() {
  let mut m = Map.new<string, int>()
  m["a"] = 1
  let t = (m.delete("a"), 1)
  let _ = t.1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_returning_call_in_tuple() {
    let input = r#"
fn do_nothing() {}

fn main() {
  let t = (42, do_nothing())
  let _ = t.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expr_unit_returning_call() {
    let input = r#"
fn do_nothing() {}

fn main() {
  let x = { do_nothing() }
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expr_append_ref_newtype() {
    let input = r#"
struct Wrap(Slice<int>)

fn get() -> Ref<Wrap> {
  let mut w = Wrap([1])
  &w
}

fn main() {
  let x = { get().0.append(2) }
  let _ = x[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_slice_append_expr_position() {
    let input = r#"
fn main() {
  let mut s = [1]
  let r = &s
  let _ = r.*.append(2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_newtype_append_expr_position() {
    let input = r#"
struct Wrap(Slice<int>)

fn main() {
  let mut w = Wrap([1])
  let r = &w
  let _ = r.0.append(2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_slice_append() {
    let input = r#"
fn noop() {}

fn test() {
  let mut xs: Slice<()> = []
  xs.append(noop())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_format_string() {
    let input = r#"
fn noop() {}

fn test() -> string {
  f"x:{noop()}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_values_display_as_parens() {
    let input = r#"
import "go:fmt"

type Nothing = ()

fn tick(log: mut Ref<Slice<string>>, label: string) {
  log.* = log.*.append(label)
}

fn name(log: mut Ref<Slice<string>>) -> string {
  log.* = log.*.append("name")
  "n"
}

fn test() {
  let u = ()
  let n: Nothing = ()
  let r: Result<(), string> = Ok(())
  let e: Result<int, ()> = Err(())
  let o = Some(Some(()))
  let t = ((), 1)
  let k = 2
  let got = f"{u}|x{n}y|{r}|{e}|{o}|{t}|{()} {k}"
  if got != "()|x()y|Ok(())|Err(())|Some(Some(()))|((), 1)|() 2" {
    panic(got)
  }
  let mut log: Slice<string> = []
  let ordered = f"{name(&log)}{tick(&log, "a")}{name(&log)}"
  if ordered != "n()n" || fmt.Sprint(log) != "[name a name]" {
    panic(f"{ordered} {log}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_as_assignment_rhs() {
    let input = r#"
fn noop() {}

fn test() {
  let mut x: () = ()
  x = noop()
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_binary_equality() {
    let input = r#"
fn noop() {}

fn test() {
  let b = noop() == ()
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_identifier_native_append() {
    let input = r#"
fn noop() {}

fn main() {
  let xs: Slice<()> = []
  let y = Slice.append(xs, noop())
  let _ = y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_in_assert_type() {
    let input = r#"
fn noop() {}

fn main() {
  let x = assert_type<int>(noop())
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assert_type_boundary_return_fuses() {
    let input = r#"
fn test(value: Unknown) -> Option<int> {
  assert_type<int>(value)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_as_map_index_key() {
    let input = r#"
fn noop() {}

fn main() {
  let mut m = Map.new<(), int>()
  m[()] = 7
  let x = m[noop()]
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_as_map_index_key_assignment() {
    let input = r#"
fn noop() {}

fn main() {
  let mut m = Map.new<(), int>()
  m[noop()] = 7
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_unit_call_statement() {
    let input = r#"
fn noop() {}

fn main() {
  (noop())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_discard_parenthesized_unit_call() {
    let input = r#"
fn noop() {}

fn main() {
  let _ = (noop())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binding_parenthesized_unit_call() {
    let input = r#"
fn noop() {}

fn main() {
  let x = (noop())
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_defer_statement() {
    let input = r#"
fn noop() {}

fn main() {
  (defer noop())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_task_statement() {
    let input = r#"
fn noop() {}

fn main() {
  (task { noop() })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_call_base_field_assignment() {
    let input = r#"
struct S { x: int }

fn get(r: mut Ref<S>) -> mut Ref<S> { r }

fn main() {
  let mut s = S { x: 0 }
  (get(&s)).x = 1
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_to_unit_returning_call() {
    let input = r#"
fn noop() {}

fn main() {
  let _ = &noop()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unused_mutable_variable_reassignment() {
    let input = r#"
fn test() {
  let mut x = 0
  x = 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unused_mutable_variable_multiple_reassignments() {
    let input = r#"
fn f() -> int { 42 }
fn g() -> int { 99 }

fn test() {
  let mut x = 0
  x = f()
  x = g()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn static_method_returning_channel_not_hijacked() {
    let input = r#"
struct Foo { ch: Channel<int> }

impl Foo {
  fn new() -> Channel<int> {
    Channel.new<int>()
  }
}

fn test() -> Channel<int> {
  Foo.new()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn free_function_new_returning_channel_not_hijacked() {
    let input = r#"
fn new() -> Channel<int> {
  Channel.new<int>()
}

fn test() -> Channel<int> {
  new()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn local_binding_imaginary_not_hijacked() {
    let input = r#"
fn id(x: int) -> int { x }

fn test() -> int {
  let imaginary = id
  imaginary(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn local_binding_new_not_hijacked() {
    let input = r#"
fn mk() -> int { 42 }

fn test() -> int {
  let new = mk
  new()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn discarded_float_sum_keeps_its_reads() {
    let input = r#"
fn test() {
  let a: float64 = 1
  let x = a + a
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn local_binding_complex_not_hijacked() {
    let input = r#"
fn test() -> complex128 {
  let complex = 3.0
  complex * 2i
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_builtin_imaginary_call() {
    let input = r#"
fn test(c: complex128) -> float64 {
  (imaginary)(c)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_native_ufcs_call() {
    let input = r#"
fn main() {
  let mut xs = [1]
  xs = (Slice.append)(xs, 2)
  let _ = xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_native_instance_method_call() {
    let input = r#"
fn test() -> int {
  let xs = [1, 2, 3]
  (xs.length)()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_tuple_struct_call() {
    let input = r#"
struct Point(int, int)

fn test() -> Point {
  (Point)(1, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_generic_callee_call() {
    let input = r#"
fn id<T>(x: T) -> T { x }

fn test() -> int {
  (id)(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_multi_field_tuple_struct_constructor() {
    let input = r#"
struct Point2D(int, int)
type P = Point2D

fn test() -> P {
  P(1, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_generic_tuple_struct_constructor() {
    let input = r#"
struct Wrapper<T>(T)
type W<T> = Wrapper<T>

fn test() -> W<int> {
  W(5)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_of_call_in_call_args() {
    let input = r#"
fn make_int() -> int { 1 }
fn read_ref(r: Ref<int>) -> int { r.* }
fn side_effect() -> int { 1 }

fn test() -> int {
  side_effect() + read_ref(&make_int())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_of_call_nested_enum_constructors() {
    let input = r#"
enum Expr {
  Num(int),
  Add(Ref<Expr>, Ref<Expr>),
}

fn test() -> Expr {
  Expr.Add(&Expr.Num(1), &Expr.Num(2))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_of_call_no_hoist_when_no_side_effects() {
    let input = r#"
fn takes_two(a: int, b: Ref<int>) -> int { a + b.* }
fn make_int() -> int { 2 }

fn test() -> int {
  takes_two(1, &make_int())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_does_not_collapse_multi_arg_sprint() {
    let input = r#"
import "go:fmt"

fn test() {
  fmt.Println(fmt.Sprint("a", "b"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_still_collapses_single_arg_sprint() {
    let input = r#"
import "go:fmt"

fn test(x: int) {
  fmt.Println(fmt.Sprint(x))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_still_collapses_explicit_sprintf() {
    let input = r#"
import "go:fmt"

fn test(x: int) {
  fmt.Println(fmt.Sprintf("%d", x))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_does_not_collapse_concatenated_format_strings() {
    let input = r#"
import "go:fmt"

fn test(a: int, b: int) {
  fmt.Println(f"a={a}" + f" b={b}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_does_not_collapse_sprintf_plus_call() {
    let input = r#"
import "go:fmt"

fn suffix() -> string {
  "tail"
}

fn test() {
  fmt.Println(fmt.Sprintf("%d", 1) + suffix())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_return_from_underlying_variable_casts() {
    let input = r#"
struct UserId(int)

fn make(i: int) -> UserId {
  i as UserId
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_typed_let_from_underlying_call_casts() {
    let input = r#"
struct UserId(int)

fn raw() -> int { 1 }

fn take(u: UserId) {
  let _ = u
}

fn test() {
  let id: UserId = raw() as UserId
  take(id)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_assignment_from_underlying_value_casts() {
    let input = r#"
struct UserId(int)

fn raw() -> int { 1 }

fn take(u: UserId) {
  let _ = u
}

fn test() {
  let mut id = UserId(0)
  id = raw() as UserId
  take(id)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_struct_field_from_underlying_value_casts() {
    let input = r#"
struct UserId(int)
struct Box { v: UserId }

fn test(i: int) -> Box {
  Box { v: i as UserId }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_block_as_tuple_element_emits_struct_empty() {
    let input = r#"
import "go:fmt"

fn side() {
  fmt.Println("side")
}

fn test() -> int {
  let t = ({ side() }, 1)
  t.1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn typed_function_alias_from_named_function_uses_short_declaration() {
    let input = r#"
type Handler = fn() -> int

fn make_handler() -> int { 1 }

fn use_ref(r: Ref<Handler>) -> int {
  r.*()
}

fn test() -> int {
  let h: Handler = make_handler
  use_ref(&h)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn typed_function_alias_from_block_uses_short_declaration() {
    let input = r#"
type Handler = fn() -> int

fn make_handler() -> int { 1 }

fn use_ref(r: Ref<Handler>) -> int {
  r.*()
}

fn test() -> int {
  let h: Handler = { make_handler }
  use_ref(&h)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn emitted_expr_call_before_setup_arg_capture() {
    let input = r#"
fn side() -> int { 1 }

fn get_y() -> Result<int, error> { Ok(2) }

fn add(_a: int, _b: int) -> int { 0 }

fn run() -> Result<int, error> {
  Ok(add(side(), get_y()?))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn emitted_expr_literal_args_skip_capture() {
    let input = r#"
fn add3(_a: int, _b: int, _c: int) -> int { 0 }

fn run() -> int {
  add3(1, 2, 3)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn emitted_expr_call_after_setup_arg_no_capture() {
    let input = r#"
fn side() -> int { 1 }

fn get_x() -> Result<int, error> { Ok(2) }

fn add(_a: int, _b: int) -> int { 0 }

fn run() -> Result<int, error> {
  Ok(add(get_x()?, side()))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_capped_callable_bounds_eval_order() {
    let input = r#"
fn start() -> int { 1 }
fn end() -> int { 3 }

fn test() -> int {
  let xs = [10, 20, 30, 40]
  let ys = xs[start()..end()]
  ys.length()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_capped_open_base_evaluated_once() {
    let input = r#"
fn make_items() -> Slice<int> { [10, 20, 30] }

fn test() -> int {
  let ys = make_items()[1..]
  ys.length()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_receiver_append_arg_mutates_index() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = 1
  99
}

fn test() -> int {
  let xss = [[10], [20]]
  let mut i = 0
  let ys = xss[i].append(bump(&i))
  ys[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_receiver_append_spread_arg_mutates_index() {
    let input = r#"
fn bump_and_make(i: mut Ref<int>) -> Slice<int> {
  i.* = 1
  [99]
}

fn test() -> int {
  let xss = [[10], [20]]
  let mut i = 0
  let ys = xss[i].append(bump_and_make(&i)...)
  ys[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_callee_eval_order_propagate_arg() {
    let input = r#"
fn make_f(i: Ref<int>) -> fn(int) -> int {
  |x: int| -> int { x }
}

fn get(i: mut Ref<int>) -> Result<int, string> {
  i.* = 1
  Ok(7)
}

fn run() -> Result<int, string> {
  let mut i = 0
  let y = make_f(&i)(get(&i)?)
  Ok(y)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_index_target_frozen_before_rhs() {
    let input = r#"
fn run() -> Result<(), string> {
  let mut xs = [10, 20]
  let mut i = 0
  let bump = || -> Result<int, string> {
    i = 1
    Ok(5)
  }
  xs[i] += bump()?
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_deref_target_frozen_before_rhs() {
    let input = r#"
fn run() -> Result<(), string> {
  let mut a = 10
  let mut b = 20
  let mut p = &a
  let bump = || -> Result<int, string> {
    p = &b
    Ok(5)
  }
  p.* = bump()?
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_deref_field_target_frozen_before_rhs() {
    let input = r#"
struct Box { value: int }

fn run() -> Result<(), string> {
  let mut a = Box { value: 10 }
  let mut b = Box { value: 20 }
  let mut p = &a
  let bump = || -> Result<int, string> {
    p = &b
    Ok(5)
  }
  p.*.value = bump()?
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_implicit_field_target_frozen_before_rhs() {
    let input = r#"
struct Box { value: int }

fn run() -> Result<(), string> {
  let mut a = Box { value: 10 }
  let mut b = Box { value: 20 }
  let mut p = &a
  let bump = || -> Result<int, string> {
    p = &b
    Ok(5)
  }
  p.value = bump()?
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_index_target_frozen_before_call_rhs() {
    let input = r#"
fn run() -> int {
  let mut xs = [10, 20]
  let mut i = 0
  let bump = || -> int { i = 1; 5 }
  xs[i] += bump()
  xs[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_deref_target_frozen_before_call_rhs() {
    let input = r#"
fn run() -> int {
  let mut a = 10
  let mut b = 20
  let mut p = &a
  let repoint = || -> int { p = &b; 5 }
  p.* = repoint()
  a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_identifier_target_reads_before_call_rhs() {
    let input = r#"
fn run() -> int {
  let mut x = 1
  let bump = || -> int { x = 100; 5 }
  x += bump()
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn inline_call_pins_when_later_operand_pins() {
    let input = r#"
fn run() -> int {
  let mut x = 1
  let setx = || -> int { x = 50; 100 }
  let bump = |v: int| -> int { x += 7; v }
  let r = [setx(), x, bump(5)]
  r[0] + r[1] + r[2]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_free_target_keeps_compound_assign_with_call_rhs() {
    let input = r#"
fn pure_add(a: int) -> int { a + 100 }

fn run() -> int {
  let mut x = 5
  x += pure_add(1)
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_free_base_not_pinned_before_call_rhs() {
    let input = r#"
fn pure_add(a: int) -> int { a + 100 }

fn run() -> int {
  let mut ws = [1, 2, 3]
  ws[0] = pure_add(7)
  ws[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_free_operand_not_pinned_before_call() {
    let input = r#"
fn bump(a: int) -> int { a + 1 }

fn run() -> int {
  let mut items: Slice<int> = []
  let mut i = 0
  let ibump = || -> int { i = 1; 10 }
  items = items.append(i, ibump())
  items[0] + items[1]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_receiver_field_assignment_reads_receiver_in_place() {
    let input = r#"
struct Clock { now: int, step: int }

fn advance(now: int, step: int) -> int { now + step }

impl Clock {
  fn tick(self: mut Ref<Clock>) {
    self.now = advance(self.now, self.step)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_field_assignment_pins_pointer_a_closure_retargets() {
    let input = r#"
struct Clock { now: int, step: int }

fn run() -> int {
  let mut a = Clock { now: 0, step: 1 }
  let mut b = Clock { now: 10, step: 1 }
  let mut c = &a
  let swap = || -> int { c = &b; 5 }
  c.now = swap()
  a.now
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_field_assignment_not_pinned_when_never_rebound() {
    let input = r#"
struct Ctx { n: Option<int> }

fn parse() -> Result<int, error> { Ok(7) }

fn step(ctx: mut Ref<Ctx>) -> Result<int, error> {
  ctx.n = None
  Ok(7)
}

fn run(ctx: mut Ref<Ctx>) -> Result<(), error> {
  ctx.n = Some(parse()?)
  Ok(())
}

fn run_step(ctx: mut Ref<Ctx>) -> Result<(), error> {
  ctx.n = Some(step(ctx)?)
  Ok(())
}

impl Ctx {
  fn load(self: mut Ref<Ctx>) -> Result<(), error> {
    self.n = Some(parse()?)
    Ok(())
  }
}

fn from_pattern(slot: Option<mut Ref<Ctx>>) -> Result<(), error> {
  if let Some(c) = slot {
    c.n = Some(parse()?)
  }
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_bound_through_reference_captured_before_loop() {
    let input = r#"
fn count(xs: mut Ref<mut Slice<int>>) -> int {
  let mut iterations = 0
  for _i in 1..xs.length() {
    iterations += 1
    xs.* = []
  }
  iterations
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn reference_field_assignment_pinned_when_rebound_directly_and_in_closure() {
    let input = r#"
struct Ctx { n: int }

fn run(a: mut Ref<Ctx>, b: mut Ref<Ctx>) -> int {
  let mut r = a
  r.n = 1
  let swap = || -> int { r = b; 5 }
  r.n = swap()
  a.n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_field_read_not_pinned_before_append() {
    let input = r#"
struct Suite { name: string, cases: Slice<string> }

impl Suite {
  fn with_case(self: Suite, name: string) -> Suite {
    Suite { name: self.name, cases: self.cases.append(name) }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_field_read_pinned_before_mut_ref_to_its_root() {
    let input = r#"
struct Suite { name: string }
struct Pair { a: string, b: string }

fn rename(s: mut Ref<Suite>) -> string { s.name = "z"; "b" }

fn run() -> string {
  let mut s = Suite { name: "a" }
  let p = Pair { a: s.name, b: rename(&s) }
  p.a + p.b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_field_read_through_pointer_pinned_before_call() {
    let input = r#"
struct Suite { name: string }
struct Pair { a: string, b: string }

fn rename(s: mut Ref<Suite>) -> string { s.name = "z"; "b" }

fn pair(s: Ref<Suite>, other: mut Ref<Suite>) -> Pair {
  Pair { a: s.name, b: rename(other) }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn value_field_callee_not_pinned_before_effectful_arg() {
    let input = r#"
struct Handler { f: fn(int) -> int }

fn run(h: Handler) -> int {
  let mut i = 0
  let bump = || -> int { i = 1; 7 }
  h.f(bump())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn value_field_callee_pinned_when_a_closure_reassigns_its_root() {
    let input = r#"
struct Handler { f: fn(int) -> int }

fn f0(x: int) -> int { x + 10 }
fn f1(x: int) -> int { x + 20 }

fn run() -> int {
  let mut h = Handler { f: f0 }
  let swap = || -> int { h = Handler { f: f1 }; 7 }
  h.f(swap())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn writing_method_on_a_reference_parameter_is_not_pinned() {
    let input = r#"
struct Server { name: string }

impl Server {
  fn greet(self: mut Ref<Server>, suffix: string) -> string {
    self.name += suffix
    self.name
  }
}

fn suffix() -> string { "!" }

fn stop(s: mut Ref<Server>) -> string {
  s.greet(suffix())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn writing_method_pinned_when_a_closure_reassigns_its_reference() {
    let input = r#"
struct Server { name: string }

impl Server {
  fn greet(self: mut Ref<Server>, suffix: string) -> string {
    self.name += suffix
    self.name
  }
}

fn swapped(s: mut Ref<Server>, other: mut Ref<Server>) -> string {
  let mut current = s
  let swap = || -> string {
    current = other
    "?"
  }
  current.greet(swap())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_writing_method_pinned_before_an_argument_replaces_its_embed() {
    let input = r#"
struct Server { name: string }

impl Server {
  fn greet(self: mut Ref<Server>, suffix: string) -> string {
    self.name += suffix
    self.name
  }
}

struct Outer { embed mut Ref<Server> }

fn swap(o: mut Ref<Outer>, other: mut Ref<Server>) -> string {
  o.Server = other
  "!"
}

fn test(o: mut Ref<Outer>, other: mut Ref<Server>) -> string {
  o.greet(swap(o, other))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn writing_value_receiver_pinned_before_an_argument_replaces_its_referent() {
    let input = r#"
struct Server { name: string, hits: mut Slice<int> }

impl Server {
  fn greet(self: mut Server, suffix: string) -> string {
    self.hits[0] += 1
    self.name + suffix
  }
}

fn swap(s: mut Ref<mut Server>, other: mut Server) -> string {
  s.* = other
  "!"
}

fn test(s: mut Ref<mut Server>, other: mut Server) -> string {
  s.greet(swap(s, other))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn setup_read_of_a_closure_mutated_local_keeps_an_earlier_call_first() {
    let input = r#"
fn run() -> int {
  let mut x = 0
  let bump = || -> int {
    x += 1
    0
  }
  bump() + (x + bump())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn value_struct_compound_field_assignment_reads_field_in_place() {
    let input = r#"
struct Counter { total: int }

fn price() -> int { 3 }

fn run() -> int {
  let mut c = Counter { total: 1 }
  c.total = c.total + price()
  c.total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pure_constructor_does_not_force_sibling_pins() {
    let input = r#"
struct Wrap(int)

fn run() -> int {
  let pair = (Wrap(9), Wrap(8))
  pair.0.0 + pair.1.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn values_built_from_stable_operands_stay_inline_before_calls() {
    let input = r##"
import "go:strconv"

struct Command {
  name: string,
  spec: Slice<int>,
  run: fn(int) -> int,
}

fn hex(n: int) -> string { strconv.FormatInt(n as int64, 16) }
fn with_team(xs: Slice<int>) -> Slice<int> { xs }
fn run_a(n: int) -> int { n }
fn section(s: string) -> string { s + "!" }

fn color(r: int, g: int, b: int) -> string {
  "#" + hex(r) + hex(g) + hex(b)
}

fn page(usage: string) -> string {
  f"Usage: {usage} end" + section(usage)
}

fn commands() -> Slice<Command> {
  [
    Command { name: "a", spec: with_team([]), run: run_a },
    Command { name: "b", spec: with_team([1]), run: run_a },
  ]
}

fn rebound(start: int) -> int {
  let mut x = start
  let mut bump = || -> int {
    x = 10
    1
  }
  x + 1 + bump()
}

fn quotient(a: int, b: int) -> int {
  let mut total = 0
  defer { total = a / b + run_a(1) }
  total
}
"##;
    assert_emit_snapshot!(input);
}

#[test]
fn panicking_index_stays_inline_before_a_read_only_native_call() {
    let input = r#"
fn next() -> int { 3 }

fn pick(a: int, found: bool) -> int {
  if found { a } else { 0 }
}

fn pick_then(a: int, found: bool, b: int) -> int {
  if found { a + b } else { b }
}

fn inline(xs: Slice<int>, i: int, s: string) -> int {
  pick(xs[i], s.contains("a"))
}

fn pinned(xs: Slice<int>, i: int, s: string) -> int {
  pick_then(xs[i], s.contains("a"), next())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_field_read_stays_inline_before_a_constructor() {
    let input = r#"
enum Mode {
  Clean,
  Run(int),
}

struct Config { mode: Mode, n: int }
struct Ctx { config: Config }

fn next() -> int { 3 }

fn is_clean(ctx: Ref<Ctx>) -> bool {
  ctx.config.mode == Mode.Clean
}

fn is_first_run(ctx: Ref<Ctx>) -> bool {
  ctx.config.mode == Mode.Run(1)
}

fn is_next_run(ctx: Ref<Ctx>) -> bool {
  ctx.config.mode == Mode.Run(next())
}

fn is_next(ctx: Ref<Ctx>) -> bool {
  ctx.config.n == next()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pure_constructor_with_mutable_read_pins_when_later_operand_pins() {
    let input = r#"
fn run() -> int {
  let mut x = 1
  let bump = || -> int { x = 20; 2 }
  let elems = [Some(x), Some(x + bump()), Some(x)]
  elems[0].unwrap_or(-1) + elems[1].unwrap_or(-1) + elems[2].unwrap_or(-1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn setup_bearing_call_pins_when_later_operand_pins() {
    let input = r#"
fn foo(a: int, b: int) -> int { a + b }

fn run() -> int {
  let mut x = 1
  let setx = || -> int { x = 50; 100 }
  let bump = |v: int| -> int { x += 7; v }
  let r = [foo(x, setx()), x, bump(5)]
  r[0] + r[1] + r[2]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn constructor_lowered_to_conversion_pins_before_call() {
    let input = r#"
struct Box(int)

fn run() -> int {
  let mut x = 1
  let bump = |v: int| -> int { x = 50; v }
  let r = (Box(x), bump(5))
  r.0.0 + r.1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn top_level_reference_not_pinned_before_call() {
    let input = r#"
const BASE = 10

fn eff(x: mut Ref<int>) -> int {
  x.* = 1
  2
}

fn run() -> int {
  let mut i = 0
  let r = [BASE, eff(&i)]
  r[0] + r[1]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_binary_rhs_keeps_grouping_when_left_pinned() {
    let input = r#"
fn run() -> int {
  let mut x = 2
  let mut y = 3
  let bump = || -> int { y = 10; 4 }
  x *= y + bump()
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn index_assignment_base_frozen_before_call_rhs() {
    let input = r#"
fn run() -> int {
  let mut xs = [1, 2, 3]
  let swap = || -> int { xs = [7, 8, 9]; 42 }
  xs[0] = swap()
  xs[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_variable_slice_base_call_evaluated_once() {
    let input = r#"
fn make() -> Slice<int> { [1, 2, 3] }

fn run() -> int {
  let r = 1..
  let s = make()[r]
  s.length()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn selector_callee_eval_order_captured() {
    let input = r#"
fn f0(x: int) -> int { x + 10 }
fn f1(x: int) -> int { x + 20 }
struct Handler { f: fn(int) -> int }

fn run() -> Result<int, string> {
  let hs = [Handler { f: f0 }, Handler { f: f1 }]
  let mut i = 0
  let get = || -> Result<int, string> { i = 1; Ok(7) }
  let y = hs[i].f(get()?)
  Ok(y)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn selector_receiver_append_arg_mutates_index() {
    let input = r#"
struct Holder { slc: Slice<int> }
fn bump(i: mut Ref<int>) -> int { i.* = 1; 99 }

fn run() -> int {
  let hs = [Holder { slc: [10] }, Holder { slc: [20] }]
  let mut i = 0
  let ys = hs[i].slc.append(bump(&i))
  ys[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn index_target_constructor_rhs_not_frozen() {
    let input = r#"
struct Wrap(int)

fn run() -> int {
  let mut xs = [Wrap(0), Wrap(0)]
  let i = 0
  xs[i] = Wrap(5)
  xs[0].0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_arg_callee_eval_order() {
    let input = r#"
struct Box { v: int }
fn f0(b: Box) -> int { b.v }
fn f1(b: Box) -> int { b.v }

fn run() -> int {
  let fs = [f0, f1]
  let mut i = 0
  let bump = || -> int { i = 1; 7 }
  let y = fs[i](Box { v: bump() })
  y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_literal_rhs_index_target_frozen() {
    let input = r#"
fn run() -> int {
  let mut xs = [[0], [0]]
  let mut i = 0
  let bump = || -> int { i = 1; 5 }
  xs[i] = [bump()]
  xs[0][0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn field_receiver_append_arg_mutates_field() {
    let input = r#"
struct Holder { slc: Slice<int> }

fn run() -> int {
  let mut h = Holder { slc: [10] }
  let bump = || -> int { h.slc = [99]; 7 }
  let ys = h.slc.append(bump())
  ys[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_rhs_index_target_frozen() {
    let input = r#"
fn lo() -> int { 0 }

fn run() -> int {
  let mut rs = [0..0, 0..0]
  let mut i = 0
  let bump = || -> int { i = 1; 5 }
  rs[i] = lo()..bump()
  rs[0].end
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn identifier_native_receiver_arg_mutates_index() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int { i.* = 1; 99 }

fn run() -> int {
  let xss = [[10], [20]]
  let mut i = 0
  let ys = Slice.append(xss[i], bump(&i))
  ys[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_string_operands_concatenate() {
    let input = r#"
fn greet(first: string, last: string) -> string {
  f"Hello, {first} {last}!"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_adjacent_string_operands_concatenate() {
    let input = r#"
fn join(a: string, b: string) -> string {
  f"{a}{b}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_solo_string_operand_is_the_operand() {
    let input = r#"
fn same(name: string) -> string {
  f"{name}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_concatenation_keeps_text_escapes() {
    let input = r#"
fn wrap(a: string, b: string) -> string {
  f"{{{a}}} 100% \"{b}\"\n"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_string_alias_operand_concatenates() {
    let input = r#"
type Name = string

fn greet(n: Name) -> string {
  f"hi {n}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_newtype_over_string_keeps_sprintf() {
    let input = r#"
#[display]
struct Id(string)

fn show(id: Id) -> string {
  f"id {id}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_mixed_operands_keep_sprintf() {
    let input = r#"
fn count(name: string, n: int) -> string {
  f"{name} has {n}"
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_concatenation_as_byte_at_receiver_is_parenthesized() {
    let input = r#"
fn first(b: string) -> byte {
  f"x{b}".byte_at(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_concatenation_as_length_receiver() {
    let input = r#"
fn size(b: string) -> int {
  f"x{b}".length()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_concatenation_operands_keep_evaluation_order() {
    let input = r#"
import "go:fmt"

fn first() -> string { fmt.Println("first"); "a" }
fn second() -> string { fmt.Println("second"); "b" }

fn main() {
  fmt.Println(f"{first()} and {second()}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn errors_new_string_only_format_string_stays_errors_new() {
    let input = r#"
import "go:errors"

fn fail(path: string) -> error {
  errors.New(f"cannot open {path}")
}

fn main() {
  let _ = fail("x")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_string_only_format_string_prints_concatenation() {
    let input = r#"
import "go:fmt"

fn main() {
  let name = "Ada"
  fmt.Println(f"Hello {name}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_concatenation_is_captured_before_later_argument_setup() {
    let input = r#"
import "go:fmt"

fn next(s: string) -> Result<string, error> { fmt.Println(s); Ok(s) }
fn log(s: string) -> string { fmt.Println(s); s }
fn show(a: string, b: string) -> string { a + b }

fn run() -> Result<string, error> {
  Ok(show(f"{next("one")?}{log("two")}", next("three")?))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fmt_println_does_not_collapse_concatenation_that_starts_with_sprintf() {
    let input = r#"
import "go:fmt"

fn b() -> string { "b" }

fn main() {
  fmt.Println(f"{fmt.Sprintf("%02d", 1)}{b()}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_strings_stay_inline_before_later_calls() {
    let input = r#"
import "go:time"

struct Box { n: int }
struct Card { a: string, b: string, c: string }

fn bump(b: mut Ref<Box>) -> string {
  b.n += 10
  f"bumped{b.n}"
}

fn read_then_bump(b: mut Ref<Box>) -> Card {
  Card { a: f"{b.n}-x", b: "", c: bump(b) }
}

fn solo_then_bump(b: mut Ref<Box>) -> Card {
  Card { a: f"{b.n}", b: "", c: bump(b) }
}

fn duration_then_bump(d: time.Duration, b: mut Ref<Box>) -> Card {
  Card { a: f"{d}", b: "", c: bump(b) }
}

fn test() {
  let mut b = Box { n: 1 }
  let card = read_then_bump(&b)
  if card.a != "1-x" { panic("the f-string should read before the later call") }
  if card.c != "bumped11" { panic("the later call should run once") }
  let solo = solo_then_bump(&b)
  if solo.a != "11" { panic("a solo f-string should read before the later call") }
  let timed = duration_then_bump(time.Second, &b)
  if timed.a != "1s" { panic("a Go named type should format with its String method") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn byte_at_on_ref_receiver_is_parenthesized() {
    let input = r#"
fn first(r: Ref<string>) -> byte {
  r.byte_at(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_solo_deref_operand_as_byte_at_receiver_is_parenthesized() {
    let input = r#"
fn first(r: Ref<string>) -> byte {
  f"{r.*}".byte_at(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn compound_assignment_runs_an_effectful_index_once() {
    let input = r#"
fn main() {
  let mut counter = 0
  let next = || { counter += 1; counter - 1 }
  let mut values = [0, 0, 0]
  values[next()] += next() * 10
  let _ = values
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_field_write_through_an_effectful_index_pins_the_address() {
    let input = r#"
struct Buffer { data: Array<int, 4> }

fn main() {
  let mut counter = 0
  let next = || { counter += 1; counter - 1 }
  let mut buffer = Buffer { data: Array.new<int, 4>() }
  buffer.data[next()] = 7
  buffer.data[next()] += 1
  let _ = buffer
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_generated_local_takes_a_readable_name_unless_it_is_taken() {
    let input = r#"
import "go:strconv"

fn parse_twice(a: string, b: string) -> Result<int, error> {
  let x = strconv.Atoi(a)?
  let y = strconv.Atoi(b)?
  Ok(x + y)
}

fn beside_a_user_name(text: string) -> Result<int, error> {
  let ret = 7
  let n = strconv.Atoi(text)?
  Ok(n + ret)
}

fn over_a_later_binding(flag: bool) -> string {
  let text = if flag { "yes" } else { "no" }
  text
}

fn test() {
  match parse_twice("1", "2") {
    Ok(n) => { if n != 3 { panic("one plus two is three") } },
    Err(_) => { panic("expected two parsed numbers") },
  }
  match beside_a_user_name("1") {
    Ok(n) => { if n != 8 { panic("a user name must keep its own value") } },
    Err(_) => { panic("expected a parsed number") },
  }
  if over_a_later_binding(true) != "yes" { panic("a later binding must not shadow the slot") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unread_bindings_that_can_panic_keep_their_reads() {
    let input = r#"
fn index_past_end(xs: Slice<int>, i: int) -> int {
  let x = xs[i]
  let _ = x
  xs.length() + i
}

fn divide_by_zero(a: int, b: int) -> int {
  let q = a / b
  let _ = q
  a + b
}

fn slice_past_end(xs: Slice<int>) -> int {
  let s = xs[1..5]
  let _ = s
  xs.length()
}

fn shift_by_negative_count(a: int, count: int) -> int {
  let shifted = a << count
  let _ = shifted
  a + count
}

fn test() {
  if recover { index_past_end([1, 2], 5) }.is_ok() { panic("an index past the end should panic") }
  if recover { divide_by_zero(7, 0) }.is_ok() { panic("a division by zero should panic") }
  if recover { slice_past_end([1, 2]) }.is_ok() { panic("a slice past the end should panic") }
  if recover { shift_by_negative_count(1, -1) }.is_ok() { panic("a negative shift count should panic") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn writable_arguments_and_pure_calls_need_no_copy() {
    let input = r#"
import "go:fmt"
import "go:sort"

fn g() -> int { 1 }

fn sorted_text() -> string {
  let mut xs = [3, 1]
  sort.Ints(xs)
  fmt.Sprint(xs, g())
}

fn rebound_text() -> string {
  let mut xs = [3, 1]
  sort.Ints(xs)
  let mut reset = || { xs = [9] }
  let bump = || -> int {
    reset()
    1
  }
  fmt.Sprint(xs, bump())
}

fn evens_times_ten(xs: Slice<int>) -> Slice<int> {
  xs.filter(|x| x % 2 == 0).map(|x| x * 10)
}

struct Stack { items: Slice<int> }

impl Stack {
  fn pop(self: mut Ref<Self>) -> Option<int> {
    if self.items.length() == 0 {
      return None
    }
    let last = self.items[self.items.length() - 1]
    self.items = self.items[..self.items.length() - 1]
    Some(last)
  }
}

fn test() {
  if sorted_text() != "[1 3] 1" { panic("a sorted slice should print in order") }
  if rebound_text() != "[1 3] 1" { panic("a later rebinding must not change an earlier argument") }
  let out = evens_times_ten([1, 2, 3, 4])
  if out.length() != 2 || out[1] != 40 { panic("even elements should be scaled") }
  let mut st = Stack { items: [1, 2] }
  if st.pop().unwrap_or(0) != 2 || st.items.length() != 1 { panic("pop should take the last element") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_diverging_assignment_still_evaluates_its_target() {
    let input = r#"
fn die() -> Never {
  panic("boom")
}

fn test() {
  let mut count = 0
  let next = || -> int {
    count += 1
    0
  }
  let mut xs = [0, 0]
  let r = recover { xs[next()] = die() }
  if r.is_ok() { panic("die did not panic") }
  if count != 1 { panic(f"the index ran {count} times") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_diverging_slice_element_panics_at_run_time() {
    let input = r#"
fn die() -> Never {
  panic("boom")
}

fn test() {
  let r = recover { let xs = [1, die()]; xs.length() }
  if r.is_ok() { panic("die did not panic") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_diverging_map_entry_panics_at_run_time() {
    let input = r#"
fn die() -> Never {
  panic("boom")
}

fn test() {
  let r = recover { let m = Map.from([("a", 1), ("b", die())]); m.length() }
  if r.is_ok() { panic("die did not panic") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn typed_go_constant_cast_to_int_keeps_the_conversion() {
    let input = r#"
import "go:crypto/tls"
import "go:fmt"

fn main() {
  let n = tls.TLS_FALLBACK_SCSV as int
  fmt.Println(n * 10)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn package_constants_and_functions_need_no_copy_before_a_call() {
    let input = r#"
import "go:flag"
import "go:math"
import "go:strings"

fn bump() -> int {
  flag.Usage = || {}
  1
}

fn run(f: fn(string) -> string, n: int) -> string {
  f(f"{n}")
}

fn call(f: fn(), n: int) -> int {
  f()
  n
}

fn test() {
  let a = math.MaxInt8 + bump()
  let s = run(strings.ToUpper, bump())
  let mut seen = ""
  flag.Usage = || { seen = "original" }
  let n = call(flag.Usage, bump())
  if a != 128 || s != "1" || n != 1 { panic(f"a={a} s={s} n={n}") }
  if seen != "original" { panic("the reassigned flag.Usage ran") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn plain_contains_does_not_stage_earlier_reads() {
    assert_emit_snapshot!(
        r#"import "go:fmt"
fn pair(a: int, b: bool) -> string { f"{a} {b}" }
fn main() {
    let values = [1]
    fmt.Println(pair(values[0], values.contains(3)))
}
"#
    );
}

#[test]
fn custom_contains_stages_earlier_reads() {
    assert_emit_snapshot!(
        r#"import "go:fmt"
struct Item { id: int, change: fn() }
impl Item { fn equals(self, other: Item) -> bool { self.change(); self.id == other.id } }
fn pair(a: int, b: bool) -> string { f"{a} {b}" }
fn main() {
    let mut values = [1]
    let item = Item { id: 3, change: || { values[0] = 9 } }
    let items = [item]
    fmt.Println(pair(values[0], items.contains(item)))
    fmt.Println(values[0])
    values[0] = 1
    let needle = || { values[0] = 7; 3 }
    fmt.Println(pair(values[0], values.contains(needle())))
    fmt.Println(values[0])
}
"#
    );
}

#[test]
fn read_only_reference_before_value_copy_and_mutation() {
    assert_emit_snapshot!(
        r#"import "go:fmt"
struct Data { n: int }
fn inspect(value: Ref<Data>) -> int { value.n }
fn bump(value: mut Ref<Data>) -> int { value.n += 1; value.n }
fn main() {
    let mut data = Data { n: 1 }
    let triple = (inspect(&data), data, bump(&data))
    fmt.Println(triple.0, triple.1.n, triple.2)
}
"#
    );
}

#[test]
fn discarded_conversion_is_not_written_as_a_statement() {
    let input = r#"
fn f(s: string) {
  s.bytes()
  let _ = 1
}

fn main() { f("a") }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn shift_of_untyped_constant_by_variable_takes_count_type() {
    let input = r#"
fn test(n: uint) -> uint {
  let v = 1 << n
  let w: uint = v
  w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn shift_of_untyped_constant_into_newtype_keeps_type() {
    let input = r#"
struct Tiny(int8)

fn take(t: Tiny) -> Tiny { t }

fn f(n: Tiny) -> Tiny {
  let mut x: Tiny = 1 << n
  x = 2 << n
  let y = take(1 << n)
  x + y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unused_typed_let_of_large_constant_is_dropped() {
    let input = r#"
fn test() {
  let c: uint64 = 1 << 63
  let d: uint64 = 1 + 18446744073709551614
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_of_block_holding_closure() {
    let input = r#"
fn compose(f: fn(int) -> int, g: fn(int) -> int) -> fn(int) -> int {
  |x: int| f({
  |x: int| g(f(g(x)))
}(g(x)))
}

fn main() { }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_with_diverging_element() {
    let input = r#"
import "go:fmt"

fn side() {
  fmt.Println("side")
}

fn test() -> int {
  let t = ({ side() }, 1)
  t.1
}

fn main() { let t = ({ panic("a one should match") }, 1); }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn code_after_diverging_let_is_dropped() {
    let input = r#"
fn identity(value: int) -> int {
  value
}

fn describe(value: Unknown) -> string {
  match assert_type<string>(value) {
    Some(text) => text,
    None => "",
  }
}

fn shadow() {
  let value = {
    panic("shadowing Unknown binding was declared at the concrete type")
  }
  let mut value: Unknown = identity(value)
  value = "two"
  if describe(value) != "two" {
    panic("shadowing Unknown binding was declared at the concrete type")
  }
}

fn main() { }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn code_after_infinite_loop_is_dropped() {
    let input = r#"
fn unit() {}

fn test(c: bool) -> (Unknown, Unknown, Unknown, Unknown, Unknown) {
  let bare: Unknown = loop { () }
  let empty: Unknown = loop {
    break {}
  }
  let paren: Unknown = loop {
    break ({ () })
  }
  let no_else: Unknown = loop {
    break if c { unit() }
  }
  let arms: Unknown = loop {
    break if c {} else { () }
  }
  (bare, empty, paren, no_else, arms)
}

fn main() { }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn code_after_diverging_argument_is_dropped() {
    let input = r#"import "go:fmt"
struct Item { id: int, change: fn() }
impl Item { fn equals(self, other: Item) -> bool { self.change(); self.id == other.id } }
fn pair(a: int, b: bool) -> string { f"{a} {b}" }
fn run() {
    let mut values = [1]
    let item = Item { id: 3, change: || { values[0] = 9 } }
    let items = [item]
    fmt.Println(pair(values[0], items.contains(item)))
    fmt.Println(values[0])
    values[0] = 1
    let needle = || { panic("the first arm should return one") }
    fmt.Println(pair(values[0], values.contains(needle())))
    fmt.Println(values[0])
}

fn main() { }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn call_of_block_holding_function_value() {
    let input = r#"
struct Bar { n: int }

impl Bar {
  fn get(self: Ref<Bar>) -> int { self.n }
}

fn id<T>(x: T) -> T { x }

fn test() -> int {
  let mut b = Bar { n: 1 }
  let g = |y: int| y
  let wrapped = { Some }(2)
  { id }(3) + { b.get }() + { g }(4) + wrapped.unwrap_or(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_literal_payload_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
struct S { n: int }

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn take(e: E, _x: int) -> int {
  match e { E.V(n) => n }
}

fn main() {
  let mut s = S { n: 1 }
  let result = take(E.V(s.n), bump(&s))
  if result != 1 { panic("wrong order") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_enum_literal_payload_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
struct S { n: int }
struct Pair { e: E, x: int }

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut s = S { n: 1 }
  let pair = Pair { e: E.V(s.n), x: bump(&s) }
  match pair.e {
    E.V(n) => if n != 1 { panic("wrong order") },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_literal_layout_by_width_and_source_lines() {
    let input = r#"
import "go:fmt"

struct P { a: string, b: int }

fn main() {
  let at_limit = P { a: "xxxxxxxxxxxxxxxxxxxxxxxxx", b: 1 }
  let over_limit = P { a: "xxxxxxxxxxxxxxxxxxxxxxxxxx", b: 1 }
  let written_on_lines = P {
    a: "x",
    b: 1,
  }
  let with_closure = [|| 1, || {
    let n = 2
    n
  }]
  fmt.Println(at_limit, over_limit, written_on_lines, with_closure.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_literal_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
struct S { n: int }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n,
    }
  }
}

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut s = S { n: 1 }
  let method = E.V(s.n).take(bump(&s))
  let mut t = S { n: 1 }
  let qualified = E.take(E.V(t.n), bump(&t))
  if method != 1 || qualified != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_variant_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V { n: int } }
struct S { n: int }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V { n } => n,
    }
  }
}

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut s = S { n: 1 }
  let result = E.V { n: s.n }.take(bump(&s))
  if result != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn inline_payload_expression_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
enum L { V(Slice<int>) }
enum F { V(float64) }
struct S { n: int }
struct Pair(E, int)

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n,
    }
  }
}

impl F {
  fn take(self, _x: int) -> float64 {
    match self {
      F.V(n) => n,
    }
  }
}

impl L {
  fn first(self, _x: int) -> int {
    match self {
      L.V(xs) => xs[0],
    }
  }
}

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut a = S { n: 1 }
  let sum = E.V(a.n + 0).take(bump(&a))
  let mut b = S { n: 1 }
  let negated = E.V(-b.n).take(bump(&b))
  let mut c = S { n: 1 }
  let cast = F.V(c.n as float64).take(bump(&c))
  let mut d = S { n: 1 }
  let slice = L.V([d.n]).first(bump(&d))
  let mut e = S { n: 1 }
  let pair = Pair(E.V(e.n), 0).0.take(bump(&e))
  if sum != 1 || negated != -1 || cast != 1 || slice != 1 || pair != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_and_reference_payload_receiver_read_before_later_mutation() {
    let input = r#"
enum Text { V(string) }
enum Cell { V(Ref<int>) }
struct S { text: string, n: int }

impl Text {
  fn take(self, _x: int) -> string {
    match self {
      Text.V(text) => text,
    }
  }
}

impl Cell {
  fn take(self, _x: int) -> int {
    match self {
      Cell.V(n) => n.*,
    }
  }
}

fn bump(s: mut Ref<S>) -> int {
  s.text = "after"
  s.n = 2
  0
}

fn main() {
  let mut s = S { text: "before", n: 1 }
  let text = Text.V(f"{s.text}!").take(bump(&s))
  let xs = [1, 2]
  let mut i = 0
  let change = || {
    i = 1
    0
  }
  let cell = Cell.V(&xs[i]).take(change())
  let mut t = S { text: "", n: 1 }
  let boxed = Cell.V(&t.n).take(bump(&t))
  if text != "before!" || cell != 1 || boxed != 2 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_reference_payload_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(Ref<int>) }
struct S { n: int }
struct Outer { embed mut Ref<S> }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n.*,
    }
  }
}

fn main() {
  let mut a = S { n: 1 }
  let mut b = S { n: 2 }
  let mut o = Outer { S: &a }
  let change = || {
    o.S = &b
    0
  }
  let result = E.V(&o.n).take(change())
  if result != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_payload_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
struct S { n: int }
struct Outer { embed mut Ref<S> }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n,
    }
  }
}

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut s = S { n: 1 }
  let o = Outer { S: &s }
  let result = E.V(o.n).take(bump(&s))
  if result != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn native_call_payload_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(bool) }

impl E {
  fn take(self, _x: int) -> bool {
    match self {
      E.V(b) => b,
    }
  }
}

fn main() {
  let mut text = ""
  let change = || {
    text = "filled"
    0
  }
  let result = E.V(text.is_empty()).take(change())
  if !result {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagated_payload_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n,
    }
  }
}

fn test() -> Option<int> {
  let mut x: Option<int> = Some(1)
  let change = || {
    x = Some(2)
    0
  }
  Some(E.V(x?).take(change()))
}

fn main() {
  if test().unwrap_or(0) != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn panicking_payload_receiver_panics_before_later_argument() {
    let input = r#"
enum E { V(int) }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n,
    }
  }
}

fn later(count: mut Ref<int>) -> int {
  count.* += 1
  0
}

fn test(d: int, count: mut Ref<int>) -> int {
  E.V(1 / d).take(later(count))
}

fn main() {
  let mut count = 0
  let _ = recover { test(0, &count) }
  if count != 0 {
    panic("argument ran before receiver panicked")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn cast_enum_literal_receiver_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
type Alias = E
struct S { n: int }

impl E {
  fn take(self, _x: int) -> int {
    match self {
      E.V(n) => n,
    }
  }
}

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut s = S { n: 1 }
  let result = (E.V(s.n) as Alias).take(bump(&s))
  if result != 1 {
    panic("wrong order")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_of_call_result_in_payload_read_before_later_mutation() {
    let input = r#"
enum E { V(int) }
struct S { n: int }
struct Outer { embed mut Ref<S> }

fn outer(s: mut Ref<S>) -> Outer {
  Outer { S: s }
}

fn first(e: E, _other: int) -> int {
  match e {
    E.V(v) => v,
  }
}

fn second(n: int, _other: int) -> int {
  n
}

fn bump(s: mut Ref<S>) -> int {
  s.n = 2
  0
}

fn main() {
  let mut s = S { n: 1 }
  let v = first(E.V(outer(&s).n), bump(&s))
  let mut t = S { n: 1 }
  let w = second(outer(&t).n, bump(&t))
  let mut u = S { n: 1 }
  let o = Outer { S: &u }
  let x = first(E.V(o.n), bump(&u))
  if v != 1 || w != 1 || x != 1 {
    panic(f"got {v} {w} {x}")
  }
}
"#;
    assert_emit_snapshot!(input);
}
