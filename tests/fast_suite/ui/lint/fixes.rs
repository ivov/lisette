use crate::_harness::lint::lint;
use crate::{assert_fix_snapshot, assert_no_fix, assert_no_lint_warnings};

#[test]
fn fix_bool_literal_comparison_eq_true() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = true;
  let _ = x == true
}
"#
    );
}

#[test]
fn fix_discarded_unit_binding_call() {
    assert_fix_snapshot!(
        r#"
struct Options { port: string }
fn configure(o: mut Ref<Options>) { o.*.port = "8080" }
fn main() {
  let mut o = Options{ port: "" }
  let _ = configure(&o)
  let _ = o.port
}
"#
    );
}

#[test]
fn fix_discarded_unit_binding_unit_literal() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = ()
}
"#
    );
}

#[test]
fn fix_bool_literal_comparison_ne_true() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = true;
  let _ = x != true
}
"#
    );
}

#[test]
fn fix_redundant_operation_identity() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = 5
  let _ = 0 + x
}
"#
    );
}

#[test]
fn fix_redundant_operation_constant() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = 5
  let _ = x * 0
}
"#
    );
}

#[test]
fn fix_redundant_operation_keeps_operand_parens() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let a = 1
  let b = 2
  let c = 3
  let _ = (a + b) * 1 * c
}
"#
    );
}

#[test]
fn fix_double_bool_negation() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = true;
  let _ = !!x
}
"#
    );
}

#[test]
fn fix_double_bool_negation_with_parens() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = true;
  let _ = !(!x)
}
"#
    );
}

#[test]
fn fix_double_int_negation() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = 5;
  let _ = --x
}
"#
    );
}

#[test]
fn fix_negated_equality_equal() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let a = true;
  let b = false;
  let _ = !(a == b)
}
"#
    );
}

#[test]
fn fix_negated_equality_not_equal() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let a = true;
  let b = false;
  let _ = !(a != b)
}
"#
    );
}

#[test]
fn fix_redundant_sprintf() {
    assert_fix_snapshot!(
        r#"
import "go:fmt"

fn main() {
  let s = "hello"
  let _ = fmt.Sprintf("%s", s)
}
"#
    );
}

#[test]
fn fix_redundant_sprintf_wraps_binary_argument() {
    assert_fix_snapshot!(
        r#"
import "go:fmt"

fn size(a: string, b: string) -> int {
  fmt.Sprintf("%s", a + b).length()
}

fn main() {
  let _ = size("x", "y")
}
"#
    );
}

#[test]
fn fix_redundant_sprintf_keeps_parenthesized_argument() {
    assert_fix_snapshot!(
        r#"
import "go:fmt"

fn size(a: string, b: string) -> int {
  fmt.Sprintf("%s", (a + b)).length()
}

fn main() {
  let _ = size("x", "y")
}
"#
    );
}

#[test]
fn fix_printf_non_constant_format() {
    assert_fix_snapshot!(
        r#"
import "go:fmt"

fn show(message: string) {
  fmt.Printf(message)
}

fn main() {
  show("ok")
}
"#
    );
}

#[test]
fn fix_printf_non_constant_format_skips_piped_call() {
    assert_no_fix!(
        r#"
import "go:fmt"

fn show(message: string) {
  message |> fmt.Printf
}

fn main() {
  show("ok")
}
"#
    );
}

#[test]
fn fix_map_identity_option() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let o: Option<int> = Some(1)
  let _ = o.map(|x| x)
}
"#
    );
}

#[test]
fn fix_manual_compound_assignment() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let mut x = 5;
  x = x + 1;
  let _ = x
}
"#
    );
}

#[test]
fn fix_redundant_field_names() {
    assert_fix_snapshot!(
        r#"
struct Point { x: int, y: int }

fn read(p: Point) -> int { p.x + p.y }

fn make(x: int) -> Point {
  Point { x: x, y: 0 }
}
"#
    );
}

#[test]
fn fix_redundant_field_names_parenthesized() {
    assert_fix_snapshot!(
        r#"
struct Point { x: int, y: int }

fn read(p: Point) -> int { p.x + p.y }

fn make(x: int) -> Point {
  Point { x: (x), y: 0 }
}
"#
    );
}

#[test]
fn fix_redundant_field_names_multiple() {
    assert_fix_snapshot!(
        r#"
struct Point { x: int, y: int }

fn read(p: Point) -> int { p.x + p.y }

fn make(x: int, y: int) -> Point {
  Point { x: x, y: y }
}
"#
    );
}

#[test]
fn fix_uninterpolated_fstring() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let msg = f"hello world";
  let _ = msg
}
"#
    );
}

#[test]
fn fix_uninterpolated_fstring_collapses_brace_escapes() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let msg = f"a {{ b }}";
  let _ = msg
}
"#
    );
}

#[test]
fn self_comparison_has_no_fix() {
    assert_no_fix!(
        r#"
fn main() {
  let x = 5;
  let _ = x == x
}
"#
    );
}

#[test]
fn redundant_operation_keeps_division_multiplied_by_zero() {
    assert_no_fix!(
        r#"
pub fn ratio(a: int, b: int) -> int {
  0 * (a / b)
}
"#
    );
}

#[test]
fn redundant_operation_keeps_remainder_before_or_true() {
    assert_no_fix!(
        r#"
pub fn divides(a: int, b: int) -> bool {
  a % b == 0 || true
}
"#
    );
}

#[test]
fn redundant_operation_keeps_division_before_and_false() {
    assert_no_fix!(
        r#"
pub fn positive(a: int, b: int) -> bool {
  a / b > 0 && false
}
"#
    );
}

#[test]
fn fix_manual_is_empty() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let xs = [1, 2, 3]
  let _ = xs.length() == 0
}
"#
    );
}

#[test]
fn fix_unnecessary_first_then_check() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let xs = [1, 2, 3, 4]
  let _ = xs.get(0).is_some()
}
"#
    );
}

#[test]
fn fix_redundant_slice_bounds() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let xs = [1, 2, 3, 4, 5]
  let a = 2
  let _ = xs[a..xs.length()]
}
"#
    );
}

#[test]
fn fix_unnecessary_bool_assignment() {
    assert_fix_snapshot!(
        r#"
pub fn f(c: bool) -> bool {
  let mut x = false
  if c {
    x = true
  } else {
    x = false
  }
  x
}
"#
    );
}

#[test]
fn fix_manual_bytes_equal() {
    assert_fix_snapshot!(
        r#"
import "go:bytes"

fn main() {
  let a = "hello" as Slice<byte>
  let b = "world" as Slice<byte>
  let _ = bytes.Compare(a, b) == 0
}
"#
    );
}

#[test]
fn fix_manual_replace_all() {
    assert_fix_snapshot!(
        r#"
import "go:strings"

fn main() {
  let s = "hello world"
  let _ = strings.Replace(s, "o", "0", -1)
}
"#
    );
}

#[test]
fn fix_manual_time_since() {
    assert_fix_snapshot!(
        r#"
import "go:time"

fn main() {
  let t = time.Now()
  let _ = time.Now().Sub(t)
}
"#
    );
}

#[test]
fn fix_manual_time_until() {
    assert_fix_snapshot!(
        r#"
import "go:time"

fn main() {
  let deadline = time.Now()
  let _ = deadline.Sub(time.Now())
}
"#
    );
}

#[test]
fn fix_unnecessary_raw_string() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let msg = r"hello";
  let _ = msg
}
"#
    );
}

#[test]
fn fix_excess_parens_on_condition() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let x = 5;
  if (x > 0) {
    let _ = x;
  }
}
"#
    );
}

#[test]
fn fix_wildcard_in_or_patterns() {
    assert_fix_snapshot!(
        r#"
pub fn test(n: int) -> int {
  match n {
    0 | _ => 1,
  }
}
"#
    );
}

#[test]
fn fix_wildcard_in_nested_or_pattern() {
    assert_fix_snapshot!(
        r#"
pub fn test(o: Option<int>) -> int {
  match o {
    Some(0 | _) => 1,
    None => 0,
  }
}
"#
    );
}

#[test]
fn redundant_guards_no_fix_with_or_pattern() {
    assert_no_fix!(
        r#"
pub fn test(t: (int, int)) -> int {
  match t {
    (0 | 0, x) if x == 1 => 1,
    _ => 0,
  }
}
"#
    );
}

#[test]
fn wildcard_in_or_pattern_in_guarded_arm_no_warning() {
    assert_no_lint_warnings!(
        r#"
pub fn test(n: int, retry: fn() -> bool) -> int {
  match n {
    0 | _ if retry() => 1,
    _ => 0,
  }
}
"#
    );
}

#[test]
fn fix_collapsible_match_with_or_pattern_in_inner_arm() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> int {
  match o {
    Some(x) => match x {
      1 | 2 => 10,
      _ => 0,
    },
    _ => 0,
  }
}
"#
    );
}

#[test]
fn fix_unnecessary_question_mark() {
    assert_fix_snapshot!(
        r#"
fn consume() -> Option<int> {
  let x: Option<int> = Some(1)
  Some(x?)
}
"#
    );
}

#[test]
fn fix_multiply_by_minus_one() {
    assert_fix_snapshot!(
        r#"
fn negate(x: int) -> int {
  x * -1
}
"#
    );
}

#[test]
fn fix_unnecessary_splitn() {
    assert_fix_snapshot!(
        r#"
import "go:strings"

fn main() {
  let s = "a,b,c"
  let _ = strings.SplitN(s, ",", -1)
}
"#
    );
}

#[test]
fn fix_eager_split_in_loop() {
    assert_fix_snapshot!(
        r#"
import "go:strings"

pub fn count(s: string) -> int {
  let mut n = 0
  for part in strings.Split(s, ",") {
    n += part.length()
  }
  n
}
"#
    );
}

#[test]
fn fix_unnecessary_reference() {
    assert_fix_snapshot!(
        r#"
pub fn foo(x: Ref<int>) {
  let _ = &x;
}
"#
    );
}

#[test]
fn fix_unnecessary_return() {
    assert_fix_snapshot!(
        r#"
fn five() -> int {
  return 5
}
"#
    );
}

#[test]
fn fix_redundant_rebinding() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let a = 5;
  let a = a;
  let _ = a
}
"#
    );
}

#[test]
fn fix_unnecessary_mut() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let mut x = 5
  let _ = x
}
"#
    );
}

#[test]
fn fix_expression_only_fstring() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let name = "world"
  let _ = f"{name}"
}
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_first_of_many() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = 1 |> add(_, 2)
}

fn add(a: int, b: int) -> int { a + b }
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_sole_argument() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = 1 |> double(_)
}

fn double(n: int) -> int { n * 2 }
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_keeps_type_arguments() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = 1 |> wrap<int>(_)
}

fn wrap<T>(value: T) -> Option<T> { Some(value) }
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_trailing_comma() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = 1 |> double(_,)
}

fn double(n: int) -> int { n * 2 }
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_keeps_comment() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = 1 |> add(
    _, // first
    2,
  )
}

fn add(a: int, b: int) -> int { a + b }
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_multiline() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let _ = 1 |> add(
    _,
    2,
  )
}

fn add(a: int, b: int) -> int { a + b }
"#
    );
}

#[test]
fn fix_redundant_pipeline_placeholder_before_spread() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let rest = [2, 3]
  let _ = 1 |> total(_, rest...)
}

fn total(first: int, rest: VarArgs<int>) -> int { first + rest.length() }
"#
    );
}

#[test]
fn fix_expression_only_fstring_parenthesizes_binary() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let a = "x"
  let b = "y"
  let _ = f"{a + b}".length()
}
"#
    );
}

#[test]
fn fix_unused_import() {
    assert_fix_snapshot!(
        r#"
import "go:fmt"

fn main() {
  let _ = 5
}
"#
    );
}

#[test]
fn fix_unused_import_with_alias() {
    assert_fix_snapshot!(
        r#"
import f "go:fmt"

fn main() {
  let _ = 5
}
"#
    );
}

#[test]
fn fix_unnecessary_update() {
    assert_fix_snapshot!(
        r#"
struct Config { debug: bool, port: int }

fn read(c: Config) -> int { if c.debug { c.port } else { 0 } }

fn rebuild(base: Config) -> Config {
  Config { debug: true, port: 80, ..base }
}
"#
    );
}

#[test]
fn fix_rest_only_slice_pattern_wildcard() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let xs = [1, 2, 3]
  let [..] = xs
}
"#
    );
}

#[test]
fn fix_rest_only_slice_pattern_bind() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let xs = [1, 2, 3]
  let [.. as rest] = xs
  let _ = rest
}
"#
    );
}

#[test]
fn fix_rest_only_slice_pattern_under_as_keeps_the_outer_name() {
    assert_fix_snapshot!(
        r#"
fn count(xs: Slice<int>) -> int {
  match xs {
    [..] as whole => whole.length(),
  }
}

fn main() {
  let _ = count([1, 2])
}
"#
    );
}

#[test]
fn fix_rest_only_slice_pattern_skips_rest_capture_under_as() {
    assert_no_fix!(
        r#"
fn count(xs: Slice<int>) -> int {
  match xs {
    [.. as rest] as whole => rest.length() + whole.length(),
  }
}

fn main() {
  let _ = count([1, 2])
}
"#
    );
}

#[test]
fn fix_rest_only_slice_pattern_skips_uppercase_name() {
    let lints = lint(
        r#"
fn count(xs: Slice<int>) -> int {
  match xs {
    [.. as LIMIT] => LIMIT.length(),
  }
}

fn main() {
  let _ = count([1, 2])
}
"#,
    );
    let rest_only = lints
        .iter()
        .find(|lint| lint.code_str() == Some("lint.rest_only_pattern"))
        .expect("rest_only_pattern lint");
    assert!(rest_only.suggested_fix().is_none());
}

#[test]
fn fix_rest_only_slice_pattern_under_as_skips_uppercase_name() {
    let lints = lint(
        r#"
fn count(xs: Slice<int>) -> int {
  match xs {
    [..] as Whole => Whole.length(),
  }
}

fn main() {
  let _ = count([1, 2])
}
"#,
    );
    let rest_only = lints
        .iter()
        .find(|lint| lint.code_str() == Some("lint.rest_only_pattern"))
        .expect("rest_only_pattern lint");
    assert!(rest_only.suggested_fix().is_none());
}

#[test]
fn fix_unnecessary_bool_positive() {
    assert_fix_snapshot!(
        r#"
pub fn f(c: bool) -> bool {
  if c { true } else { false }
}
"#
    );
}

#[test]
fn fix_unnecessary_bool_negated() {
    assert_fix_snapshot!(
        r#"
pub fn f(c: bool) -> bool {
  if c { false } else { true }
}
"#
    );
}

#[test]
fn fix_unnecessary_bool_negates_comparison() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: int, b: int) -> bool {
  if a == b { false } else { true }
}
"#
    );
}

#[test]
fn fix_unnecessary_bool_parenthesizes_loose_condition() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: int, b: int) -> bool {
  if a > b { true } else { false }
}
"#
    );
}

#[test]
fn unnecessary_bool_newtype_condition_no_warning() {
    assert_no_lint_warnings!(
        r#"
pub struct Flag(bool)

pub fn f(flag: Flag) -> bool {
  if flag { true } else { false }
}
"#
    );
}

#[test]
fn unnecessary_bool_bool_newtype_result_no_warning() {
    assert_no_lint_warnings!(
        r#"
pub struct Flag(bool)

pub fn f(c: bool) -> Flag {
  if c { true } else { false }
}
"#
    );
}

#[test]
fn redundant_pattern_matching_bool_newtype_result_no_warning() {
    assert_no_lint_warnings!(
        r#"
pub struct Flag(bool)

pub fn f(o: Option<int>) -> Flag {
  match o { Some(_) => true, None => false }
}
"#
    );
}

#[test]
fn unnecessary_match_interface_adaptation_no_warning() {
    assert_no_lint_warnings!(
        r#"
pub interface Face { fn tag() -> int }
pub struct Impl {}
impl Impl { fn tag(self) -> int { 1 } }

pub fn f(o: Option<Impl>) -> Option<Face> {
  match o { Some(x) => Some(x), None => None }
}
"#
    );
}

#[test]
fn fix_redundant_pattern_matching_is_some() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> bool {
  match o { Some(_) => true, None => false }
}
"#
    );
}

#[test]
fn fix_redundant_pattern_matching_is_err() {
    assert_fix_snapshot!(
        r#"
pub fn f(r: Result<int, string>) -> bool {
  match r { Ok(_) => false, Err(_) => true }
}
"#
    );
}

#[test]
fn fix_unnecessary_match_option() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> Option<int> {
  match o { Some(x) => Some(x), None => None }
}
"#
    );
}

#[test]
fn fix_unnecessary_match_multiline() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> Option<int> {
  match o {
    Some(x) => Some(x),
    None => None,
  }
}
"#
    );
}

#[test]
fn fix_unnecessary_match_result() {
    assert_fix_snapshot!(
        r#"
pub fn f(r: Result<int, string>) -> Result<int, string> {
  match r { Ok(x) => Ok(x), Err(e) => Err(e) }
}
"#
    );
}

#[test]
fn fix_redundant_closure() {
    assert_fix_snapshot!(
        r#"
pub fn apply(xs: Slice<int>) -> Slice<int> {
  xs.map(|x| double(x))
}

fn double(n: int) -> int { n * 2 }
"#
    );
}

#[test]
fn redundant_closure_with_return_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn apply(xs: Slice<int>) -> Slice<int> {
  xs.map(|x| -> int { double(x) })
}

fn double(n: int) -> int { n * 2 }
"#
    );
}

#[test]
fn fix_redundant_closure_call() {
    assert_fix_snapshot!(
        r#"
pub fn f() -> int {
  (|| compute())()
}

fn compute() -> int { 42 }
"#
    );
}

#[test]
fn fix_redundant_closure_call_single_item_block() {
    assert_fix_snapshot!(
        r#"
pub fn f() -> int {
  (|| { compute() })()
}

fn compute() -> int { 42 }
"#
    );
}

#[test]
fn fix_redundant_closure_call_multiline_block() {
    assert_fix_snapshot!(
        r#"
pub fn f() -> int {
  (|| {
    compute()
  })()
}

fn compute() -> int { 42 }
"#
    );
}

#[test]
fn redundant_closure_call_multi_statement_block_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f() -> int {
  (|| {
    let a = 1
    a + 1
  })()
}
"#
    );
}

#[test]
fn redundant_closure_call_with_return_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f() -> int {
  (|| -> int { compute() })()
}

fn compute() -> int { 42 }
"#
    );
}

#[test]
fn fix_double_comparison() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: int, b: int) -> bool {
  a < b || a == b
}
"#
    );
}

#[test]
fn fix_unnecessary_min_or_max() {
    assert_fix_snapshot!(
        r#"
pub fn f(x: int) -> int {
  min(x, x)
}
"#
    );
}

#[test]
fn fix_redundant_fstring_conversion() {
    assert_fix_snapshot!(
        r#"
import "go:strconv"

pub fn f(x: int) -> string {
  f"n={strconv.Itoa(x)}"
}
"#
    );
}

#[test]
fn manual_contains_with_param_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(xs: Slice<int>, v: int) -> bool {
  xs.any(|x: int| x == v)
}
"#
    );
}

#[test]
fn manual_option_zip_with_param_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(a: Option<int>, b: Option<string>) -> Option<(int, string)> {
  a.and_then(|x: int| b.map(|y| (x, y)))
}
"#
    );
}

#[test]
fn redundant_closure_with_param_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(o: Option<int>) -> Option<int> {
  o.and_then(|x: int| Some(x))
}
"#
    );
}

#[test]
fn and_then_instead_of_map_with_param_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn g(o: Option<int>) -> Option<int> {
  o.and_then(|x: int| Some(x + 1))
}
"#
    );
}

#[test]
fn fix_manual_contains() {
    assert_fix_snapshot!(
        r#"
pub fn f(xs: Slice<int>, v: int) -> bool {
  xs.any(|x| x == v)
}
"#
    );
}

#[test]
fn fix_manual_find() {
    assert_fix_snapshot!(
        r#"
pub fn f(xs: Slice<int>) -> Option<int> {
  xs.filter(|x| x > 0).get(0)
}
"#
    );
}

#[test]
fn manual_option_zip_result_adaptation_no_warning() {
    assert_no_lint_warnings!(
        r#"
pub interface Face { fn tag() -> int }
pub struct Impl {}
impl Impl { fn tag(self) -> int { 1 } }

pub fn f(a: Option<Impl>, b: Option<Impl>) -> Option<(Face, Face)> {
  a.and_then(|x| b.map(|y| (x, y)))
}
"#
    );
}

#[test]
fn fix_manual_option_zip() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: Option<int>, b: Option<string>) -> Option<(int, string)> {
  a.and_then(|x| b.map(|y| (x, y)))
}
"#
    );
}

#[test]
fn and_then_instead_of_map_with_return_annotation_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(o: Option<int>) -> Option<int> {
  o.and_then(|x| -> Option<int> { Some(x + 1) })
}
"#
    );
}

#[test]
fn fix_and_then_instead_of_map() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> Option<int> {
  o.and_then(|x| Some(x + 1))
}
"#
    );
}

#[test]
fn fix_unnecessary_map_on_constructor() {
    assert_fix_snapshot!(
        r#"
pub fn f(x: int) -> Option<int> {
  Some(x).map(triple)
}

fn triple(n: int) -> int { n * 3 }
"#
    );
}

#[test]
fn fix_unnecessary_map_on_constructor_non_nilable_field() {
    assert_fix_snapshot!(
        r#"
struct A { field: int }

pub fn f(a: A) -> Option<int> {
  Some(a.field).map(triple)
}

fn triple(n: int) -> int { n * 3 }
"#
    );
}

#[test]
fn unnecessary_map_on_constructor_lambda_mapper_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(x: int) -> Option<int> {
  Some(x).map(|y| y + 1)
}
"#
    );
}

#[test]
fn fix_let_and_return() {
    assert_fix_snapshot!(
        r#"
pub fn f() -> int {
  let x = compute()
  x
}

fn compute() -> int { 42 }
"#
    );
}

#[test]
fn fix_unnecessary_lazy_evaluations() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> int {
  o.unwrap_or_else(|| 5)
}
"#
    );
}

#[test]
fn fix_redundant_guards() {
    assert_fix_snapshot!(
        r#"
pub fn f(o: Option<int>) -> int {
  match o {
    Some(x) if x == 5 => 1,
    _ => 0,
  }
}
"#
    );
}

#[test]
fn fix_unnecessary_bool_float_ordering_negates_with_not() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: float64, b: float64) -> bool {
  if a < b { false } else { true }
}
"#
    );
}

#[test]
fn fix_unnecessary_bool_parenthesizes_pipeline_condition() {
    assert_fix_snapshot!(
        r#"
pub fn f(x: int) -> bool {
  if x |> pred { false } else { true }
}

fn pred(n: int) -> bool { n > 0 }
"#
    );
}

#[test]
fn fix_redundant_pattern_matching_parenthesizes_pipeline_subject() {
    assert_fix_snapshot!(
        r#"
pub fn f(x: int) -> bool {
  match x |> maybe { Some(_) => true, None => false }
}

fn maybe(n: int) -> Option<int> { Some(n) }
"#
    );
}

#[test]
fn redundant_closure_call_spread_placeholder_pipeline_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f() -> int {
  (|| { [1, 2] |> total(_...) })().unwrap_or(0)
}

fn total(items: VarArgs<int>) -> Option<int> { Some(items.length()) }
"#
    );
}

#[test]
fn fix_expression_only_fstring_parenthesizes_spread_placeholder_pipeline() {
    assert_fix_snapshot!(
        r#"
pub fn f() -> string {
  f"{["a", "b"] |> concat(_...)}"
}

fn concat(parts: VarArgs<string>) -> string { "" }
"#
    );
}

#[test]
fn fix_expression_only_fstring_parenthesizes_pipeline() {
    assert_fix_snapshot!(
        r#"
pub fn f(x: int) -> string {
  f"{x |> label}"
}

fn label(n: int) -> string { "n" }
"#
    );
}

#[test]
fn fix_redundant_guards_bare_binding() {
    assert_fix_snapshot!(
        r#"
pub fn f(n: int) -> int {
  match n {
    x if x == 5 => 1,
    _ => 0,
  }
}
"#
    );
}

#[test]
fn fix_duplicate_match_arms() {
    assert_fix_snapshot!(
        r#"
pub fn f(n: int) -> string {
  match n {
    1 => "a",
    2 => "b",
    3 => "a",
    _ => "z",
  }
}
"#
    );
}

#[test]
fn fix_equatable_if_let() {
    assert_fix_snapshot!(
        r#"
enum Sig { A, B }

pub fn f(s: Sig) -> int {
  if let Sig.A = s { 1 } else { 0 }
}
"#
    );
}

#[test]
fn fix_collapsible_else_if() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: int) -> int {
  if a > 0 { 1 } else { if a < 0 { 2 } else { 3 } }
}
"#
    );
}

#[test]
fn fix_collapsible_if() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: bool, b: bool) -> int {
  if a { if b { 1 } }
  0
}
"#
    );
}

#[test]
fn fix_collapsible_if_parenthesizes_or_operand() {
    assert_fix_snapshot!(
        r#"
pub fn f(a: bool, b: bool, c: bool) -> int {
  if a || b { if c { 1 } }
  0
}
"#
    );
}

#[test]
fn fix_replaceable_with_autofill() {
    assert_fix_snapshot!(
        r#"
struct Cfg { a: int, b: int, c: int, d: int }

pub fn f() -> Cfg {
  Cfg { a: 5, b: 0, c: 0, d: 0 }
}
"#
    );
}

#[test]
fn fix_redundant_else() {
    assert_fix_snapshot!(
        r#"
fn log(n: int) {}

pub fn f(x: int) {
  if x > 0 {
    return
  } else {
    let y = x + 1
    log(y)
  }
  log(x)
}
"#
    );
}

#[test]
fn fix_redundant_else_single_line() {
    assert_fix_snapshot!(
        r#"
fn log(n: int) {}

pub fn f(x: int) {
  if x > 0 { return } else { log(x) }
  log(0)
}
"#
    );
}

#[test]
fn fix_redundant_else_nested_body() {
    assert_fix_snapshot!(
        r#"
fn log(n: int) {}

pub fn f(x: int) {
  if x > 0 {
    return
  } else {
    if x < -5 {
      log(1)
    }
    log(2)
  }
  log(3)
}
"#
    );
}

#[test]
fn fix_collapsible_if_parenthesizes_pipeline_operand() {
    assert_fix_snapshot!(
        r#"
fn is_even(n: int) -> bool { n % 2 == 0 }
fn work() {}

pub fn f(x: int, b: bool) {
  if x |> is_even { if b { work() } }
}
"#
    );
}

#[test]
fn fix_collapsible_if_keeps_comparison_unparenthesized() {
    assert_fix_snapshot!(
        r#"
fn work() {}

pub fn f(x: int, y: int) {
  if x > 0 { if y > 0 { work() } }
}
"#
    );
}

#[test]
fn collapsible_if_with_dropped_comment_has_no_fix() {
    assert_no_fix!(
        r#"
fn work() {}
fn other() {}

pub fn f(a: bool, b: bool) {
  if a {
    // keep me
    if b { work() }
  }
  other()
}
"#
    );
}

#[test]
fn collapsible_if_dropping_one_of_two_equal_comments_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(a: bool, b: bool) -> int {
  if a {
    // keep me
    if b {
      // keep me
      return 1
    }
  }
  0
}
"#
    );
}

#[test]
fn let_and_return_with_comment_text_in_string_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f() -> string {
  let x = "// keep me" // keep me
  x
}
"#
    );
}

#[test]
fn let_and_return_after_multiline_format_string_with_comment_has_no_fix() {
    assert_no_fix!(
        r#"
pub fn f(n: int) -> int {
  let _ = f"hello {n}
world"; let x = 1 // keep me
  x
}
"#
    );
}

#[test]
fn fix_redundant_fstring_conversion_in_multiline_format_string_with_slashes() {
    assert_fix_snapshot!(
        r#"
import "go:strconv"

pub fn f(x: int) -> string {
  f"prefix
// {strconv.Itoa(x)}"
}
"#
    );
}

#[test]
fn redundant_else_leaking_binding_has_no_fix() {
    assert_no_fix!(
        r#"
fn log(n: int) {}

pub fn f(cond: bool) -> int {
  let y = 0
  if cond { return 9 } else { let y = 1; log(y) }
  y
}
"#
    );
}

#[test]
fn fix_redundant_else_lifts_binding_used_only_inside() {
    assert_fix_snapshot!(
        r#"
fn log(n: int) {}

pub fn f(cond: bool) {
  if cond { return } else { let y = 1; log(y) }
  log(0)
}
"#
    );
}

#[test]
fn fix_collapsible_match() {
    assert_fix_snapshot!(
        r#"
enum Inner { Ok(int), Bad }
enum Outer { Some(Inner), None }

pub fn f(o: Outer) -> int {
  match o {
    Outer.Some(x) => match x {
      Inner.Ok(y) => y,
      _ => 0,
    },
    _ => 0,
  }
}
"#
    );
}

#[test]
fn fix_collapsible_match_if_let_inner() {
    assert_fix_snapshot!(
        r#"
enum Inner { Ok(int), Bad }
enum Outer { Some(Inner), None }

pub fn f(o: Outer) -> int {
  match o {
    Outer.Some(x) => if let Inner.Ok(y) = x { y } else { 0 },
    _ => 0,
  }
}
"#
    );
}

#[test]
fn collapsible_match_if_let_outer_has_no_fix() {
    assert_no_fix!(
        r#"
enum Inner { Ok(int), Bad }
enum Outer { Some(Inner), None }

pub fn f(o: Outer) -> int {
  if let Outer.Some(x) = o { match x { Inner.Ok(y) => y, _ => 0 } } else { 0 }
}
"#
    );
}

#[test]
fn fix_manual_extend() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let b = [1, 2, 3]
  let mut out = Slice.new<int>()
  for x in b {
    out = out.append(x)
  }
  let _ = out
}
"#
    );
}

#[test]
fn manual_extend_with_comment_has_no_fix() {
    assert_no_fix!(
        r#"
fn main() {
  let b = [1, 2, 3]
  let mut out = Slice.new<int>()
  for x in b {
    // keep every element
    out = out.append(x)
  }
  let _ = out
}
"#
    );
}

#[test]
fn fix_unnecessary_continue() {
    assert_fix_snapshot!(
        r#"
fn main() {
  for i in 0..10 {
    let _ = i
    continue
  }
}
"#
    );
}

#[test]
fn unnecessary_continue_with_comment_has_no_fix() {
    assert_no_fix!(
        r#"
fn main() {
  for i in 0..10 {
    let _ = i
    continue // trailing note
  }
}
"#
    );
}

#[test]
fn fix_redundant_trim_guard_prefix() {
    assert_fix_snapshot!(
        r#"
import "go:strings"

fn main() {
  let mut out = "www.example.com"
  if strings.HasPrefix(out, "www.") {
    out = strings.TrimPrefix(out, "www.")
  }
  let _ = out
}
"#
    );
}

#[test]
fn fix_redundant_trim_guard_suffix_on_one_line() {
    assert_fix_snapshot!(
        r#"
import "go:strings"

fn main() {
  let mut out = "example.com/"
  if strings.HasSuffix(out, "/") { out = strings.TrimSuffix(out, "/") }
  let _ = out
}
"#
    );
}

#[test]
fn fix_redundant_import_alias() {
    assert_fix_snapshot!(
        r#"
import fmt "go:fmt"

fn main() {
  fmt.Println("hi")
}
"#
    );
}

#[test]
fn fix_unnecessary_update_with_trailing_comma() {
    assert_fix_snapshot!(
        r#"
struct Config { debug: bool, port: int }

fn read(c: Config) -> int { if c.debug { c.port } else { 0 } }

fn rebuild(base: Config) -> Config {
  Config { debug: true, port: 80, ..base, }
}
"#
    );
}

#[test]
fn fix_redundant_rebinding_sharing_a_line() {
    assert_fix_snapshot!(
        r#"
fn main() {
  let a = 5; let a = a; let _ = a
}
"#
    );
}
