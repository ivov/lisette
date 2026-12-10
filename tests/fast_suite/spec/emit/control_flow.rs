use crate::assert_emit_snapshot;

#[test]
fn if_without_else() {
    let input = r#"
fn test(x: int) {
  if x > 10 {
    let y = 1;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_with_else() {
    let input = r#"
fn test(x: int) {
  if x > 10 {
    let y = 1;
  } else {
    let y = 2;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_returning_value() {
    let input = r#"
fn test(x: int) -> int {
  if x > 10 { 20 } else { 5 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_with_else_if() {
    let input = r#"
fn test(x: int) -> int {
  if x > 10 {
    100
  } else if x > 5 {
    50
  } else {
    10
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_nested_expression() {
    let input = r#"
fn test(x: int, y: int) -> int {
  if x > 0 {
    if y > 0 {
      100
    } else {
      50
    }
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_expression_in_let() {
    let input = r#"
fn test(x: int) -> int {
  let result = if x > 0 { x * 2 } else { 0 };
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_statement() {
    let input = r#"
fn test(opt: Option<int>) {
  if let Some(x) = opt {
    let y = x + 1;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_with_else() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  if let Some(x) = opt {
    x * 2
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_in_let_binding() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let result = if let Some(x) = opt { x } else { 0 };
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_else_if_let() {
    let input = r#"
fn test(a: Option<int>, b: Option<int>) -> int {
  if let Some(x) = a {
    x
  } else if let Some(y) = b {
    y
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_irrefutable_with_else() {
    let input = r#"
fn test(x: int) -> int {
  if let y = x {
    y * 2
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_enum() {
    let input = r#"
enum Color { Red, Green, Blue }

fn test(color: Color) -> int {
  match color {
    Red => 1,
    Green => 2,
    Blue => 3,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_deref_enum() {
    let input = r#"
enum Color { Red, Green, Blue }

fn test(c: Ref<Color>) -> int {
  match c.* {
    Red => 1,
    Green => 2,
    Blue => 3,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_with_wildcard() {
    let input = r#"
enum Color { Red, Green, Blue }

fn test(color: Color) -> int {
  match color {
    Red => 1,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_statement_drops_an_empty_wildcard_default() {
    let input = r#"
import "go:fmt"

enum Color { Red, Green, Blue }

fn describe(color: Color) {
  match color {
    Red => fmt.Println("red"),
    Green => fmt.Println("green"),
    _ => (),
  }
}

fn command(name: string) {
  match name {
    "up" => fmt.Println("starting"),
    "down" => fmt.Println("stopping"),
    _ => {},
  }
}

fn fallback(name: string) {
  match name {
    "up" => fmt.Println("starting"),
    "down" => fmt.Println("stopping"),
    _ => fmt.Println("unknown"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_with_enum_data() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  match opt {
    Some(x) => x,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_bool() {
    let input = r#"
fn test(flag: bool) -> int {
  match flag {
    true => 1,
    false => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_rune() {
    let input = r#"
fn test(c: rune) -> int {
  match c {
    'a' => 1,
    'b' => 2,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_with_break() {
    let input = r#"
fn test() {
  loop {
    break;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_break_value_in_let() {
    let input = r#"
fn test() -> int {
  let x = loop {
    if true {
      break 42
    }
  };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_break_value_nested() {
    let input = r#"
fn test() -> int {
  let x = loop {
    let inner = loop {
      break 10
    };
    break inner + 1
  };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_break_value_stmt_nested_in_expr() {
    let input = r#"
fn test() -> int {
  let x = loop {
    loop { break 42 }
    break 0
  };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_break_value_nested_in_expr_loop() {
    let input = r#"
fn test() -> int {
  let x = loop {
    while true { break }
    break 0
  };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_value_in_match_as_expression_in_loop() {
    let input = r#"
fn test() -> int {
  let mut n = 0;
  loop {
    n = match n {
      5 => break n,
      _ => n + 1,
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn continue_in_if_expression() {
    let input = r#"
fn test() -> int {
  let mut sum = 0;
  for i in [1, 2, 3, 4, 5] {
    let v = if i % 2 == 0 {
      continue
    } else {
      i
    };
    sum += v;
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_in_match_as_expression_no_value() {
    let input = r#"
fn test() {
  let mut i = 0;
  while i < 100 {
    let v = match i >= 5 {
      true => break,
      false => i,
    };
    let _ = v;
    i += 1;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_loop() {
    let input = r#"
fn test(x: int) {
  let mut count = x;
  while count > 0 {
    count = count - 1;
  };
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_basic() {
    let input = r#"
fn test(opt: Option<int>) {
  let mut current = opt;
  while let Some(x) = current {
    current = None;
    let _ = x;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_with_break() {
    let input = r#"
fn test(opt: Option<int>) {
  let mut current = opt;
  while let Some(x) = current {
    if x > 100 {
      break;
    }
    current = None;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_tuple_pattern() {
    let input = r#"
fn test(opt: Option<(int, int)>) {
  let mut current = opt;
  while let Some((a, b)) = current {
    current = None;
    let _ = a + b;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_result_pattern() {
    let input = r#"
fn test(res: Result<int, string>) {
  let mut current = res;
  while let Ok(value) = current {
    current = Err("done");
    let _ = value;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  let mut sum = 0;
  for item in items {
    sum = sum + item;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_with_continue() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  let mut sum = 0;
  for item in items {
    if item < 0 {
      continue;
    };
    sum = sum + item;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_loops() {
    let input = r#"
fn test(matrix: Slice<Slice<int>>) -> int {
  let mut count = 0;
  for row in matrix {
    for item in row {
      count = count + 1;
    };
  };
  count
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_with_wildcard() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  let mut count = 0;
  for _ in items {
    count = count + 1;
  };
  count
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_struct_pattern() {
    let input = r#"
struct Point { x: int, y: int }

fn test(points: Slice<Point>) -> int {
  let mut sum = 0;
  for Point { x, y } in points {
    sum = sum + x + y;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_tuple_pattern_map() {
    let input = r#"
fn test(m: Map<string, int>) -> int {
  let mut sum = 0;
  for (_, value) in m {
    sum = sum + value;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_tuple_pattern_map_discard_value() {
    let input = r#"
fn test(m: Map<string, int>) -> Slice<string> {
  let mut keys: Slice<string> = []
  for (key, _) in m {
    keys = keys.append(key)
  }
  keys
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_iter_seq_single_value() {
    let input = r#"
import "go:maps"
import "go:fmt"

fn main() {
  let m = Map.from([("a", 1)])
  for k in maps.Keys(m) {
    fmt.Println(k)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_iter_seq2_key_value() {
    let input = r#"
import "go:maps"
import "go:fmt"

fn main() {
  let m = Map.from([("a", 1)])
  for (k, v) in maps.All(m) {
    fmt.Println(f"{k}={v}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_iter_seq_compound_pattern() {
    let input = r#"
import "go:slices"
import "go:fmt"

struct Point {
  x: int,
  y: int,
}

fn main() {
  let points = [Point { x: 1, y: 2 }]
  for Point { x, y } in slices.Values(points) {
    fmt.Println(f"{x},{y}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_iter_seq_break() {
    let input = r#"
import "go:slices"
import "go:fmt"

fn main() {
  for n in slices.Values([1, 2, 3]) {
    if n > 1 {
      break
    }
    fmt.Println(f"{n}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_strings_split_seq() {
    let input = r#"
import "go:strings"
import "go:fmt"

fn main() {
  for part in strings.SplitSeq("a,b,c", ",") {
    fmt.Println(part)
  }
  for part in strings.SplitAfterSeq("a,b,c", ",") {
    fmt.Println(part)
  }
  for part in strings.FieldsSeq("a b c") {
    fmt.Println(part)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_map_both_wildcards() {
    let input = r#"
fn test(m: Map<string, int>) -> int {
  let mut count = 0;
  for (_, _) in m {
    count += 1;
  };
  count
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_enumerate() {
    let input = r#"
fn test(items: Slice<string>) {
  for (i, item) in items.enumerate() {
    let _ = i;
    let _ = item;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_enumerate_wildcard_index() {
    let input = r#"
fn test(items: Slice<string>) {
  for (_, item) in items.enumerate() {
    let _ = item;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_enumerate_both_wildcards() {
    let input = r#"
fn test(items: Slice<int>) {
  for _ in items.enumerate() {
    let x = 1;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_tuple_pattern_slice() {
    let input = r#"
import "go:fmt"

fn test(pairs: Slice<(int, string)>) {
  for (a, b) in pairs {
    fmt.Println(a, b)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_exclusive() {
    let input = r#"
fn test() -> int {
  let mut sum = 0;
  for i in 0..5 {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_exclusive_to_rune_literal() {
    let input = r#"
fn test() -> int {
  let mut sum = 0;
  for i in 0..'\\' {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_with_rune_constant_bounds() {
    let input = r#"
fn get_end() -> int { 100 }

fn test() -> int {
  let mut sum = 0;
  for i in min(1, '\\')..100 {
    sum = sum + i;
  };
  for i in 1..min(100, '\\') {
    sum = sum + i;
  };
  for i in 0..=min(100, '\\') {
    sum = sum + i;
  };
  for i in min(1, '\\')..get_end() {
    sum = sum + i;
  };
  for i in 1..-'\\' {
    sum = sum + i;
  };
  for i in -min(1, '\\')..get_end() {
    sum = sum + i;
  };
  for i in min(1, '\\').. {
    if i > 100 {
      break;
    }
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_with_rune_constant_bound_next_to_propagation() {
    let input = r#"
fn get_end() -> Option<int> { Some(100) }

fn test() -> Option<int> {
  let mut sum = 0;
  let r = min(1, '\\')..get_end()?;
  for i in r {
    sum = sum + i;
  };
  let r2 = -min(1, '\\')..get_end()?;
  for i in r2 {
    sum = sum + i;
  };
  for i in 0..(min(1, '\\') + get_end()?) {
    sum = sum + i;
  };
  for i in 0..max(min(1, '\\'), get_end()?) {
    sum = sum + i;
  };
  Some(sum)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_inclusive() {
    let input = r#"
fn test() -> int {
  let mut sum = 0;
  for i in 0..=5 {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_from() {
    let input = r#"
fn test() -> int {
  let mut sum = 0;
  for i in 0.. {
    if i >= 5 {
      break;
    }
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_with_expressions() {
    let input = r#"
fn test(start: int, end: int) -> int {
  let mut sum = 0;
  for i in start..end {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_with_call() {
    let input = r#"
fn get_end() -> int { 5 }

fn test() -> int {
  let mut sum = 0;
  for i in 0..get_end() {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_from_zero_reads_a_call_bound_in_the_header() {
    let input = r#"
struct Node { children: Slice<int> }

impl Node {
  fn child_count(self) -> int { self.children.length() }
}

fn from_zero(node: Node) -> int {
  let mut sum = 0
  for i in 0..node.child_count() {
    sum += i
  }
  sum
}

fn from_one(node: Node) -> int {
  let mut sum = 0
  for i in 1..node.child_count() {
    sum += i
  }
  sum
}

fn inclusive(node: Node) -> int {
  let mut sum = 0
  for i in 0..=node.child_count() {
    sum += i
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_start_frozen_before_call_bound() {
    let input = r#"
fn test() -> int {
  let mut n = 1
  let consume = || -> int { n = 5; 4 }
  let mut sum = 0
  for i in n..consume() {
    sum += i
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_from_call() {
    let input = r#"
fn get_range() -> Range<int> { 0..5 }

fn test() -> int {
  let mut sum = 0;
  for i in get_range() {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_stored_range_exclusive() {
    let input = r#"
fn test() -> int {
  let r = 0..5;
  let mut sum = 0;
  for i in r {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_stored_range_inclusive() {
    let input = r#"
fn test() -> int {
  let r = 0..=5;
  let mut sum = 0;
  for i in r {
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_stored_range_from() {
    let input = r#"
fn test() -> int {
  let r = 0..;
  let mut sum = 0;
  for i in r {
    if i >= 5 {
      break;
    }
    sum = sum + i;
  };
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_wildcard() {
    let input = r#"
fn do_work() {}

fn test() {
  for _ in 0..3 {
    do_work();
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_with_unread_binding_drops_the_clause() {
    let input = r#"
fn do_work() {}

fn test() {
  for i in 0..3 {
    do_work();
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_nonzero_start_keeps_the_counted_form() {
    let input = r#"
fn test(from: int) -> int {
  let mut sum = 0
  for i in 1..5 {
    sum = sum + i
  }
  for j in from..5 {
    sum = sum + j
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_stored_range_mutation_captured() {
    let input = r#"
fn main() {
  let mut r = 0..3
  let mut n = 0
  for i in r {
    n += 1
    r = 0..0
    let _ = i
  }
  let _ = n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_stored_range_behind_reference_copies_pointee() {
    let input = r#"
fn main() {
  let mut x = 0..3
  let mut r = &x
  let mut n = 0
  for i in r {
    n += i
    r.end = 10
  }
  if n != 3 { panic("wrong") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_inline_range_end_mutation_is_read_once() {
    let input = r#"
fn main() {
  let mut n = 3
  let mut iters = 0
  for i in 0..n {
    iters += 1
    n = 0
    let _ = i
  }
  let _ = iters
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn early_return() {
    let input = r#"
fn test(x: int) -> int {
  if x < 0 {
    return 0;
  }
  x * 2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn multiple_return_points() {
    let input = r#"
fn test(x: int) -> int {
  if x < 0 {
    return 0;
  }
  if x > 100 {
    return 100;
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_tuple_simple() {
    let input = r#"
fn test() -> int {
  let pair = (1, 2);
  match pair {
    (0, 0) => 0,
    (1, 2) => 3,
    (x, y) => x + y,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_tuple_with_wildcard() {
    let input = r#"
fn test() -> int {
  let triple = (1, 2, 3);
  match triple {
    (1, _, _) => 1,
    (_, 2, _) => 2,
    (_, _, 3) => 3,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_tuple_nested() {
    let input = r#"
fn test() -> int {
  let nested = ((1, 2), 3);
  match nested {
    ((1, 2), 3) => 6,
    ((x, y), z) => x + y + z,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn boolean_branch_assign_collapses_to_condition() {
    let input = r#"
fn test(a: int, b: int) -> bool {
  let direct = if a > 0 { true } else { false }
  let and_arm = if a > 0 { b > 1 } else { false }
  let or_arm = if a > 0 { true } else { b > 1 }
  let negated = if a > 0 { false } else { true }
  direct && and_arm && or_arm && negated
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn float_binding_from_block_keeps_var_declaration() {
    let input = r#"
fn test() -> float64 {
  let scaled: float64 = { 42 }
  scaled
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn boolean_match_assign_collapses_to_condition() {
    let input = r#"
enum Node {
  Number(int),
  Null,
}

fn test(node: Node) -> bool {
  let matched = match node {
    Number(n) => n == 42,
    _ => false,
  }
  matched
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_multiple_with_same_vars() {
    let input = r#"
fn test() -> int {
  let pair = (10, 20);
  let first = match pair {
    (a, b) => a + b,
  };

  let nested = ((1, 2), (3, 4));
  let second = match nested {
    ((a, b), (c, d)) => a + b + c + d,
  };

  first + second
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_return_explicit() {
    let input = r#"
fn test() -> () {
  let x = 42;
  return ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_return_implicit() {
    let input = r#"
fn test() -> () {
  let x = 42;
  ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_return_early() {
    let input = r#"
fn test(flag: bool) -> () {
  if flag {
    return ()
  }
  let x = 10;
  ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_struct_destructure() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> int {
  let p = Point { x: 10, y: 20 };
  let Point { x, y } = p;
  x + y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_struct_destructure_partial() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> int {
  let p = Point { x: 10, y: 20 };
  let Point { x, .. } = p;
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_slice_pattern_empty() {
    let input = r#"
fn test(items: Slice<int>) -> string {
  match items {
    [] => "empty",
    _ => "not empty",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_slice_pattern_fixed_length() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  match items {
    [a, b, c] => a + b + c,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_slice_pattern_with_rest() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  match items {
    [] => 0,
    [first, .. as rest] => first,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_slice_pattern_rest_binding() {
    let input = r#"
fn len(items: Slice<int>) -> int {
  match items {
    [] => 0,
    [first, .. as rest] => 1 + len(rest),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_slice_pattern_discard_rest() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  match items {
    [] => 0,
    [first, ..] => first,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_struct_pattern() {
    let input = r#"
struct Point { x: int, y: int }

fn test(p: Point) -> int {
  match p {
    Point { x: 0, y: 0 } => 0,
    Point { x, y } => x + y,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_struct_pattern_with_binding() {
    let input = r#"
struct Point { x: int, y: int }

fn test(p: Point) -> int {
  match p {
    Point { x: a, y: b } => a * b,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_struct_rest_catchall() {
    let input = r#"
struct Point { x: int, y: int }

fn test(p: Point) -> int {
  match p {
    Point { .. } => 1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_call_subject_catchall() {
    let input = r#"
struct Point { x: int, y: int }

fn make_point() -> Point {
  Point { x: 1, y: 2 }
}

fn test() -> int {
  match make_point() {
    Point { .. } => 1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn indexed_access_assignment() {
    let input = r#"
fn test() -> int {
  let mut xs = [1, 2, 3];
  xs[0] = 100;
  xs[0]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn field_access_assignment() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> int {
  let mut p = Point { x: 1, y: 2 };
  p.x = 100;
  p.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_with_block_value() {
    let input = r#"
fn test() -> int {
  let x = {
    let a = 10;
    let b = 20;
    a + b
  };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_with_select_expression() {
    let input = r#"
fn test() -> int {
  let ch = Channel.new<int>();
  let result = select {
    let Some(v) = ch.receive() => v,
    _ => 0,
  };
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_wildcard_pattern() {
    let input = r#"
fn compute() -> int { 42 }

fn test() {
  let _ = compute();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_variant_with_multiple_fields_pattern() {
    let input = r#"
enum Pair<A, B> { Both(A, B), Neither }

fn test(p: Pair<int, string>) -> int {
  match p {
    Both(n, s) => n,
    Neither => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_basic() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let Some(x) = opt else { return 0; };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_with_break() {
    let input = r#"
fn test(opt: Option<int>) {
  loop {
    let Some(x) = opt else { break; };
    let _ = x;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_with_continue() {
    let input = r#"
fn test(items: Slice<Option<int>>) {
  for item in items {
    let Some(x) = item else { continue; };
    let _ = x;
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_result_pattern() {
    let input = r#"
fn test(res: Result<int, string>) -> int {
  let Ok(value) = res else { return -1; };
  value
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_irrefutable_pattern() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let x = opt else { return 0; };
  let _ = x;
  42
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_struct_pattern() {
    let input = r#"
struct Point { x: int, y: int }

fn test(opt: Option<Point>) -> int {
  let Some(Point { x, y }) = opt else { return 0; };
  x + y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_tuple_pattern() {
    let input = r#"
fn test(opt: Option<(int, int)>) -> int {
  let Some((a, b)) = opt else { return 0; };
  a + b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern() {
    let input = r#"
enum E { A(int), B(int), C }

fn test(e: E) -> int {
  let E.A(x) | E.B(x) = e else { return 0; };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_tuple_or_pattern() {
    let input = r#"
fn test(pair: (Option<int>, Option<int>)) -> int {
  let (Some(x), Some(y)) | (Some(y), Some(x)) = pair else { return 0; };
  x + y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_struct_or_pattern() {
    let input = r#"
struct Point { x: Option<int>, y: Option<int> }

fn test(p: Point) -> int {
  let Point { x: Some(a), y: Some(b) } | Point { x: Some(b), y: Some(a) } = p else { return 0; };
  a + b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_option_direct_call() {
    let input = r#"
fn get_value(s: string) -> Option<int> {
  if s == "ok" { Some(42) } else { None }
}

fn test() -> int {
  let Some(x) = get_value("ok") else { return 0; };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_result_direct_call() {
    let input = r#"
fn parse(s: string) -> Result<int, string> {
  if s == "42" { Ok(42) } else { Err("bad") }
}

fn test() -> int {
  let Ok(x) = parse("42") else { return -1; };
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_shadow_variable() {
    let input = r#"
fn test() -> int {
  let opt: Option<int> = Some(99)
  let Some(opt) = opt else { return 0; };
  opt
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_prefix_binding_discarded() {
    let input = r#"
fn test(opt: Option<int>) -> string {
  match opt {
    Some(_x) => "has value",
    None => "none",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_basic() {
    let input = r#"
fn test(opt: Option<int>) -> string {
  match opt {
    Some(x) if x > 0 => "positive",
    Some(x) if x < 0 => "negative",
    Some(_) => "zero",
    None => "none",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_pins_mutated_subject() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let mut current = opt
  let clear = || -> bool { current = None; true }
  match current {
    Some(x) if clear() => x,
    Some(_) => 1,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_pins_shadowed_mutated_subject() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let current = opt
  let mut current = current
  let clear = || -> bool { current = None; false }
  match current {
    Some(x) if clear() => x,
    Some(y) => y,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn format_string_guard_keeps_the_jump_target() {
    let input = r#"
fn label(n: int) -> Result<string, string> { Ok("x") }

fn test(opt: Option<int>) -> Result<int, string> {
  let mut out = 0
  match opt {
    Some(x) if f"v{label(x)?}" == "vx" => { out = 1 },
    Some(_) => { out = 2 },
    None => { out = 3 },
  }
  Ok(out)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flattened_disjunctive_guard_groups_against_the_pattern_test() {
    let input = r#"
fn test(opt: Option<int>, flag: bool) -> int {
  let mut out = 0
  match opt {
    Some(x) if x > 10 || flag => { out = 1 },
    Some(_) => { out = 2 },
    None => { out = 3 },
  }
  out
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flattened_guard_binding_shadowed_by_the_arm_body_is_dropped() {
    let input = r#"
import "go:fmt"

fn test(opt: Option<int>) {
  match opt {
    Some(x) if x > 0 => { let x = 5; fmt.Println(x) },
    _ => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flattened_guard_binds_only_what_the_arm_body_reads() {
    let input = r#"
import "go:fmt"

fn test(opt: Option<int>) {
  match opt {
    Some(a) if a > 10 => fmt.Println("big"),
    Some(b) if b > 0 => fmt.Print(f"small: {b}\n"),
    Some(c) => fmt.Println(c),
    None => fmt.Println("none"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flattened_guard_calls_read_the_payload_in_place() {
    let input = r#"
import "go:strings"

fn is_admin(name: string) -> bool { name == "root" }

fn test(user: Option<string>) -> string {
  let mut out = "none"
  match user {
    Some(n) if n.starts_with("bot-") => { out = "bot" },
    Some(n) if is_admin(n) => { out = "admin" },
    Some(n) if strings.Contains(n, "@") => { out = "email" },
    Some(_) => { out = "user" },
    None => (),
  }
  out
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn flattened_guard_call_reads_a_copy_of_an_alias_mutated_subject() {
    let input = r#"
fn test() -> string {
  let mut o = Some("bot-a")
  let clear = || -> bool {
    o = None
    true
  }
  let mut out = "none"
  match o {
    Some(n) if clear() => { out = n },
    _ => (),
  }
  out
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn guard_call_keeps_the_loop_for_a_slice_element_binding() {
    let input = r#"
fn test() -> int {
  let mut xs = [1]
  let change = || -> bool {
    xs[0] = 2
    true
  }
  let mut out = 0
  match xs {
    [n] if change() => { out = n },
    _ => (),
  }
  out
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn guard_needing_statement_lowering_keeps_the_jump_target() {
    let input = r#"
fn check(n: int) -> Result<bool, string> { Ok(n > 0) }

fn test(opt: Option<int>) -> Result<int, string> {
  let mut out = 0
  match opt {
    Some(x) if check(x)? => { out = 1 },
    Some(_) => { out = 2 },
    None => { out = 0 },
  }
  Ok(out)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_with_binding() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  match opt {
    Some(n) if n > 100 => n * 2,
    Some(n) if n > 0 => n,
    Some(_) => 0,
    None => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_struct() {
    let input = r#"
struct Point { x: int, y: int }

fn test(p: Point) -> string {
  match p {
    Point { x, y } if x == y => "diagonal",
    Point { x, y } if x > y => "above",
    Point { x, y } => "below",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_mixed() {
    let input = r#"
fn test(opt: Option<int>) -> string {
  match opt {
    Some(x) if x > 0 => "positive",
    Some(_) => "non-positive",
    None => "none",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_tuple() {
    let input = r#"
fn test(pair: (int, int)) -> string {
  match pair {
    (x, y) if x == y => "equal",
    (x, y) if x > y => "greater",
    _ => "less",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_result_call() {
    let input = r#"
fn get_value() -> Result<int, string> { Ok(42) }

fn test() -> int {
  match get_value() {
    Ok(x) if x > 0 => x,
    Ok(_) => 0,
    Err(_) => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_option_call() {
    let input = r#"
fn get_option() -> Option<int> { Some(42) }

fn test() -> int {
  match get_option() {
    Some(x) if x > 0 => x,
    Some(_) => 0,
    None => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_last_tested_result_variant() {
    let input = r#"
fn test(r: Result<int, string>, flag: bool) -> int {
  match r {
    Ok(_) => 1,
    Err(_) if flag => 2,
    Err(_) => 3,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_last_tested_option_variant() {
    let input = r#"
fn test(o: Option<int>, flag: bool) -> int {
  match o {
    Some(_) => 1,
    None if flag => 2,
    None => 3,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_last_tested_enum_variant() {
    let input = r#"
enum Shape { Circle(int), Square(int), Tri(int) }

fn test(s: Shape) -> int {
  match s {
    Circle(r) => r,
    Square(w) => w,
    Tri(h) if h > 10 => h * 2,
    Tri(h) => h,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_last_tested_variant_with_binding() {
    let input = r#"
fn test(r: Result<int, string>) -> string {
  match r {
    Ok(_) => "ok",
    Err(e) if e == "boom" => "boom",
    Err(e) => e,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_the_only_variant() {
    let input = r#"
enum One { Only(int) }

fn test(o: One) -> int {
  match o {
    Only(n) if n > 0 => n,
    Only(n) => -n,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_on_last_tested_variant_in_statement_position() {
    let input = r#"
fn check(n: int) -> Result<bool, string> { Ok(n > 0) }

fn test(o: Option<int>) -> Result<int, string> {
  let mut out = 0
  match o {
    Some(_) => { out = 1 },
    None if check(0)? => { out = 2 },
    None => { out = 3 },
  }
  Ok(out)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_literals() {
    let input = r#"
fn test(x: int) -> string {
  match x {
    1 | 2 | 3 => "small",
    4 | 5 | 6 => "medium",
    _ => "large",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_enum_variants() {
    let input = r#"
enum Color { Red, Green, Blue }

fn test(c: Color) -> string {
  match c {
    Red | Green => "warm",
    Blue => "cool",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_enum_variants_share_a_switch_case() {
    let input = r#"
enum Shape { Circle, Square, Triangle, Line, Point }

fn sides(s: Shape) -> int {
  match s {
    Circle | Point => 0,
    Square | Triangle => 4,
    Line => 1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_label_in_another_arm_stays_an_if_chain() {
    let input = r#"
enum Shape { Circle(int), Square, Triangle, Line }

fn name(s: Shape) -> string {
  match s {
    Circle(0) => "dot",
    Circle(_) | Square => "round",
    Triangle => "pointed",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_constants_with_equal_values_stay_an_if_chain() {
    let input = r#"
const ONE = 1
const ALSO_ONE = 3 - 2

fn pick(x: int) -> int {
  match x {
    ONE | 2 => 10,
    ALSO_ONE | 3 => 20,
    _ => 30,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn constants_with_equal_values_stay_an_if_chain() {
    let input = r#"
const ONE = 1
const ALSO_ONE = 3 - 2

fn pick(x: int) -> int {
  match x {
    ONE => 10,
    ALSO_ONE => 20,
    2 => 25,
    _ => 30,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_float_labels_stay_an_if_chain() {
    let input = r#"
const ONE = 1.0

fn pick(x: float64) -> int {
  match x {
    ONE | 1 => 10,
    2 => 20,
    _ => 30,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_raw_string_constant_stays_an_if_chain() {
    let input = r#"
const RAW = r"\n"

fn pick(s: string) -> int {
  match s {
    RAW | "\\n" => 10,
    "b" => 20,
    _ => 30,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_with_bindings() {
    let input = r#"
enum E { A(int), B(int) }

fn test(e: E) -> int {
  match e {
    A(x) | B(x) => x,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_with_bindings_on_tuple_subject_evaluates_each_element_once() {
    let input = r#"
import "go:fmt"

fn first() -> Option<int> {
  fmt.Println("first")
  None
}

fn second() -> Option<int> {
  fmt.Println("second")
  Some(4)
}

fn pick() -> int {
  match (first(), second()) {
    (Some(x), _) | (_, Some(x)) => x,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_strings() {
    let input = r#"
fn test(s: string) -> int {
  match s {
    "yes" | "y" | "true" => 1,
    "no" | "n" | "false" => 0,
    _ => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_booleans() {
    let input = r#"
fn test(a: bool, b: bool) -> string {
  match (a, b) {
    (true, true) | (false, false) => "same",
    (true, false) | (false, true) => "different",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_no_bindings() {
    let input = r#"
enum Status { Pending, Running, Complete, Failed }

fn test(s: Status) -> string {
  match s {
    Pending | Running => "in progress",
    Complete | Failed => "finished",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_in_if_let() {
    let input = r#"
fn test(x: int) -> string {
  if let 1 | 2 | 3 = x {
    "small"
  } else {
    "large"
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_in_while_let() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  let mut current = opt;
  let mut sum = 0;
  while let Some(1) | Some(2) | Some(3) = current {
    sum = sum + 1;
    current = None;
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_in_while_let_with_bindings() {
    let input = r#"
enum E { A(int), B(int) }

fn test() -> int {
  let mut current: Option<E> = Some(E.A(5));
  let mut sum = 0;
  while let Some(E.A(x)) | Some(E.B(x)) = current {
    sum = sum + x;
    current = None;
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_in_while_let_on_interface_reads_asserted_fields() {
    let input = r#"
interface Shape { fn area() -> int }

struct Sq { side: int }
struct Ci { r: int }

impl Sq { fn area(self) -> int { self.side } }
impl Ci { fn area(self) -> int { self.r } }

fn test(shapes: Slice<Shape>) -> int {
  let mut i = 0;
  while let Sq { side: 1 } | Ci { r: 2 } = shapes[i] {
    i = i + 1;
  }
  i
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_with_or_pattern_bindings() {
    let input = r#"
enum E { A(int), B(int), C(int) }

fn test(e: E) -> int {
  match e {
    C(x) if x > 0 => x * 100,
    A(x) | B(x) | C(x) => x,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_guard_evaluated_once() {
    let input = r#"
enum Res { Ok(int), Err(int) }

fn test(r: Res, threshold: int) -> int {
  match r {
    Ok(x) | Err(x) if x > threshold => 100,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_catchall_any_alternative() {
    let input = r#"
fn test(x: int) -> string {
  match x {
    1 | _ => "matched",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn or_pattern_exhaustive_with_bindings() {
    let input = r#"
enum Shape {
  Circle(int),
  Square(int),
  Triangle(int),
}

fn shape_size(s: Shape) -> int {
  match s {
    Shape.Circle(r) | Shape.Square(r) | Shape.Triangle(r) => r,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_literals_share_a_switch_case() {
    let input = r#"
fn size(n: Option<int>) -> string {
  match n {
    Some(1 | 2) => "small",
    Some(3) => "three",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_in_struct_field_and_slice() {
    let input = r#"
struct Point { x: int, y: int }

fn near(p: Point) -> bool {
  match p {
    Point { x: 0 | 1, .. } => true,
    _ => false,
  }
}

fn head(xs: Slice<int>) -> int {
  match xs {
    [1 | 2, .. as rest] => rest.length(),
    _ => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_with_bindings_and_guard() {
    let input = r#"
enum Event { KeyDown(int), KeyUp(int), Click }

fn key(e: Option<Event>) -> int {
  match e {
    Some(Event.KeyDown(c) | Event.KeyUp(c)) if c > 3 => c * 2,
    Some(_) => 1,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_product_of_alternatives_with_bindings() {
    let input = r#"
enum Shape { Circle(int), Square(int), Line(int, int) }

fn total(p: (Shape, Shape)) -> int {
  match p {
    (Shape.Circle(a) | Shape.Square(a), Shape.Circle(b) | Shape.Square(b)) => a + b,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_bound_with_as() {
    let input = r#"
#[display]
enum Event { KeyDown(int), KeyUp(int), Click }

fn describe(e: Event) -> string {
  match e {
    (Event.KeyDown(c) | Event.KeyUp(c)) as key => f"{c} {key}",
    Event.Click => "click",
  }
}

fn is_key(e: Event) -> string {
  match e {
    (Event.KeyDown(_) | Event.KeyUp(_)) as key => f"{key}",
    Event.Click => "click",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_in_if_let_let_else_and_while_let() {
    let input = r#"
enum Event { KeyDown(int), KeyUp(int), Click }

fn if_let(e: Option<Event>) -> int {
  if let Some(Event.KeyDown(c) | Event.KeyUp(c)) = e {
    c
  } else {
    0
  }
}

fn let_else(e: Option<Event>) -> int {
  let Some(Event.KeyDown(c) | Event.KeyUp(c)) = e else {
    return -1
  }
  c
}

fn while_let(xs: Slice<Option<Event>>) -> int {
  let mut total = 0
  let mut i = 0
  while let Some(Event.KeyDown(c) | Event.KeyUp(c)) = xs.get(i).flatten() {
    total += c
    i += 1
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_or_pattern_with_bindings_in_ok_payload() {
    let input = r#"
enum Event { KeyDown(int), KeyUp(int), Click }

fn read() -> Result<Event, error> {
  Ok(Event.Click)
}

fn key() -> int {
  match read() {
    Ok(Event.KeyDown(c) | Event.KeyUp(c)) => c,
    _ => 0,
  }
}

fn key_or_fail() -> int {
  let Ok(Event.KeyDown(c) | Event.KeyUp(c)) = read() else {
    return -1
  }
  c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_basic_result() {
    let input = r#"
fn risky() -> Result<int, string> {
  Ok(42)
}

fn test() -> int {
  let result: Result<int, string> = try {
    risky()?
  };
  match result {
    Ok(x) => x,
    Err(_) => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_multiple_question_marks() {
    let input = r#"
fn get_a() -> Result<int, string> { Ok(10) }
fn get_b() -> Result<int, string> { Ok(20) }

fn test() -> int {
  let result = try {
    let a = get_a()?;
    let b = get_b()?;
    a + b
  };
  match result {
    Ok(sum) => sum,
    Err(_) => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_with_semicolon() {
    let input = r#"
fn do_thing() -> Result<int, string> { Ok(1) }

fn test() {
  let result: Result<int, string> = try {
    do_thing()?
  };
  let _ = result;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_option() {
    let input = r#"
fn maybe_get() -> Option<int> {
  Some(42)
}

fn test() -> int {
  let opt: Option<int> = try {
    let x = maybe_get()?;
    x + 1
  };
  match opt {
    Some(v) => v,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_try_block_bound_and_matched_returns_go_results() {
    let input = r#"
import "go:strconv"

fn total(texts: Slice<string>) -> int {
  let mut sum = 0
  for text in texts {
    let parsed = try {
      let n = strconv.Atoi(text)?
      n * 10
    }
    match parsed {
      Ok(v) => { sum += v },
      Err(_) => {},
    }
  }
  sum
}

fn offset(text: string) -> Result<int, error> {
  let err = strconv.Atoi("1")?
  let got = try {
    let n = strconv.Atoi(text)?
    n + err
  }
  match got {
    Ok(v) => Ok(v),
    Err(_) => Ok(err),
  }
}

fn test() {
  if total(["1", "x", "2"]) != 30 { panic("the total should skip a bad text") }
  if offset("x").unwrap_or(0) != 1 { panic("a bad text should fall back to the offset") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_try_block_without_go_results_binds_its_name() {
    let input = r#"
import "go:fmt"
import "go:strconv"

struct CodeError { code: int }

impl CodeError {
  fn Error(self) -> string { f"code {self.code}" }
}

fn coded(n: int) -> Result<int, CodeError> {
  if n < 0 { return Err(CodeError { code: n }) }
  Ok(n)
}

fn custom(n: int) -> int {
  let r = try {
    let v = coded(n)?
    v + 1
  }
  match r {
    Ok(v) => v,
    Err(e) => e.code,
  }
}

fn whole(text: string) -> string {
  let r = try {
    let n = strconv.Atoi(text)?
    n * 2
  }
  fmt.Sprint(r)
}

fn test() {
  if custom(2) != 3 { panic("a coded value should be incremented") }
  if custom(-4) != -4 { panic("a coded error should give its code") }
  if whole("3") != "Ok(6)" { panic("a whole try result should print") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_early_exit_with_err() {
    let input = r#"
fn test(bad: bool) -> int {
  let result: Result<int, string> = try {
    if bad {
      Err("failed")?
    }
    42
  };
  match result {
    Ok(x) => x,
    Err(_) => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_nested() {
    let input = r#"
fn risky_a() -> Result<int, string> { Ok(1) }
fn risky_b() -> Result<int, string> { Ok(2) }

fn test() -> int {
  let outer = try {
    let inner: Result<int, string> = try {
      risky_a()?
    };
    let inner_val = match inner {
      Ok(x) => x,
      Err(_) => 0,
    };
    inner_val + risky_b()?
  };
  match outer {
    Ok(x) => x,
    Err(_) => -1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_loop_inside() {
    let input = r#"
fn get_items() -> Result<Slice<int>, string> { Ok([1, 2, 3]) }

fn test() -> int {
  let result = try {
    let items = get_items()?;
    let mut sum = 0;
    for item in items {
      if item > 10 {
        break;
      }
      sum = sum + item;
    };
    sum
  };
  match result {
    Ok(s) => s,
    Err(_) => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_diverging_final_expression() {
    let input = r#"
fn risky() -> Result<int, string> { Ok(1) }

fn test() {
  let result: Result<int, string> = try {
    let _ = risky()?;
    loop { panic("unreachable") }
  };
  let _ = result;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn diverging_try_and_recover_tails_take_annotated_type() {
    let input = r#"
fn risky() -> Result<int, string> { Ok(1) }

fn total() -> int {
  let r: Result<int, string> = try {
    let _ = risky()?;
    panic("fatal")
  };
  let p: Result<int, PanicValue> = recover { panic("fatal") };
  r.unwrap_or(0) + p.unwrap_or(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_and_recover_tails_convert_to_annotated_type() {
    let input = r#"
interface Named {
  fn name() -> string
}

struct Cat {}

impl Cat {
  fn name(self) -> string { "cat" }
}

fn risky() -> Result<int, string> { Ok(1) }

fn unit() {}

fn test() {
  let p: Result<(Unknown, int), PanicValue> = recover { (1, 2) };
  let t: Result<(Unknown, int), string> = try {
    let _ = risky()?;
    (1, 2)
  };
  let n: Option<Named> = try {
    let _ = Some(1)?;
    Cat {}
  };
  let u: Result<Unknown, PanicValue> = recover { unit() };
  let w: Result<Unknown, string> = try {
    let _ = risky()?;
    unit()
  };
  let _ = p;
  let _ = t;
  let Some(named) = n else { panic("no name") };
  if named.name() != "cat" { panic("wrong name") }
  let Ok(a) = u else { panic("recover failed") };
  let Ok(b) = w else { panic("try failed") };
  let Some(_) = assert_type<()>(a) else { panic("recover lost unit") };
  let Some(_) = assert_type<()>(b) else { panic("try lost unit") };
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn diverging_try_and_recover_tails_take_aliased_return_type() {
    let input = r#"
type R = Result<int, string>
type P = Result<int, PanicValue>

fn risky() -> R { Ok(1) }

fn attempt() -> R {
  try {
    let _ = risky()?;
    panic("fatal")
  }
}

fn guard() -> P {
  recover { panic("fatal") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_task_as_statement() {
    let input = r#"
fn risky() -> Result<int, string> { Ok(1) }
fn do_something() { }

fn test() {
  let r = try {
    let x = risky()?;
    task { do_something() };
    x
  };
  let _ = r;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_nested_result_final_expression() {
    let input = r#"
fn risky() -> Result<int, string> { Ok(1) }
fn nested() -> Result<int, string> { Ok(1) }

fn test() -> Result<Result<int, string>, string> {
  let r = try {
    let _ = risky()?;
    nested()
  };
  r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_statement_position_with_unit_arms() {
    let input = r#"
import "go:fmt"

fn test() {
  let result: Result<int, string> = Ok(42);
  match result {
    Ok(n) => fmt.Print(f"success: {n}\n"),
    Err(e) => fmt.Print(f"error: {e}\n"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_statement_position_with_guards() {
    let input = r#"
import "go:fmt"

fn test() {
  let result: Result<int, string> = Ok(42);
  match result {
    Ok(n) if n > 0 => fmt.Print(f"positive: {n}\n"),
    Ok(n) => fmt.Print(f"non-positive: {n}\n"),
    Err(e) => fmt.Print(f"error: {e}\n"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_with_integer_literal_and_catchall() {
    let input = r#"
import "go:fmt"

fn main() {
  for i in 0..10 {
    match i {
      d if d < 5 => fmt.Println("low"),
      5 =>          fmt.Println("five"),
      d =>          fmt.Println("high"),
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_with_guards_all_arms_diverge() {
    let input = r#"
fn main() {
  match 0 {
    _ if true => {return},
    _ => {panic("")}
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_statement_position_followed_by_statement() {
    let input = r#"
import "go:fmt"

fn test() {
  let result: Result<int, string> = Ok(42);
  match result {
    Ok(n) => fmt.Print(f"success: {n}\n"),
    Err(e) => fmt.Print(f"error: {e}\n"),
  }
  fmt.Print("done\n");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_prefixed_let_binding() {
    let input = r#"
import "go:fmt"

fn test() {
  let s = "hello, world";
  let _unused = s;
  fmt.Print("Done\n");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_without_else_branch() {
    let input = r#"
import "go:fmt"

fn divide(a: int, b: int) -> Option<int> {
  if b == 0 { None } else { Some(a / b) }
}

fn test() {
  if let Some(x) = divide(100, 10) {
    let _ = fmt.Print(f"Result: {x}\n");
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_none_on_comma_ok_call() {
    let input = r#"
import "go:fmt"

fn divide(a: int, b: int) -> Option<int> {
  if b == 0 { None } else { Some(a / b) }
}

fn test() {
  if let None = divide(100, 0) {
    let _ = fmt.Print("division by zero\n");
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_result_without_else_branch() {
    let input = r#"
import "go:fmt"

fn try_parse(s: string) -> Result<int, string> {
  if s == "42" { Ok(42) } else { Err("not 42") }
}

fn test() {
  if let Ok(x) = try_parse("42") {
    let _ = fmt.Print(f"Parsed: {x}\n");
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_else_branch_with_statements_before_result_return() {
    let input = r#"
fn checked_sqrt(n: int) -> Result<int, string> {
  if n < 0 {
    Err("negative input")
  } else {
    let mut x = n;
    while x * x > n {
      x = x - 1;
    }
    Ok(x)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_arm_with_return_err_assigned_to_variable() {
    let input = r#"
fn safe_divide(a: float64, b: float64) -> Option<float64> {
  if b == 0.0 { None } else { Some(a / b) }
}

fn parse_and_divide(a: float64, b: float64) -> Result<string, string> {
  let result = match safe_divide(a, b) {
    Some(v) => v,
    None => return Err("division by zero"),
  };
  Ok(f"{result}")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_prefixed_let_with_option_result_call() {
    let input = r#"
fn get_result() -> Result<int, string> {
  Ok(42)
}

fn test() {
  let _unused = get_result();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_scope_with_variable_shadowing() {
    let input = r#"
fn test() -> string {
  let x = "outer"
  {
    let x = "inner"
    let _ = x
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_variable_does_not_shadow_outer_binding() {
    let input = r#"
fn test() -> int {
  let i = 100
  for i in 0..3 {
    let _ = i
  }
  i
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_let_shadowing_does_not_leak() {
    let input = r#"
fn test() -> string {
  let x = "outside"
  for i in 0..3 {
    let x = i
    let _ = x
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn block_expression_shadowing_does_not_leak() {
    let input = r#"
fn test() -> int {
  let y = 10
  let z = {
    let y = 20
    y
  }
  let _ = z
  y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_tuple_all_unused_bindings() {
    let input = r#"
fn test() {
  let (_a, _b) = (1, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_prefixed_binding_used() {
    let input = r#"
fn test() -> int {
  let _x = 42;
  _x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_prefixed_binding_unused() {
    let input = r#"
fn test() {
  let _x = 42;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_prefixed_match_arm_binding_used() {
    let input = r#"
fn test(opt: Option<int>) -> int {
  match opt {
    Some(_val) => _val + 1,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_arm_index_assignment() {
    let input = r#"
fn test(key: string, value: int) {
  let mut m = Map.new()
  match key {
    "a" => m[key] = value,
    _ => m["default"] = 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn defer_in_if_block() {
    let input = r#"
import "go:fmt"

fn test(flag: bool) {
  if flag {
    defer fmt.Println("cleanup")
    fmt.Println("work")
  }
  fmt.Println("after if")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_in_match_in_loop() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  let mut sum = 0
  for item in items {
    match item {
      0 => break,
      n => sum += n,
    }
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn breakless_loop_tail_omits_unreachable_panic() {
    let input = r#"
fn serve(n: int) -> int {
  loop {
    if n > 0 {
      return n
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn continue_in_match_in_loop() {
    let input = r#"
fn test(items: Slice<int>) -> int {
  let mut sum = 0
  for item in items {
    match item {
      0 => continue,
      n => sum += n,
    }
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn continue_in_guarded_match_in_loop() {
    let input = r#"
fn sum_positives(items: Slice<int>) -> int {
  let mut sum = 0
  for item in items {
    match item {
      n if n > 0 => sum += n,
      _ => continue,
    }
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_in_guarded_match_in_loop() {
    let input = r#"
fn find_first_negative(items: Slice<int>) -> int {
  let mut result = 0
  for item in items {
    match item {
      n if n < 0 => { result = n; break },
      _ => (),
    }
  }
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_struct_literal_in_condition() {
    let input = r#"
struct Point { x: int, y: int }

impl Point {
  fn sum(self) -> int { self.x + self.y }
}

fn test() -> int {
  if Point { x: 1, y: 2 }.sum() > 0 {
    1
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_generic_struct_literal_in_condition() {
    let input = r#"
struct Box<T> { v: T }

fn test() -> int {
  let b = Box { v: 1 }
  if b == Box { v: 2 } {
    1
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_generic_struct_literal_selector() {
    let input = r#"
struct Box<T> { v: T }

fn test() -> int {
  if Box { v: 1 }.v != 1 {
    0
  } else {
    1
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_generic_tuple_struct_comparison() {
    let input = r#"
struct W<T>(T)

fn test() -> int {
  let w = W(1)
  if w == W(2) { 0 } else { 1 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_generic_tuple_selector() {
    let input = r#"
struct W<T>(T)

fn test() -> int {
  match 1 {
    n if W(1).0 == 1 => n,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_generic_tuple_comparison() {
    let input = r#"
struct W<T>(T)

fn test() -> int {
  let w = W(1)
  match w {
    x if x == W(2) => 0,
    _ => 1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_generic_tuple_selector() {
    let input = r#"
struct W<T>(T)

fn test() {
  let mut i = 0
  while W(1).0 == 1 && i < 1 {
    i = i + 1
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_generic_struct_literal_method_callee_in_condition() {
    let input = r#"
struct Box<T> { v: T }

impl<T> Box<T> {
  fn ok(self) -> bool { true }
}

fn test() {
  if Box { v: 1 }.ok() {
    let _ = 1
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guarded_catchall_unused_subject() {
    let input = r#"
struct P { v: int }
fn mk() -> P { P { v: 1 } }

fn test() {
  match mk() {
    P { v: _ } if false => (),
    _ => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_irrefutable_unused_subject() {
    let input = r#"
struct P { v: int }
fn mk() -> P { P { v: 1 } }

fn test() {
  if let P { v: _ } = mk() {
    ()
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_irrefutable_unused_subject() {
    let input = r#"
struct P { v: int }
fn mk() -> P { P { v: 1 } }

fn test() {
  let P { v: _ } = mk() else {
    panic("no")
  }
  ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_in_loop_receiver_collision() {
    let input = r#"
import "go:fmt"

struct IntList {
  items: Slice<int>,
}

impl IntList {
  fn display(self) -> string {
    let mut s = "["
    for i in self.items {
      if s != "[" {
        s = s + ", "
      }
      s = s + f"{i}"
    }
    s + "]"
  }
}

fn main() {
  let list = IntList { items: [1, 2, 3] }
  fmt.Println(list.display())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_arm_shadow_does_not_clobber_result_var() {
    let input = r#"
fn test(x: int) -> string {
  let result = match x {
    n if n < 10 => {
      let result = n * n
      f"small({result})"
    },
    _ => "other",
  }
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_struct_literal_condition_parenthesized() {
    let input = r#"
struct Point { x: int, y: int }

fn test() {
  while Point { x: 1, y: 2 }.x > 0 {
    break
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_struct_literal_subject_parenthesized() {
    let input = r#"
import "go:fmt"

struct Point { x: int }

fn main() {
  let result = match Point { x: 1 }.x {
    1 => 10,
    _ => 0,
  }
  fmt.Println(result)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_label_for_break_in_let_else_inside_match() {
    let input = r#"
fn maybe(flag: bool) -> Option<int> {
  if flag { Some(42) } else { None }
}

fn test() -> int {
  let mut count = 0
  loop {
    count = count + 1
    if count > 5 { break }
    match count {
      1 => {
        let Some(v) = maybe(true) else { break }
        let _ = v
      },
      _ => {},
    }
  }
  count
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_loop_shadow_does_not_leak() {
    let input = r#"
fn test() -> string {
  let result = "final"
  let mut i = 0
  while i < 3 {
    let result = i * 10
    let _ = result
    i += 1
  }
  result
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_struct_literal() {
    let input = r#"
struct Point { x: int, y: int }

fn main() {
  let p = Point { x: 1, y: 2 }
  match p {
    _ if p == Point { x: 1, y: 2 } => { let _ = 1 },
    _ => { let _ = 2 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_switch_fallback_value_position() {
    let input = r#"
enum Dir { North, South }

fn check(d: Dir, urgent: bool) -> string {
  match d {
    Dir.North if urgent => "NORTH!",
    Dir.North => "north",
    Dir.South => "south",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern_no_loop_wrapper() {
    let input = r#"
enum Val { A(int), B(int), C }

fn test(items: Slice<Val>) -> int {
  let mut sum = 0
  for item in items {
    let Val.A(n) | Val.B(n) = item else {
      continue
    }
    sum += n
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_receive_unused_some_ok_check() {
    let input = r#"
fn test() {
  let ch = Channel.new<int>()
  select {
    let Some(_v) = ch.receive() => {
      let _ = 1
    },
    _ => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_receive_ref_call_channel_operand() {
    let input = r#"
fn get_channel(ch: Ref<Channel<int>>) -> Ref<Channel<int>> {
  ch
}

fn test(ch: Ref<Channel<int>>) {
  select {
    let Some(v) = get_channel(ch).receive() => {
      let _ = v
    },
    _ => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_match_receive_ref_call_channel_operand() {
    let input = r#"
fn get_channel(ch: Ref<Channel<int>>) -> Ref<Channel<int>> {
  ch
}

fn test(ch: Ref<Channel<int>>) {
  select {
    match get_channel(ch).receive() {
      Some(v) => { let _ = v },
      None => {},
    },
    _ => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_enum_variant_as_subject() {
    let input = r#"
enum Dir { North, South, East }

fn test() -> string {
  match Dir.North {
    Dir.North => "north",
    Dir.South => "south",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_expression_shadow_same_name_binding() {
    let input = r#"
fn test() -> int {
  let x = loop {
    let x = 1
    break x
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_expression_nested_same_name_binding_writes_result() {
    let input = r#"
fn find(n: int) -> int {
  let mut i = 0
  let r = loop {
    i += 1
    if i > n {
      let r = i * 10
      break r
    }
  }
  r + 1
}

fn test() -> int {
  find(3)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_break_unit_call_value() {
    let input = r#"
fn noop() {}

fn test() {
  let _ = loop {
    break noop()
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_receive_propagate_channel_operand() {
    let input = r#"
fn g() -> Result<int, string> { Ok(0) }

fn f() -> Result<int, string> {
  let chans = [Channel.buffered<int>(1)]
  chans[0].send(7)
  let x = select {
    let Some(v) = chans[g()?].receive() => v,
    _ => 0,
  }
  Ok(x)
}

fn main() { let _ = f() }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_match_receive_propagate_channel_call() {
    let input = r#"
fn g() -> Result<Channel<int>, string> { Ok(Channel.buffered<int>(1)) }

fn f() -> Result<int, string> {
  let ch = Channel.buffered<int>(1)
  ch.send(7)
  let x = select {
    match g()?.receive() {
      Some(v) => v,
      None => 0,
    },
    _ => 0,
  }
  Ok(x)
}

fn main() { let _ = f() }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_receive_propagate_channel_call() {
    let input = r#"
fn g() -> Result<Channel<int>, string> { Ok(Channel.buffered<int>(1)) }

fn f() -> Result<int, string> {
  let ch = Channel.buffered<int>(1)
  ch.send(7)
  let x = select {
    let Some(v) = g()?.receive() => v,
    _ => 0,
  }
  Ok(x)
}

fn main() { let _ = f() }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_subject_unit_returning_call() {
    let input = r#"
fn noop() {}

fn main() {
  let x = match noop() {
    () => 1,
  }
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_value_in_if_branch_of_loop_expr() {
    let input = r#"
fn test() {
  let _ = loop {
    let _ = if true { break 1 } else { 1 }
    2
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_block_continue_in_if_branch() {
    let input = r#"
fn test() {
  loop {
    let _ = if true { { continue } } else { { 1 } }
    break
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_block_in_let_assigns_inner_tail() {
    let input = r#"
fn do_nothing() {}

fn test() {
  let unit = { { do_nothing() } }
  let value = {
    let k = 2
    {
      let m = k * 3
      m + 1
    }
  }
  let _ = unit
  if value != 7 { panic("wrong") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_block_break_as_match_subject() {
    let input = r#"
fn test() {
  let _ = loop {
    let _ = match { { break 1 } } {
      1 => 1,
      _ => 2,
    }
    3
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_block_return_as_match_subject() {
    let input = r#"
fn test() -> int {
  let _ = match { { return 1 } } {
    1 => 1,
    _ => 2,
  }
  3
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_value_in_if_branch_assignment_rhs() {
    let input = r#"
fn test() {
  let _ = loop {
    let mut x = 0
    x = if true { break 1 } else { 1 }
    let _ = x
    2
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_value_in_match_branch_assignment_rhs() {
    let input = r#"
fn test() {
  let _ = loop {
    let mut x = 0
    x = match 1 { 1 => break 1, _ => 1, }
    let _ = x
    2
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_block_return_in_assignment_rhs() {
    let input = r#"
fn test() -> int {
  let mut x = 0
  x = { { return 1 } }
  let _ = x
  2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_block_return_in_struct_spread() {
    let input = r#"
struct S { a: int }
fn test() -> int {
  let _ = S { a: 1, ..{ { return 1 } } }.a
  2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_with_user_never_branch_tail() {
    let input = r#"
fn die() -> Never { panic("dead") }

fn test() -> int {
  if true { die() } else { 1 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_complex_pattern_unused_temp() {
    let input = r#"
struct P { v: int }
fn mk() -> P { P { v: 1 } }
fn test() {
  let P { v } = mk()
  ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_single_arm_struct_unused_subject() {
    let input = r#"
struct P { v: int }
fn mk() -> P { P { v: 1 } }
fn test() {
  match mk() {
    P { v } => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_single_arm_struct_ident_subject_unused() {
    let input = r#"
struct P { v: int }
fn test() {
  let p = P { v: 1 }
  let _ = match p {
    P { v } => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_inlined_subject_leaves_no_gap_in_subject_names() {
    let input = r#"
fn f(x: int) -> int { x + 1 }

fn test(x: int) -> int {
  let a = match f(x) {
    1 => 10,
    2 => 20,
    k => k + 1,
  }
  let b = match f(x + 1) {
    1 => 10,
    2 => 20,
    3 => 30,
    _ => 0,
  }
  let c = match f(x + 2) {
    1 => 10,
    2 => 20,
    k => k + 3,
  }
  a + b + c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_irrefutable_ident_subject_unused() {
    let input = r#"
struct P { v: int }
fn test() {
  let p = P { v: 1 }
  if let P { v } = p {
    ()
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guarded_ident_subject_unused() {
    let input = r#"
struct P { v: int }
fn test() {
  let p = P { v: 1 }
  match p {
    P { v } if false => (),
    _ => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_guard_cannot_mutate_inlined_identifier_subject() {
    let input = r#"
fn bump_false(r: mut Ref<int>) -> bool {
  r.* = 1
  false
}

fn test() -> int {
  let mut x = 0
  match x {
    0 if bump_false(&x) => -1,
    1 => 1,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_recover_unused_subject() {
    let input = r#"
struct P { v: int }
fn test() {
  let out = recover {
    let p = P { v: 1 }
    match p { P { v } => () }
  }
  let _ = out
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_defer_unused_subject() {
    let input = r#"
struct P { v: int }
fn test() {
  defer {
    let p = P { v: 1 }
    match p { P { v } => () }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_task_unused_subject() {
    let input = r#"
struct P { v: int }
fn test() {
  task {
    let p = P { v: 1 }
    match p { P { v } => () }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_with_user_never_arm_tail() {
    let input = r#"
fn die() -> Never { panic("dead") }

fn test(x: int) -> int {
  match x {
    0 => die(),
    _ => x + 1,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern_catchall_unused_subject() {
    let input = r#"
fn test() {
  let _ | _ = 1 else {
    panic("x")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern_irrefutable_binding() {
    let input = r#"
fn test() -> int {
  let x | x = 42 else {
    return 0
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_complex_pattern_unused_item() {
    let input = r#"
struct P { v: int }
fn test() {
  for P { v } in [P { v: 1 }] {
    ()
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_enumerate_complex_all_unused() {
    let input = r#"
fn test() {
  let items = [(1,2), (3,4)]
  for (i, (a, b)) in items.enumerate() {
    ()
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_enumerate_complex_key_unused() {
    let input = r#"
fn test() -> int {
  let items = [(1,2), (3,4)]
  let mut sum = 0
  for (i, (a, b)) in items.enumerate() {
    sum = sum + a + b
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_enumerate_complex_value_unused() {
    let input = r#"
fn test() -> int {
  let items = [(1,2), (3,4)]
  let mut sum = 0
  for (i, (a, b)) in items.enumerate() {
    sum = sum + i
  }
  sum
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_in_lambda_unused_subject() {
    let input = r#"
struct P { v: int }
fn test() -> int {
  let opt = Some(1)
  let result = opt.map(|x| {
    let p = P { v: x }
    match p {
      P { v } => (),
    }
    1
  })
  match result {
    Some(x) => x,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_wildcard_unused_subject() {
    let input = r#"
fn test() {
  let _ = 1 else { panic("x") }
  ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern_else_scope_shadow() {
    let input = r#"
enum E {
  A(int),
  B(int),
  C,
}
fn test() {
  let x = 5
  let e = E.C
  let E.A(x) | E.B(x) = e else {
    if x != 5 { panic("shadow") }
    return
  }
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern_dropped_binding_else_leak() {
    let input = r#"
enum E {
  A(int),
  B(int),
  C,
}
fn test() {
  let x = 5
  let e = E.C
  let E.A(x) | E.B(x) = e else {
    if x != 5 { panic("shadow") }
    return
  }
  panic("unexpected")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_or_pattern_outer_preserved_when_pattern_uses_different_name() {
    let input = r#"
enum E {
  A(int),
  B(int),
  C,
}
fn test() {
  let x = 5
  let e = E.A(9)
  let E.A(y) | E.B(y) = e else {
    return
  }
  if y != 9 { panic("pattern") }
  if x != 5 { panic("outer") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_or_pattern_unused_branch_binding() {
    let input = r#"
enum E { A(int), B(int), C }
fn test() {
  let x = 5
  let e = E.C
  if let E.A(x) | E.B(x) = e {
    panic("unexpected")
  } else {
    if x != 5 { panic("shadow") }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_or_pattern_unused_branch_binding() {
    let input = r#"
enum E { A(int), B(int), C }
fn test() {
  let x = 5
  let e = E.C
  match e {
    E.A(x) | E.B(x) => panic("unexpected"),
    _ => {
      if x != 5 { panic("shadow") }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_let_or_pattern_unused_branch_binding() {
    let input = r#"
enum E { A(int), B(int), C }
fn test() {
  let x = 5
  let e = E.C
  while let E.A(x) | E.B(x) = e {
    panic("unexpected")
  }
  if x != 5 { panic("shadow") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_or_pattern_guard_unused_binding() {
    let input = r#"
enum E { A(int), B(int), C }
fn test() {
  let e = E.C
  match e {
    E.A(x) | E.B(x) if false => (),
    _ => (),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_or_pattern_partial_unused_binding() {
    let input = r#"
enum E { A((int, int)), B((int, int)), C }
fn eval(e: E) -> int {
  match e {
    E.A((x, y)) | E.B((x, y)) => x,
    _ => 0,
  }
}
fn test() {
  if eval(E.B((4, 9))) != 4 { panic("bad") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_or_pattern_guard_partial_unused_binding() {
    let input = r#"
enum E { A((int, int)), B((int, int)), C }
fn eval(e: E) -> int {
  match e {
    E.A((x, y)) | E.B((x, y)) if x > 0 => x,
    _ => 0,
  }
}
fn test() {
  if eval(E.B((4, 9))) != 4 { panic("bad") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_condition_with_setup_statements_inside_loop() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = i.* + 1
  i.*
}
fn test() {
  let mut i = 0
  while (i < 3, bump(&i)).0 {
    let _ = i
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn while_binary_condition_with_capture_inside_loop() {
    let input = r#"
fn bump(i: mut Ref<int>) -> int {
  i.* = i.* + 1
  i.*
}
fn test() {
  let mut i = 0
  while i < 3 && bump(&i) > 0 {
    let _ = i
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn else_if_condition_setup_emitted_in_else_scope() {
    let input = r#"
fn track(flag: mut Ref<bool>) -> Result<int, error> {
  flag.* = true
  Ok(1)
}

fn test() {
  let mut ran = false
  if true {
    let _ = 1
  } else if track(&ran).is_ok() {
    let _ = 2
  } else {
    let _ = 3
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn diverging_if_shadowed_else_binding_does_not_leak() {
    let input = r#"
fn test(c: bool) -> int {
  let count = 10
  if c {
    return 0
  } else {
    let count = 5
    let _ = count
  }
  count
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_map_alias_tuple_destructuring() {
    let input = r#"
type Table = Map<string, int>

fn sum(t: Table) -> int {
  let mut total = 0
  for (k, v) in t {
    total = total + k.length() + v
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_range_alias_uses_stored_range_form() {
    let input = r#"
type Span = Range<int>

fn sum(r: Span) -> int {
  let mut total = 0
  for i in r {
    total = total + i
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_loop_channel_alias_uses_single_var_range() {
    let input = r#"
type Inbox = Channel<int>

fn drain(ch: Inbox) -> int {
  let mut total = 0
  for value in ch {
    total = total + value
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_discarded_with_mismatched_branches() {
    let input = r#"
fn test(opt: Option<int>) {
  if let Some(x) = opt { x } else { "fallback" }
  ()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn loop_break_value_preserves_captured_index_target() {
    let input = r#"
fn main() {
  let mut values = [0, 0]
  let mut index = 0
  values[index] = loop {
    index = 1
    match Some(7) {
      Some(value) => break value,
      None => continue,
    }
  }
  if values[0] != 7 || values[1] != 0 { panic("loop result used the changed index") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_tail_with_a_lowered_result_return_lowers_in_place() {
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
fn try_tail_with_a_tagged_result_return_lowers_in_place() {
    let input = r#"
fn risky(n: int) -> Result<int, string> {
  if n > 0 { Ok(n) } else { Err("bad") }
}

fn run() -> Result<int, string> {
  try {
    let a = risky(1)?
    let b = risky(2)?
    a + b
  }
}

fn main() {
  let _ = run()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_tail_with_a_comma_ok_option_return_lowers_in_place() {
    let input = r#"
fn first_two(xs: Slice<int>) -> Option<int> {
  try {
    let a = xs.get(0)?
    let b = xs.get(1)?
    a + b
  }
}

fn main() {
  let _ = first_two([1, 2])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_tail_with_a_nullable_option_return_lowers_in_place() {
    let input = r#"
fn head(xss: Slice<Slice<int>>) -> Option<Slice<int>> {
  try {
    let xs = xss.get(0)?
    xs
  }
}

fn main() {
  let _ = head([[1]])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_tail_after_other_statements_lowers_in_place() {
    let input = r#"
import "go:fmt"

fn risky(n: int) -> Result<int, string> {
  if n > 0 { Ok(n) } else { Err("bad") }
}

fn run(n: int) -> Result<int, string> {
  fmt.Println("start")
  let base = n * 2
  try {
    let a = risky(base)?
    a + base
  }
}

fn main() {
  let _ = run(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_tail_ending_in_a_loop_returns_the_unit_success() {
    let input = r#"
fn check(n: int) -> Result<(), string> {
  if n > 0 { Ok(()) } else { Err("bad") }
}

fn check_all(xs: Slice<int>) -> Result<(), string> {
  try {
    for x in xs {
      check(x)?
    }
  }
}

fn main() {
  let _ = check_all([1, 2])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_tail_binding_that_shadows_an_outer_name_gets_a_fresh_name() {
    let input = r#"
fn risky(n: int) -> Result<int, string> {
  if n > 0 { Ok(n) } else { Err("bad") }
}

fn run() -> Result<int, string> {
  let n = 1
  let _ = n
  try {
    let n = risky(2)?
    n
  }
}

fn main() {
  let _ = run()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_terminal_else_after_a_returning_branch_is_unwrapped() {
    let input = r#"
fn pick(xs: Slice<int>, i: int) -> int {
  match xs.get(i) { Some(value) => value, None => -1 }
}

fn test() {
  if pick([7], 0) != 7 { panic("an index in range should return its element") }
  if pick([7], 3) != -1 { panic("an index out of range should return minus one") }
  if pick([], 0) != -1 { panic("an empty slice should return minus one") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn an_initializer_moves_out_when_the_code_after_the_if_reads_its_names() {
    let input = r#"
import "go:errors"

fn attempt(ok: bool) -> Result<int, error> {
  if ok { Ok(1) } else { Err(errors.New("nope")) }
}

fn read(ok: bool) -> int {
  match attempt(ok) { Ok(n) => n, Err(_) => 0 }
}

fn test() {
  if read(true) != 1 { panic("a success should return one") }
  if read(false) != 0 { panic("a failure should return zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_try_block_bound_then_returned_lowers_in_place() {
    let input = r#"
import "go:strconv"

fn parse(text: string) -> Result<int, error> {
  let parsed: Result<int, error> = try { strconv.Atoi(text)? + 1 }
  parsed
}

fn parse_then_default(text: string) -> int {
  let parsed: Result<int, error> = try { strconv.Atoi(text)? + 1 }
  parsed.unwrap_or(0)
}

fn test() {
  match parse("41") {
    Ok(n) => { if n != 42 { panic("a parsed number should gain one") } },
    Err(_) => { panic("expected a parsed number") },
  }
  match parse("x") {
    Ok(_) => { panic("expected a parse failure") },
    Err(_) => {},
  }
  if parse_then_default("41") != 42 { panic("a bound result should still add one") }
  if parse_then_default("x") != 0 { panic("a failed parse should fall back to zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn an_earlier_initializer_moves_out_when_the_code_after_the_if_reads_its_names() {
    let input = r#"
import "go:io"
import "go:strings"

fn read_all(r: io.Reader) -> Result<string, error> {
  match io.ReadAll(r) {
    Partial.Ok(data) => Ok(data as string),
    Partial.Err(e) => Err(e),
    Partial.Both(_, e) => Err(e),
  }
}

fn test() {
  match read_all(strings.NewReader("hi")) {
    Ok(text) => if text != "hi" { panic("a reader should return its text") },
    Err(_) => panic("a reader should not fail"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn an_else_chain_keeps_its_else_when_an_earlier_branch_falls_through() {
    let input = r#"
fn pick(a: bool, b: bool) -> int {
  let mut x = 0
  if a {
    x = 1
  } else if b {
    return 2
  } else {
    x = 3
  }
  x
}

fn test() {
  if pick(true, false) != 1 { panic("the first branch should return one") }
  if pick(false, true) != 2 { panic("the second branch should return two") }
  if pick(false, false) != 3 { panic("the else should return three") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_match_chain_keeps_its_else_when_an_earlier_arm_falls_through() {
    let input = r#"
fn pick(a: bool, b: bool) -> int {
  let mut x = 0
  match (a, b) {
    (true, _) => { x = 1 },
    (_, true) => { return 2 },
    _ => { x = 3 },
  }
  x
}

fn test() {
  if pick(true, true) != 1 { panic("the first arm should return one") }
  if pick(false, true) != 2 { panic("the second arm should return two") }
  if pick(false, false) != 3 { panic("the fallback should return three") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_binding_inside_loop_value_avoids_the_result_name() {
    let input = r#"
import "go:fmt"

fn main() {
  let xs = [1, 5, 9]
  let mut i = 0
  let w = loop {
    match xs.get(i) {
      Some(w) => { if w > 2 { break w } },
      None => { break 0 },
    }
    i += 1
  }
  fmt.Println(w)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_binding_inside_if_value_avoids_the_result_name() {
    let input = r#"
import "go:fmt"

fn main() {
  let xs = [1, 5, 9]
  let i = 1
  let v = if i > 0 {
    match xs.get(0) {
      Some(v) => v + 1,
      None => 0,
    }
  } else { 2 }
  fmt.Println(v)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn an_error_branch_that_returns_comes_first_and_the_rest_dedents() {
    let input = r#"
import "go:strconv"

fn double(s: string) -> Result<int, error> {
  match strconv.Atoi(s) {
    Ok(n) => {
      let doubled = n * 2
      Ok(doubled)
    },
    Err(e) => Err(e),
  }
}

fn or_zero(s: string) -> int {
  let mut total = 0
  match strconv.Atoi(s) {
    Ok(n) => { total = n },
    Err(_) => { return 0 },
  }
  total + 1
}

fn test() {
  match double("21") {
    Ok(n) => if n != 42 { panic("21 should double to 42") },
    Err(_) => panic("21 should parse"),
  }
  if double("x").is_ok() { panic("x should not parse") }
  if or_zero("4") != 5 { panic("4 should add one") }
  if or_zero("x") != 0 { panic("x should return zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_binding_named_like_a_type_parameter_gets_a_fresh_name() {
    let input = r#"
import "go:strconv"

fn check<t>(value: t, text: string) -> t {
  match strconv.Atoi(text) {
    Ok(t) => { if t != 4 { panic("number") } },
    Err(_) => { return value },
  }
  let later = || -> t { value }
  later()
}

fn test() {
  if check(7, "4") != 7 || check(8, "x") != 8 { panic("the renamed binding should keep the parsed number") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_nested_binding_named_like_a_type_parameter_gets_a_fresh_name() {
    let input = r#"
import "go:strconv"

fn check<t>(value: t, text: string, enter: bool) -> t {
  if enter {
    match strconv.Atoi(text) {
      Ok(t) => { if t != 4 { panic("number") } },
      Err(_) => { return value },
    }
    let later = || -> t { value }
    return later()
  }
  value
}

fn test() {
  if check(7, "4", true) != 7 || check(8, "x", true) != 8 { panic("the nested renamed binding should keep the parsed number") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_none_arm_that_returns_comes_first_and_the_some_arm_dedents() {
    let input = r#"
fn first_or_zero(opt: Option<int>) -> int {
  let n = match opt {
    Some(x) => x,
    None => return 0,
  }
  n + 1
}

fn square_or_zero(opt: Option<int>) -> int {
  let mut total = 0
  match opt {
    Some(x) => total = x * x,
    None => return 0,
  }
  total + 1
}

fn if_let_or_zero(opt: Option<int>) -> int {
  let mut total = 0
  if let Some(x) = opt {
    total = x
  } else {
    return 0
  }
  total + 1
}

fn test() {
  if first_or_zero(Some(4)) != 5 || first_or_zero(None) != 0 { panic("first_or_zero") }
  if square_or_zero(Some(3)) != 10 || square_or_zero(None) != 0 { panic("square_or_zero") }
  if if_let_or_zero(Some(4)) != 5 || if_let_or_zero(None) != 0 { panic("if_let_or_zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_second_arm_that_overlaps_the_first_keeps_the_negated_test() {
    let input = r#"
enum Shape {
  Circle(int),
  Square(int),
  Dot,
}

fn choose(opt: Option<bool>) -> int {
  let mut total = 0
  match opt {
    Some(true) => total = 1,
    Some(_) | None => return 0,
  }
  total + 1
}

fn round_or_zero(shape: Shape) -> int {
  let mut total = 0
  match shape {
    Circle(_) | Square(_) => total = 1,
    Dot => return 0,
  }
  total + 1
}

fn test() {
  if choose(Some(true)) != 2 || choose(Some(false)) != 0 || choose(None) != 0 { panic("choose") }
  if round_or_zero(Shape.Circle(3)) != 2 || round_or_zero(Shape.Square(2)) != 2 || round_or_zero(Shape.Dot) != 0 { panic("round_or_zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_call_subject_moves_into_the_flipped_header() {
    let input = r#"
enum Choice {
  A,
  B,
}

fn choice(first: bool) -> Choice {
  if first { Choice.A } else { Choice.B }
}

fn choose(first: bool) -> int {
  let mut total = 0
  match choice(first) {
    A => total = 1,
    B => return 0,
  }
  total + 1
}

fn test() {
  if choose(true) != 2 || choose(false) != 0 { panic("choose") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_match_keeps_its_arms_when_dedenting_would_shadow_a_later_name() {
    let input = r#"
fn sum_or_zero(opt: Option<int>) -> int {
  let mut total = 0
  match opt {
    Some(x) => {
      let doubled = x * 2
      total = doubled + x
    },
    None => return 0,
  }
  let doubled = total * 2
  doubled + 1
}

fn test() {
  if sum_or_zero(Some(3)) != 19 || sum_or_zero(None) != 0 { panic("sum_or_zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn an_if_the_user_writes_keeps_its_branch_order() {
    let input = r#"
fn keep_or_zero(keep: bool, n: int) -> int {
  let mut total = 0
  if keep {
    total = n
  } else {
    return 0
  }
  total + 1
}

fn test() {
  if keep_or_zero(true, 4) != 5 || keep_or_zero(false, 4) != 0 { panic("keep_or_zero") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_without_else_drops_its_branch_value() {
    let input = r#"
import "go:fmt"

fn main() {
  let a = [1, 2, 3]
  let c = true
  let mut b = if c { a }
  b = ()
  fmt.Println(b, a)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bytes_loop_over_string_alias_matches_string() {
    let input = r#"
import "go:fmt"

type S = string

fn test() {
  let a: string = "hi"
  let b: S = "hi"
  for x in a.bytes() { fmt.Println(x) }
  for x in b.bytes() { fmt.Println(x) }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn string_view_loops_dereference_a_ref_receiver() {
    let input = r#"
import "go:fmt"

type StrRef = Ref<string>

fn walk(s: Ref<string>, t: StrRef) {
  for b in s.bytes() { fmt.Print(b) }
  for r in s.runes() { fmt.Print(r) }
  for b in t.bytes() { fmt.Print(b) }
  for r in t.runes() { fmt.Print(r) }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_over_alias_of_ref_iter_seq_dereferences() {
    let input = r#"
import "go:fmt"
import "go:iter"

type PairsRef = Ref<iter.Seq2<string, int>>
type ValuesRef = Ref<iter.Seq<int>>

fn walk(p: PairsRef, v: ValuesRef) {
  for (k, n) in p { fmt.Println(k, n) }
  for x in v { fmt.Println(x) }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn parenthesized_breakless_loop_tail_needs_no_return() {
    let input = r#"
fn serve(n: int) -> int {
  (loop {
    if n > 0 {
      return n
    }
  })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn single_expression_block_tail_returns_the_value_directly() {
    let input = r#"
import "go:net/http"

struct Wrapper { srv: http.Server }

fn test() -> Wrapper {
  { Wrapper { .. } }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn never_closure_passed_to_slice_map() {
    let input = r#"
fn f(s: Slice<int>) -> Slice<int> {
  s.map(|x| { panic("stop") })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn never_break_value_in_loop_into_unknown() {
    let input = r#"
fn f() -> Unknown {
  let x: Unknown = loop {
    break ({ panic("stop") })
  }
  x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn never_try_block_branch_takes_the_other_branch_type() {
    let input = r#"
fn die() -> Never { panic("dead") }

fn f(flag: bool) -> Result<int, string> {
  let x = if flag {
    try {
      let _ = Ok(1)?
      die()
    }
  } else { Ok(42) }
  x
}

fn test() {
  if f(false) != Ok(42) { panic("wrong value") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_into_unknown_keeps_the_unit_value() {
    let input = r#"
fn tail() -> Unknown {
  {}
}

fn early(b: bool) -> Unknown {
  if b {
    return {}
  }
  1
}

fn test() {
  let direct: Unknown = ({})
  if assert_type<()>(direct).is_none() { panic("direct") }
  if assert_type<()>(tail()).is_none() { panic("tail") }
  if assert_type<()>(early(true)).is_none() { panic("early") }
  let lambda: fn() -> Unknown = || ()
  if assert_type<()>(lambda()).is_none() { panic("lambda") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_lambda_into_go_function_type_returns_the_unit_value() {
    let input = r#"
import "go:expvar"

fn test() {
  let f = expvar.Func(|| ())
  if f.String() != "{}" { panic(f.String()) }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_with_unit_call_initializer() {
    let input = r#"
fn g() {}

fn test() {
  let _ = g() else { panic("x") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_else_with_unit_block_initializer() {
    let input = r#"
fn f() -> int { 1 }

fn test() {
  let _ = { let _ = f(); } else { panic("x") }
  let _ | _ = { let _ = f(); } else { panic("x") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unread_unit_local_reassigned() {
    let input = r#"
fn unit() {}

fn id<T>(v: T) -> T { v }

fn test() {
  let mut a = unit()
  a = ()
  let mut b: Unknown = id(())
  b = 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn discarded_if_let_without_else() {
    let input = r#"
import "go:fmt"

fn g() -> Option<int> { None }

fn test() {
  let _ = if let None = g() {
    let _ = fmt.Print("")
  }
  let _ = if let Some(_) = g() { }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_literals_in_headers() {
    let input = r#"
import "go:fmt"

enum Action { Create, Delete, Other(string) }

fn run(a: Action, n: int) {
  if a == Action.Create {
    fmt.Println("create")
  } else if a == Action.Other("x") {
    fmt.Println("other")
  }
  let mut i = n
  while a != Action.Delete && i > 0 {
    i -= 1
  }
  match Action.Other("y") {
    Action.Other(s) => fmt.Println(s),
    _ => fmt.Println("none"),
  }
}

fn main() {
  run(Action.Create, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn match_on_unit_variant_of_payload_enum_as_subject() {
    let input = r#"
enum Action { Create, Delete, Other(string) }

fn test() -> string {
  match Action.Create {
    Action.Create => "create",
    Action.Delete => "delete",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn for_over_bytes_of_cast_slice_captures_the_string() {
    let input = r#"
fn main() {
  let xs: mut Slice<byte> = [97, 98]
  let ys = xs
  let mut total = 0
  for b in (ys as string).bytes() {
    xs[1] = 99
    total += b as int
  }
  if total != 195 {
    panic(f"got {total}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn task_of_never_call_runs_in_goroutine_with_arguments_evaluated_first() {
    let input = r#"
import "go:fmt"

fn forever(label: string) -> Never {
  loop { fmt.Println(label) }
}

fn label(n: int) -> string { f"worker {n}" }

fn main() {
  task forever(label(1))
  task panic(label(2))
  fmt.Println("main goes on")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn if_let_irrefutable_pattern_with_else_keeps_only_then_branch() {
    let input = r#"
fn doubled(x: int) -> int {
  if let y = x {
    y * 2
  } else {
    panic("never")
  }
}

fn pair_sum(p: (int, int)) -> int {
  if let (a, b) = p {
    a + b
  } else {
    panic("never")
  }
}

fn chained(x: int, c: bool) -> int {
  if let y = x {
    y * 2
  } else if c {
    panic("never")
  } else {
    0
  }
}

fn main() {
  let mut seen = 0
  if let y = 3 {
    seen = y
  } else {
    panic("never")
  }
  if !(doubled(3) == 6) {
    panic("failed: doubled(3) == 6")
  }
  if !(pair_sum((1, 2)) == 3) {
    panic("failed: pair_sum((1, 2)) == 3")
  }
  if !(chained(3, true) == 6) {
    panic("failed: chained(3, true) == 6")
  }
  if !(seen == 3) {
    panic("failed: seen == 3")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn empty_block_tail_into_unknown_result_returns_unit() {
    let input = r#"
fn branch(c: bool) -> Unknown {
  if c { 1 } else {}
}

fn arm(r: Result<int, string>) -> Unknown {
  match r {
    Ok(v) => v,
    Err(_) => {},
  }
}

fn early(a: bool, b: bool) -> Unknown {
  if a {
    return if b { 1 } else {}
  }
  2
}

fn in_loop(r: Result<int, string>) -> Unknown {
  for _ in 0..1 {
    return match r {
      Ok(v) => v,
      Err(_) => {},
    }
  }
  "after loop"
}

fn main() {
  let lambda = |c: bool| -> Unknown { if c { 1 } else {} }
  if !(assert_type<int>(branch(true)) == Some(1)) {
    panic("failed: assert_type<int>(branch(true)) == Some(1)")
  }
  if !(assert_type<()>(branch(false)).is_some()) {
    panic("failed: assert_type<()>(branch(false)).is_some()")
  }
  if !(assert_type<()>(arm(Err("x"))).is_some()) {
    panic("failed: assert_type<()>(arm(Err('x'))).is_some()")
  }
  if !(assert_type<()>(early(true, false)).is_some()) {
    panic("failed: assert_type<()>(early(true, false)).is_some()")
  }
  if !(assert_type<int>(early(false, false)) == Some(2)) {
    panic("failed: assert_type<int>(early(false, false)) == Some(2)")
  }
  if !(assert_type<()>(in_loop(Err("x"))).is_some()) {
    panic("failed: assert_type<()>(in_loop(Err('x'))).is_some()")
  }
  if !(assert_type<()>(lambda(false)).is_some()) {
    panic("failed: assert_type<()>(lambda(false)).is_some()")
  }
}
"#;
    assert_emit_snapshot!(input);
}
