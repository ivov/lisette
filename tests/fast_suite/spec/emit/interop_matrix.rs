use crate::_harness::emit::emit;
use crate::assert_emit_snapshot;
use crate::assert_emit_snapshot_with_go_typedefs;

#[test]
fn interop_result_direct_call() {
    let input = r#"
import "go:strconv"

fn main() {
  let r = strconv.Atoi("42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_let_call() {
    let input = r#"
import "go:strconv"

fn main() {
  let f = strconv.Atoi
  let r = f("42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_alias_call() {
    let input = r#"
import "go:strconv"

fn main() {
  let f = strconv.Atoi
  let g = f
  let r = g("42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_return_pos() {
    let input = r#"
import "go:strconv"

fn make_parser() -> fn(string) -> Result<int, error> {
  strconv.Atoi
}

fn main() {
  let f = make_parser()
  let r = f("42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_assignment() {
    let input = r#"
import "go:strconv"

fn fallback(s: string) -> Result<int, error> { Ok(0) }

fn main() {
  let mut f = fallback
  f = strconv.Atoi
  let r = f("42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_struct_field() {
    let input = r#"
import "go:strconv"

struct Parser { parse: fn(string) -> Result<int, error> }

fn main() {
  let p = Parser { parse: strconv.Atoi }
  let r = p.parse("42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_call_arg() {
    let input = r#"
import "go:strconv"

fn apply(f: fn(string) -> Result<int, error>, s: string) -> Result<int, error> {
  f(s)
}

fn main() {
  let r = apply(strconv.Atoi, "42")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_task_block() {
    let input = r#"
import "go:strconv"

fn main() {
  let f = strconv.Atoi
  task {
    let r = f("42")
    let _ = r
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_direct_call() {
    let input = r#"
import "go:os"

fn main() {
  let r = os.LookupEnv("HOME")
  match r {
    Some(v) => { let _ = v },
    None => { let _ = "" },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_match_subject_fuses() {
    let input = r#"
import "go:os"

fn main() {
  match os.LookupEnv("HOME") {
    Some(v) => { let _ = v },
    None => { let _ = "" },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_let_call() {
    let input = r#"
import "go:os"

fn main() {
  let f = os.LookupEnv
  let r = f("HOME")
  match r {
    Some(v) => { let _ = v },
    None => { let _ = "" },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_call_arg() {
    let input = r#"
import "go:os"

fn apply(f: fn(string) -> Option<string>, key: string) -> string {
  match f(key) {
    Some(v) => v,
    None => "unset",
  }
}

fn main() {
  let r = apply(os.LookupEnv, "HOME")
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_option_argument_stays_in_call_order() {
    let input = r#"
import "go:os"

struct Seen { before: string, value: string, after: string }

fn show(o: Option<string>) -> string { o.unwrap_or("unset") }

fn set(key: string, value: string) -> string {
  let _ = os.Setenv(key, value)
  value
}

fn read(key: string) -> Seen {
  Seen { before: set(key, "v1"), value: show(os.LookupEnv(key)), after: set(key, "v2") }
}

fn test() {
  let seen = read("LISETTE_COMMA_OK_ORDER")
  if seen.before != "v1" { panic("the first call should run first") }
  if seen.value != "v1" { panic("the lookup should see the first write only") }
  if seen.after != "v2" { panic("the last call should run last") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_return_pos() {
    let input = r#"
import "go:os"

fn make_lookup() -> fn(string) -> Option<string> {
  os.LookupEnv
}

fn main() {
  let f = make_lookup()
  let r = f("HOME")
  match r {
    Some(v) => { let _ = v },
    None => { let _ = "" },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_sentinel_let_call() {
    let input = r#"
import "go:example.com/idx"

fn main() {
  let f = idx.Find
  let r = f("hello", "ll")
  match r {
    Some(v) => { let _ = v },
    None => { let _ = -2 },
  }
}
"#;
    let typedef = r#"
#[go(sentinel_minus_one)]
pub fn Find(s: string, substr: string) -> Option<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn interop_sentinel_call_tests_the_sentinel_in_place() {
    let input = r#"
import "go:example.com/idx"

fn if_let(s: string) -> int {
  if let Some(i) = idx.Find(s, "=") {
    return i
  }
  -1
}

fn let_else(s: string) -> int {
  let Some(i) = idx.Find(s, ":") else { return 0 }
  i + 1
}

fn propagate(s: string) -> Option<int> {
  let i = idx.Find(s, "/")?
  Some(i * 2)
}

fn defaulted(s: string) -> int {
  idx.Find(s, "x").unwrap_or(0)
}

fn found(s: string) -> bool {
  idx.Find(s, "b").is_some()
}
"#;
    let typedef = r#"
#[go(sentinel_minus_one)]
pub fn Find(s: string, substr: string) -> Option<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn interop_sentinel_call_arg() {
    let input = r#"
import "go:example.com/idx"

fn apply(f: fn(string, string) -> Option<int>, s: string) -> int {
  match f(s, "ll") {
    Some(v) => v,
    None => -2,
  }
}

fn main() {
  let r = apply(idx.Find, "hello")
  let _ = r
}
"#;
    let typedef = r#"
#[go(sentinel_minus_one)]
pub fn Find(s: string, substr: string) -> Option<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn interop_sentinel_return_pos() {
    let input = r#"
import "go:example.com/idx"

fn make_finder() -> fn(string, string) -> Option<int> {
  idx.Find
}

fn main() {
  let f = make_finder()
  let r = f("hello", "ll")
  match r {
    Some(v) => { let _ = v },
    None => { let _ = -2 },
  }
}
"#;
    let typedef = r#"
#[go(sentinel_minus_one)]
pub fn Find(s: string, substr: string) -> Option<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn interop_nullable_direct_call() {
    let input = r#"
import "go:flag"

fn main() {
  let r = flag.Lookup("verbose")
  match r {
    Some(f) => { let _ = f },
    None => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_let_call() {
    let input = r#"
import "go:flag"

fn main() {
  let f = flag.Lookup
  let r = f("verbose")
  match r {
    Some(v) => { let _ = v },
    None => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_call_arg() {
    let input = r#"
import "go:flag"

fn apply(f: fn(string) -> Option<Ref<flag.Flag>>, name: string) -> bool {
  match f(name) {
    Some(_) => true,
    None => false,
  }
}

fn main() {
  let r = apply(flag.Lookup, "verbose")
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_return_pos() {
    let input = r#"
import "go:flag"

fn make_lookup() -> fn(string) -> Option<Ref<flag.Flag>> {
  flag.Lookup
}

fn main() {
  let f = make_lookup()
  let r = f("verbose")
  match r {
    Some(v) => { let _ = v },
    None => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_tuple_direct_call() {
    let input = r#"
import "go:path"

fn main() {
  let r = path.Split("/foo/bar.txt")
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_tuple_let_call() {
    let input = r#"
import "go:path"

fn main() {
  let f = path.Split
  let r = f("/foo/bar.txt")
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_tuple_call_arg() {
    let input = r#"
import "go:path"

fn use_split(f: fn(string) -> (string, string), p: string) -> string {
  let (dir, file) = f(p)
  f"{dir}/{file}"
}

fn main() {
  let r = use_split(path.Split, "/foo/bar.txt")
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_tuple_return_pos() {
    let input = r#"
import "go:path"

fn make_splitter() -> fn(string) -> (string, string) {
  path.Split
}

fn main() {
  let f = make_splitter()
  let r = f("/foo/bar.txt")
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_direct_prelude_map_arg() {
    let input = r#"
import "go:strings"

fn main() {
  let xs: Slice<string> = ["a"]
  let ys = xs.map(strings.ToUpper)
  let _ = ys
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_direct_prelude_filter_arg() {
    let input = r#"
import "go:unicode"

fn main() {
  let cs: Slice<rune> = ['a', '1']
  let letters = cs.filter(unicode.IsLetter)
  let _ = letters
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_direct_prelude_fold_arg() {
    let input = r#"
import "go:math"

fn main() {
  let xs: Slice<float64> = [1.0, 5.0]
  let biggest = xs.fold(0.0, math.Max)
  let _ = biggest
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_direct_option_map_arg() {
    let input = r#"
import "go:strings"

fn main() {
  let s: Option<string> = Some("a")
  let upper = s.map(strings.ToUpper)
  let _ = upper
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_sentinel_prelude_map_arg() {
    let input = r#"
import "go:example.com/idx"

fn main() {
  let xs: Slice<string> = ["hello"]
  let ys = xs.map(idx.Find)
  let _ = ys
}
"#;
    let typedef = r#"
#[go(sentinel_minus_one)]
pub fn Find(s: string) -> Option<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn interop_comma_ok_slice_option_prelude_map_arg() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let keys: Slice<string> = ["k"]
  let out = keys.map(aws.Fetch)
  let _ = out
}
"#;
    let typedef = r#"
#[go(comma_ok)]
pub fn Fetch(key: string) -> Option<Slice<Option<string>>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_result_let_mut() {
    let input = r#"
import "go:strconv"

fn main() {
  let mut f: fn(string) -> Result<int, error> = strconv.Atoi
  let r = f("42")
  let _ = r
  f = strconv.Atoi
  let r2 = f("99")
  let _ = r2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_slice_element() {
    let input = r#"
import "go:strconv"

fn main() {
  let arr: Slice<fn(string) -> Result<int, error>> = [strconv.Atoi]
  let r = arr[0]("1")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_tuple_element() {
    let input = r#"
import "go:strconv"

fn main() {
  let t: (fn(string) -> Result<int, error>, int) = (strconv.Atoi, 1)
  let r = t.0("1")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_slice_element() {
    let input = r#"
import "go:flag"

fn main() {
  let arr: Slice<fn(string) -> Option<Ref<flag.Flag>>> = [flag.Lookup]
  let r = arr[0]("verbose")
  match r {
    Some(v) => { let _ = v },
    None => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_map_field_assignment() {
    let input = r#"
import "go:strconv"

struct Holder { f: fn(string) -> Result<int, error> }

fn main() {
  let mut m = Map.new<string, Holder>()
  m["a"] = Holder { f: strconv.Atoi }
  let Some(found) = m.get("a") else { return; };
  let mut entry = found
  entry.f = strconv.Atoi
  m["a"] = entry
  let Some(h) = m.get("a") else { return; };
  let r = h.f("1")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_ok_constructor() {
    let input = r#"
import "go:strconv"

fn make() -> Result<fn(string) -> Result<int, error>, error> {
  Ok(strconv.Atoi)
}

fn main() {
  let r = make()
  match r {
    Ok(f) => {
      let r2 = f("1")
      match r2 {
        Ok(v) => { let _ = v },
        Err(_) => { let _ = 0 },
      }
    },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_try_block() {
    let input = r#"
import "go:strconv"

fn make() -> Result<fn(string) -> Result<int, error>, error> {
  try {
    let _ = Ok(1)?
    strconv.Atoi
  }
}

fn main() {
  let r = make()
  match r {
    Ok(f) => {
      let r2 = f("1")
      match r2 {
        Ok(v) => { let _ = v },
        Err(_) => { let _ = 0 },
      }
    },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_propagate_in_try_block() {
    let input = r#"
import "go:strconv"

fn sum_parsed(a: string, b: string) -> Result<int, error> {
  try {
    let x = strconv.Atoi(a)?
    let y = strconv.Atoi(b)?
    x + y
  }
}

fn main() {
  match sum_parsed("3", "4") {
    Ok(n) => { let _ = n },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_propagate_in_try_block_discard_and_nil_guard() {
    let input = r#"
import "go:strconv"
import "go:os"

fn open_and_check(path: string, n: string) -> Result<int, error> {
  try {
    let f = os.Open(path)?
    let _ = f.Stat()?
    strconv.Atoi(n)?
  }
}

fn main() {
  match open_and_check("/tmp/x", "7") {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_comma_ok_propagate_in_try_block_fuses() {
    let input = r#"
import "go:os"

fn lookup(k: string) -> Option<string> {
  try {
    let v = os.LookupEnv(k)?
    v
  }
}

fn main() {
  match lookup("HOME") {
    Some(v) => { let _ = v },
    None => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_break_value() {
    let input = r#"
import "go:strconv"

fn make() -> fn(string) -> Result<int, error> {
  loop {
    break strconv.Atoi
  }
}

fn main() {
  let f = make()
  let r = f("1")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_native_method_arg() {
    let input = r#"
import "go:strconv"

fn main() {
  let xs: Slice<string> = ["1"]
  let ys = xs.map(strconv.Atoi)
  match ys[0] {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_tuple_struct_constructor() {
    let input = r#"
import "go:strconv"

type F = fn(string) -> Result<int, error>
struct Pair(F, int)

fn main() {
  let p = Pair(strconv.Atoi, 1)
  let r = p.0("1")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_ufcs_call_arg() {
    let input = r#"
import "go:strconv"

struct Box {}

impl Box {
  fn apply(self, f: fn(string) -> Result<int, error>) -> Result<int, error> {
    f("1")
  }
}

fn main() {
  let b = Box {}
  let r = Box.apply(b, strconv.Atoi)
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_flattened_result_tuple_tail_repackages_payload() {
    let input = r#"
import "go:example.com/multi"

fn load() -> Result<(string, int), error> {
  multi.Load()
}
"#;
    let typedef = r#"
pub fn Load() -> Result<(string, int), error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/multi", typedef)]);
}

#[test]
fn interop_result_select_send() {
    let input = r#"
import "go:strconv"

fn main() {
  let ch = Channel.new<fn(string) -> Result<int, error>>()
  select {
    ch.send(strconv.Atoi) => { let _ = 0 },
    _ => { let _ = 1 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_slice_append() {
    let input = r#"
import "go:strconv"

type F = fn(string) -> Result<int, error>

fn main() {
  let mut xs: Slice<F> = []
  xs = xs.append(strconv.Atoi)
  let _ = xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_slice_literal_option_import() {
    let input = r#"
fn empty() -> Slice<Option<int>> {
  let xs: Slice<Option<int>> = []
  xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_expression_position_assignment() {
    let input = r#"
import "go:strconv"

type F = fn(string) -> Result<int, error>

fn main() {
  let mut f: F = |s| Ok(0)
  let u = { f = strconv.Atoi }
  let _ = u
  let _ = f("1")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_package_const_aliased_import() {
    let input = r#"
import t "go:time"

fn second() -> t.Duration {
  t.Second
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_package_const_in_call() {
    let input = r#"
import "go:time"
import "go:fmt"

fn function() {
  fmt.Println("march", time.March)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_package_const_nested_package() {
    let input = r#"
import "go:debug/dwarf"

fn tag() -> dwarf.Tag {
  dwarf.TagArrayType
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_const_pattern_match_arm_aliased() {
    let input = r#"
import t "go:time"

fn describe(d: t.Duration) -> string {
  match d {
    t.Second => "one second",
    t.Minute => "one minute",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_const_pattern_match_arm_screaming_snake_go_name() {
    let input = r#"
import "go:os"

fn describe(flag: int) -> string {
  match flag {
    os.O_RDONLY => "readonly",
    os.O_WRONLY => "writeonly",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_const_pattern_match_arm_nested_package() {
    let input = r#"
import "go:debug/dwarf"

fn describe(a: dwarf.Attr) -> string {
  match a {
    dwarf.AttrArtificial => "artificial",
    dwarf.AttrByteSize   => "byte size",
    _ => "other",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_tuple_tail_concrete_in_go_interface_slot() {
    let input = r#"
import "go:fmt"

struct Counter {
  count: int,
}

impl Counter {
  fn String(self) -> string {
    f"{self.count}"
  }
}

fn make_pair(c: Counter) -> (fmt.Stringer, int) {
  (c, c.count)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_tuple_explicit_return_concrete_in_go_interface_slot() {
    let input = r#"
import "go:fmt"

struct Counter {
  count: int,
}

impl Counter {
  fn String(self) -> string {
    f"{self.count}"
  }
}

fn make_pair(c: Counter, positive: bool) -> (fmt.Stringer, int) {
  if positive {
    return (Counter { count: c.count + 1 }, c.count)
  }
  (c, c.count)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_aliased_tuple_tail_literal_converts_each_element() {
    let input = r#"
import "go:fmt"
import "go:net/http"

struct Counter {
  count: int,
}

impl Counter {
  fn String(self) -> string {
    f"{self.count}"
  }
}

type Pair = (Option<http.Handler>, int)
type Shown = (fmt.Stringer, int)

fn handler_pair() -> Pair {
  (http.FileServer(http.Dir(".")), 1)
}

fn shown_pair(c: Counter) -> Shown {
  (c, c.count)
}

fn main() {
  let (handler, n) = handler_pair()
  let (shown, m) = shown_pair(Counter { count: 2 })
  if !handler.is_some() || n != 1 || shown.String() != "2" || m != 2 {
    panic("wrong tuple")
  }
  fmt.Println("ok")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_bound_named_like_the_interface_from_another_package_is_kept() {
    let input = r#"
import "go:example.com/other"

interface Foo<T: other.Foo> {
  fn item() -> T
}

interface Ranked<T: Ranked<T>> {
  fn next() -> T
}
"#;
    let typedef = r#"
pub interface Foo {
  fn Name() -> string
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/other", typedef)]);
}

#[test]
fn interop_aliased_import_type_reference() {
    let input = r#"
import t "go:time"

fn f(x: t.Time) -> t.Duration {
  t.Since(x)
}

fn main() {
  let _ = f(t.Now())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_address_of_go_function_value() {
    let input = r#"
import "go:strconv"

fn main() {
  let r = &strconv.Atoi
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_address_of_method_value() {
    let input = r#"
struct S {}

impl S {
  fn inc(self) -> int { 1 }
}

fn main() {
  let s = S {}
  let r = &s.inc
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_if_assignment() {
    let input = r#"
import "go:strconv"

fn main() {
  let f: fn(string) -> Result<int, error> = if true {
    strconv.Atoi
  } else {
    strconv.Atoi
  }
  let r = f("1")
  match r {
    Ok(v) => { let _ = v },
    Err(_) => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_typed_nil_interface_single_return() {
    let input = r#"
import "go:context"
import "go:fmt"

fn main() {
  let ctx = context.Background()
  match ctx.Err() {
    Some(e) => fmt.Println(e.Error()),
    None => fmt.Println("no error"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_nullable_pointer_match_binds_destination() {
    let input = r#"
import "go:flag"

fn main() {
  let found = match flag.Lookup("verbose") {
    Some(f) => f,
    None => { return }
  }
  let _ = found.Name
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn fused_nullable_pointer_let_else() {
    let input = r#"
import "go:flag"

fn main() {
  let Some(found) = flag.Lookup("verbose") else { return }
  let _ = found.Name
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_typed_nil_interface_result_return() {
    let input = r#"
import "go:fmt"
import "go:os"

fn main() {
  let info = os.Stat("/tmp")
  match info {
    Ok(i) => fmt.Println(i.Size()),
    Err(e) => fmt.Println(e),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_result_error_ok_skips_nil_guard() {
    let input = r#"
import "go:example.com/legacy"

fn main() {
  match legacy.Close() {
    Ok(stored) => { let _ = stored },
    Err(_) => { let _ = 0 },
  }
}
"#;
    let typedef = r#"
pub fn Close() -> Result<error, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/legacy", typedef)]);
}

#[test]
fn propagate_go_pointer_result_keeps_nil_guard() {
    let input = r#"
import "go:os"

fn open_first(path: string) -> Result<int, error> {
  let _ = os.Open(path)?
  Ok(0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_go_pointer_result_returns_value_fuses() {
    let input = r#"
import "go:os"

fn open(path: string) -> Result<Ref<os.File>, error> {
  let file = os.Open(path)?
  Ok(file)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_parallel_error_tuple_return() {
    let input = r#"
import "go:fmt"
import "go:example.com/migrate"

fn main() {
  let (src, db) = migrate.Close()
  match src {
    Some(e) => fmt.Println("source:", e),
    None => {},
  }
  match db {
    Some(e) => fmt.Println("db:", e),
    None => {},
  }
}
"#;
    let typedef = r#"
pub fn Close() -> (Option<error>, Option<error>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/migrate", typedef)]);
}

#[test]
fn interop_typed_nil_interface_collection() {
    let input = r#"
import "go:fmt"
import "go:go/ast"
import "go:go/token"

fn main() {
  let lit = ast.CompositeLit {
    Type: None,
    Lbrace: 0 as token.Pos,
    Elts: [],
    Rbrace: 0 as token.Pos,
    Incomplete: false,
  }
  let elts = lit.Elts
  for elt in elts {
    match elt {
      Some(e) => fmt.Println(e.Pos()),
      None => fmt.Println("nil"),
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_err_sentinel_pattern() {
    let input = r#"
import "go:bufio"
import "go:fmt"
import "go:io"
import "go:os"

fn main() {
  let mut reader = bufio.NewReader(os.Stdin)
  while true {
    let r = match reader.ReadRune() {
      Ok((r, _)) => r,
      Err(io.EOF) => break,
      Err(_) => panic("error"),
    }
    fmt.Printf("%c", r)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_function_alias_some_lambda() {
    let input = r#"
import "go:example.com/scheduler"

fn main() {
  let n = 42
  let cmd: Option<scheduler.Cmd> = Some(|| n)
  let _ = cmd
}
"#;
    let typedef = r#"
pub type Cmd = fn() -> int

pub fn MakeCmd() -> Option<Cmd>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/scheduler", typedef)]);
}

#[test]
fn interop_nullable_function_alias_direct_call() {
    let input = r#"
import "go:example.com/scheduler"

fn main() {
  let cmd = scheduler.MakeCmd()
  match cmd {
    Some(c) => { let _ = c },
    None => {},
  }
}
"#;
    let typedef = r#"
pub type Cmd = fn() -> string

pub fn MakeCmd() -> Option<Cmd>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/scheduler", typedef)]);
}

#[test]
fn interop_lambda_unit_body_against_interface_aliased_return() {
    let input = r#"
import "go:example.com/scheduler"

fn make() -> scheduler.Cmd {
  || ()
}

fn main() {
  let _ = make()
}
"#;
    let typedef = r#"
pub interface Event {}

pub type Cmd = fn() -> Event
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/scheduler", typedef)]);
}

#[test]
fn interop_option_of_aliased_interface_uses_is_nil_interface() {
    let input = r#"
import "go:example.com/evts"
import "go:fmt"

fn main() {
  match evts.Peek() {
    Some(e) => fmt.Println(e),
    None => fmt.Println("none"),
  }
}
"#;
    let typedef = r#"
pub interface Event {}
pub type Msg = Event
pub fn Peek() -> Option<Msg>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/evts", typedef)]);
}

#[test]
fn interop_struct_literal_option_to_pointer_named_scalar() {
    let input = r#"
import "go:example.com/cb"

fn main() {
  let _ = cb.Options {
    Direction: Some(cb.DirectionDefault),
  }
}
"#;
    let typedef = r#"
pub type Direction = int

pub const DirectionDefault: Direction = 0

pub struct Options {
  pub Direction: Option<Direction>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn interop_struct_literal_option_to_pointer_struct() {
    let input = r#"
import "go:example.com/cb"

fn main() {
  let inner = cb.Inner { Tag: "x" }
  let _ = cb.Outer {
    Slot: Some(&inner),
  }
}
"#;
    let typedef = r#"
pub struct Inner {
  pub Tag: string,
}

pub struct Outer {
  pub Slot: Option<Ref<Inner>>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn interop_struct_literal_option_none_to_pointer() {
    let input = r#"
import "go:example.com/cb"

fn main() {
  let _ = cb.Options {
    Direction: None,
  }
}
"#;
    let typedef = r#"
pub type Direction = int

pub struct Options {
  pub Direction: Option<Direction>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn interop_pointer_scalar_param_some() {
    let input = r#"
import "go:example.com/cfg"

fn main() {
  cfg.Configure(Some("custom"))
}
"#;
    let typedef = r#"
pub fn Configure(name: Option<string>) -> ()
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cfg", typedef)]);
}

#[test]
fn interop_pointer_scalar_param_none() {
    let input = r#"
import "go:example.com/cfg"

fn main() {
  cfg.Configure(None)
}
"#;
    let typedef = r#"
pub fn Configure(name: Option<string>) -> ()
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cfg", typedef)]);
}

#[test]
fn interop_struct_field_read_option_string_match() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let bucket = aws.Bucket { .. }
  match bucket.Name {
    Some(name) => { let _ = name },
    None => {},
  }
}
"#;
    let typedef = r#"
pub struct Bucket {
  pub Name: Option<string>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_read_option_int32_let_binding() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let input = aws.ListInput { .. }
  let n = input.MaxItems
  let _ = n
}
"#;
    let typedef = r#"
pub struct ListInput {
  pub MaxItems: Option<int32>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_read_option_string_in_loop() {
    let input = r#"
import "go:example.com/aws"
import "go:fmt"

fn main() {
  let buckets: Slice<aws.Bucket> = []
  for bucket in buckets {
    match bucket.Name {
      Some(name) => fmt.Println(name),
      None => {},
    }
  }
}
"#;
    let typedef = r#"
pub struct Bucket {
  pub Name: Option<string>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_read_slice_option_string_iter() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let b = aws.Bucket { .. }
  for tag in b.Tags {
    match tag {
      Some(v) => { let _ = v },
      None => {},
    }
  }
}
"#;
    let typedef = r#"
pub struct Bucket {
  pub Tags: Slice<Option<string>>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_read_array_option_pointer_index() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let b = aws.Bucket { .. }
  let slots = b.Slots
  match slots[0] {
    Some(v) => { let _ = v },
    None => {},
  }
}
"#;
    let typedef = r#"
pub struct Node {
  pub Value: int,
}

pub struct Bucket {
  pub Slots: Array<Option<Ref<Node>>, 2>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_assign_array_option_pointer() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let n = aws.Node { .. }
  let mut b = aws.Bucket { .. }
  b.Slots = [Some(&n), None]
  let _ = b
}
"#;
    let typedef = r#"
pub struct Node {
  pub Value: int,
}

pub struct Bucket {
  pub Slots: Array<Option<Ref<Node>>, 2>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_read_map_option_string_index() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let b = aws.Bucket { .. }
  match b.Annotations["k"] {
    Some(v) => { let _ = v },
    None => {},
  }
}
"#;
    let typedef = r#"
pub struct Bucket {
  pub Annotations: Map<string, Option<string>>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_assign_option_string() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let mut b = aws.Bucket { .. }
  b.Name = Some("hi")
}
"#;
    let typedef = r#"
pub struct Bucket {
  pub Name: Option<string>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_struct_field_assign_option_int32() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let mut b = aws.ListInput { .. }
  b.MaxItems = Some(5)
  b.MaxItems = None
}
"#;
    let typedef = r#"
pub struct ListInput {
  pub MaxItems: Option<int32>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_nullable_field_read_through_go_struct_alias_wraps() {
    let input = r#"
import "go:flag"

type MyFlag = flag.Flag

fn main() {
  let f: MyFlag = flag.Flag { .. }
  let v = f.Value
  match v {
    Some(x) => { let _ = x },
    None => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_field_assign_through_go_struct_alias_unwraps() {
    let input = r#"
import "go:flag"

type MyFlag = flag.Flag

fn main() {
  let mut f: MyFlag = flag.Flag { .. }
  f.Value = None
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_collection_field_read_through_go_struct_alias_wraps() {
    let input = r#"
import "go:crypto/x509"
import "go:net/url"

type Cert = x509.Certificate

fn main() {
  let u = url.URL {
    Scheme: "https",
    Host: "example.com",
    ..,
  }
  let cert: Cert = x509.Certificate {
    URIs: [Some(&u)],
    PublicKey: 0,
    ..,
  }
  let urls = cert.URIs
  let first = urls[0]
  match first {
    Some(value) => { let _ = value },
    None => { let _ = 0 },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nullable_collection_field_assign_through_go_struct_alias_unwraps() {
    let input = r#"
import "go:crypto/x509"
import "go:net/url"

type Cert = x509.Certificate

fn main() {
  let u = url.URL {
    Scheme: "https",
    Host: "example.com",
    ..,
  }
  let mut cert: Cert = x509.Certificate {
    PublicKey: 0,
    ..,
  }
  let urls: Slice<Option<Ref<url.URL>>> = [Some(&u)]
  cert.URIs = urls.clone()
  let _ = cert
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_map_alias_value_unwrapped_at_go_struct_literal() {
    let input = r#"
import "go:go/ast"

type Objects = mut Map<string, Option<mut Ref<ast.Object>>>

fn scope() -> ast.Scope {
  let none: Option<int> = None
  let mut obj = ast.Object {
    Kind: ast.Bad,
    Name: "x",
    Decl: none,
    Data: none,
    Type: none,
  }
  let mut objects: Objects = Map.new<string, Option<mut Ref<ast.Object>>>()
  objects["present"] = Some(&obj)
  objects["absent"] = None
  ast.Scope {
    Outer: None,
    Objects: Some(objects.clone()),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_slice_alias_value_unwrapped_at_go_struct_literal() {
    let input = r#"
import "go:crypto/x509"
import "go:net/url"

type URLs = Slice<Option<Ref<url.URL>>>

fn certificate() -> x509.Certificate {
  let u = url.URL {
    Scheme: "https",
    Host: "example.com",
    ..,
  }
  let urls: URLs = [Some(&u), None]
  x509.Certificate {
    URIs: urls.clone(),
    PublicKey: 0,
    ..,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_nested_slice_of_option_unwrapped_at_go_field() {
    let input = r#"
import "go:example.com/cli"

fn group() -> cli.Group {
  let f1 = &cli.Flag { Name: "a", .. }
  let f2 = &cli.Flag { Name: "b", .. }
  cli.Group {
    Flags: [[Some(f1), Some(f2)]],
    ..,
  }
}
"#;
    let typedef = r#"
pub struct Flag {
  pub Name: string,
}

pub struct Group {
  pub Flags: Slice<Slice<Option<Ref<Flag>>>>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cli", typedef)]);
}

#[test]
fn interop_array_of_pointer_options_bridges_go_field_round_trip() {
    let input = r#"
import "go:example.com/arrays"

fn main() {
  let values: Array<Option<int>, 2> = [Some(1), None]
  let container = arrays.Container { Values: values }
  let roundtrip = container.Values
  let _ = roundtrip
}
"#;
    let typedef = r#"
pub struct Container {
  pub Values: Array<Option<int>, 2>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/arrays", typedef)]);
}

#[test]
fn interop_index_write_into_go_pointer_slice_and_array_fields() {
    let input = r#"
import "go:os"
import "go:regexp/syntax"

fn main() {
  let mut attr = os.ProcAttr { Dir: "", Env: [], Files: [Some(os.Stdin), None], Sys: None }
  attr.Files[0] = None
  attr.Files[1] = Some(os.Stderr)
  let Ok(re) = syntax.Parse("a", syntax.Perl) else { panic("parse") }
  let Ok(other) = syntax.Parse("b", syntax.Perl) else { panic("parse") }
  re.Sub0[0] = Some(other)
  if attr.Files[0].is_some() || attr.Files[1].is_none() { panic("slice field write lost") }
  if re.Sub0[0].is_none() { panic("array field write lost") }
  (re.Sub0)[0] = None
  if re.Sub0[0].is_some() { panic("array field reset lost") }
  (attr.Files)[1] = None
  if attr.Files[1].is_some() { panic("parenthesized slice field write lost") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_clone_into_converting_go_field_copies_once() {
    let input = r#"
import "go:os"

fn main() {
  let mut files = [Some(os.Stdin), None]
  let mut attr = os.ProcAttr { Dir: "", Env: [], Files: files.clone(), Sys: None }
  attr.Files = files.clone()
  files[0] = None
  if attr.Files[0].is_none() { panic("field shares the local") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_field_to_go_field_shares_the_go_slice() {
    let input = r#"
import "go:os"

fn main() {
  let mut source = os.ProcAttr { Dir: "", Env: [], Files: [Some(os.Stdin)], Sys: None }
  let copy = os.ProcAttr { Dir: "", Env: [], Files: source.Files, Sys: None }
  if copy.Files[0].is_none() { panic("literal lost the field") }
  let mut target = os.ProcAttr { Dir: "", Env: [], Files: [], Sys: None }
  target.Files = source.Files
  target.Files[0] = None
  if source.Files[0].is_some() { panic("go field to go field copied the slice") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_clone_into_lisette_field_keeps_the_copy() {
    let input = r#"
struct Holder {
  items: mut Slice<Option<int>>,
}

fn main() {
  let mut values = [Some(1)]
  let mut holder = Holder { items: [] }
  holder.items = values.clone()
  let literal = Holder { items: values.clone() }
  values[0] = None
  if holder.items[0].is_none() { panic("assignment dropped the clone") }
  if literal.items[0].is_none() { panic("literal dropped the clone") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_map_with_pointer_option_keys_bridges_go_field_round_trip() {
    let input = r#"
import "go:example.com/maps"

fn main() {
  let mut values = Map.new<Option<int>, string>()
  values[Some(1)] = "one"
  values[None] = "none"
  let container = maps.Container { Values: values.clone() }
  let roundtrip = container.Values
  let _ = roundtrip
}
"#;
    let typedef = r#"
pub struct Container {
  pub Values: Map<Option<int>, string>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/maps", typedef)]);
}

#[test]
fn interop_nested_option_collection_bridges_go_field_round_trip() {
    let input = r#"
import "go:example.com/nested"

fn main() {
  let container = nested.Container { Values: Some([Some(1), None]) }
  let roundtrip = container.Values
  let _ = roundtrip
}
"#;
    let typedef = r#"
pub struct Container {
  pub Values: Option<Slice<Option<int>>>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/nested", typedef)]);
}

#[test]
fn interop_nested_option_collections_bridge_go_returns() {
    let input = r#"
import "go:example.com/nested"

fn main() {
  let values = nested.Values()
  let maybe_values = nested.MaybeValues()
  let _ = values
  let _ = maybe_values
}
"#;
    let typedef = r#"
pub fn Values() -> Slice<Option<int>>
pub fn MaybeValues() -> Option<Slice<Option<int>>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/nested", typedef)]);
}

#[test]
fn interop_go_result_bridges_follow_return_abi() {
    let input = r#"
import "go:example.com/nested"

fn tuple_value() -> (Slice<Option<int>>, int) {
  let (values, count) = nested.Pair()
  (values, count)
}

fn tuple_return() -> (Slice<Option<int>>, int) {
  nested.Pair()
}

fn maybe_value() -> Option<Slice<Option<int>>> {
  let values = nested.MaybeValues()?
  if let Some(again) = nested.MaybeValues() {
    let _ = again
  }
  Some(values)
}

fn maybe_return() -> Option<Slice<Option<int>>> {
  nested.MaybeValues()
}

fn loaded() -> Result<Slice<Option<int>>, error> {
  let values = nested.Load()?
  match nested.Load() {
    Ok(again) => { let _ = again },
    Err(_) => {},
  }
  Ok(values)
}

fn load_return() -> Result<Slice<Option<int>>, error> {
  nested.Load()
}

fn main() {
  let _ = tuple_value()
  let _ = tuple_return()
  let _ = maybe_value()
  let _ = maybe_return()
  let _ = loaded()
  let _ = load_return()
}
"#;
    let typedef = r#"
pub fn Pair() -> (Slice<Option<int>>, int)
pub fn MaybeValues() -> Option<Slice<Option<int>>>
pub fn Load() -> Result<Slice<Option<int>>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/nested", typedef)]);
}

#[test]
fn interop_some_stores_result_fn_in_lowered_abi() {
    let input = r#"
import ext "go:example.com/ext"

fn configure(conf: Ref<ext.Config>) {
  let mut wrapped: Slice<Option<fn(ext.Config) -> Result<ext.Listener, error>>> = []
  for listener in ext.WrapListeners(conf.Listeners) {
    wrapped = wrapped.append(Some(listener))
  }
}
"#;
    let typedef = r#"
pub struct Config {
  pub Listeners: Slice<fn(Config) -> Result<Listener, error>>,
}

pub interface Listener {}

pub fn WrapListeners(listeners: Slice<fn(Config) -> Result<Listener, error>>) -> Slice<fn(Config) -> Result<Listener, error>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_channel_send_stores_result_fn_in_lowered_abi() {
    let input = r#"
import "go:example.com/ext"

fn enqueue(ch: Channel<fn(int) -> Result<string, error>>) {
  let _ = ch.send(ext.MakeParser())
}
"#;
    let typedef = r#"
pub fn MakeParser() -> fn(int) -> Result<string, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_unwrap_or_stores_result_fn_in_lowered_abi() {
    let input = r#"
import "go:example.com/ext"

fn pick(opt: Option<fn(int) -> Result<string, error>>) {
  let _ = opt.unwrap_or(ext.MakeParser())
}
"#;
    let typedef = r#"
pub fn MakeParser() -> fn(int) -> Result<string, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_slice_map_keeps_result_callback_tagged() {
    let input = r#"
import "go:example.com/ext"

fn convert_all(xs: Slice<int>) {
  let _ = xs.map(ext.Parse)
}
"#;
    let typedef = r#"
pub fn Parse(x: int) -> Result<string, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_aliased_native_receiver_wraps_result_callback() {
    let input = r#"
import "go:example.com/ext"

type Ints = Slice<int>

fn convert_all(xs: Ints) {
  let _ = xs.map(ext.Parse)
}
"#;
    let typedef = r#"
pub fn Parse(x: int) -> Result<string, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_aliased_option_receiver_wraps_callback() {
    let input = r#"
import "go:example.com/ext"

type MyOpt = Option<int>

fn use_it(o: MyOpt) {
  let _ = o.and_then(ext.Lookup)
}
"#;
    let typedef = r#"
pub fn Lookup(x: int) -> Option<string>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_collapsed_type_param_call_omits_turbofish() {
    let input = r#"
import "go:slices"
import "go:fmt"

fn main() {
  let buffer = slices.Repeat([0 as byte], 1024)
  let cloned = slices.Clone([1 as int32, 2])
  let pinned = slices.Repeat<byte>([1], 4)
  let largest = slices.Max([3 as byte, 1, 2])
  fmt.Println(buffer.length(), cloned.length(), pinned.length(), largest)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn interop_collapsed_type_param_reconstructs_when_uninferrable() {
    let input = r#"
import "go:slices"
import "go:fmt"

fn apply(f: fn(Slice<byte>) -> Slice<byte>, xs: Slice<byte>) -> Slice<byte> {
  f(xs)
}

fn main() {
  let empty = slices.Concat<byte>()
  let value: fn(Slice<byte>) -> Slice<byte> = slices.Clone
  let out = apply(slices.Clone, empty)
  fmt.Println(empty.length(), value(empty).length(), out.length())
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn interop_collapsed_empty_varargs_reconstructs_type_arg() {
    let input = r#"
import "go:example.com/cat"

fn main() {
  let r: Slice<int> = cat.Cat(1)
}
"#;
    let typedef = r#"
#[go(collapsed_type_params, "T")]
pub fn Cat<T>(n: int, xs: VarArgs<T>) -> Slice<T>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cat", typedef)]);
}

#[test]
fn interop_collapsed_type_param_reconstructs_return_only_param() {
    let input = r#"
import "go:example.com/pick"
import "go:fmt"

fn main() {
  let out = pick.Pick<byte, string>([1])
  fmt.Println(out)
}
"#;
    let typedef = r#"
#[go(collapsed_type_params, "Slice<E>, E, R")]
pub fn Pick<E, R>(s: Slice<E>) -> R
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/pick", typedef)]);
}

#[test]
fn interop_collapsed_array_constraint_call_omits_turbofish() {
    let input = r#"
import "go:example.com/arr"
import "go:fmt"

fn main() {
  let out = arr.Echo4([1, 2, 3, 4])
  fmt.Println(out.length())
}
"#;
    let typedef = r#"
#[go(collapsed_type_params, "Array<E, 4>, E")]
pub fn Echo4<E>(x: Array<E, 4>) -> Array<E, 4>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/arr", typedef)]);
}

#[test]
fn interop_collapsed_array_constraint_reconstructs_when_uninferrable() {
    let input = r#"
import "go:example.com/arr"

fn main() {
  let out = arr.Make4<int>()
  let _ = out
}
"#;
    let typedef = r#"
#[go(collapsed_type_params, "Array<E, 4>, E")]
pub fn Make4<E>() -> Array<E, 4>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/arr", typedef)]);
}

#[test]
fn interop_array_return() {
    let input = r#"
import "go:crypto/sha256"

fn main() {
  let data = "hi" as Slice<byte>
  let hash = sha256.Sum256(data)
  let _ = hash
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_array_return_to_slice() {
    let input = r#"
import "go:crypto/sha256"

fn main() {
  let data = "hi" as Slice<byte>
  let bytes = sha256.Sum256(data).to_slice()
  let _ = bytes
}
"#;
    assert_emit_snapshot!(input);
}
#[test]
fn interop_fn_arg_slice_option_string() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Use([Some("hi"), None])
}
"#;
    let typedef = r#"
pub fn Use(xs: Slice<Option<string>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_arg_map_option_string() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let mut xs = Map.new<string, Option<string>>()
  xs["k"] = Some("hi")
  xs["gone"] = None
  aws.Use(xs)
}
"#;
    let typedef = r#"
pub fn Use(xs: Map<string, Option<string>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_arg_variadic_option_pointer() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let n = aws.Node { .. }
  aws.Use(Some(&n), None)
}
"#;
    let typedef = r#"
pub struct Node {
  pub Value: int,
}

pub fn Use(xs: VarArgs<Option<Ref<Node>>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_arg_spread_variadic_option_pointer() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let n = aws.Node { .. }
  let xs = [Some(&n), None]
  aws.Use(xs...)
}
"#;
    let typedef = r#"
pub struct Node {
  pub Value: int,
}

pub fn Use(xs: VarArgs<Option<Ref<Node>>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_return_slice_option_string() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  for x in aws.Make() {
    match x {
      Some(v) => { let _ = v },
      None => {},
    }
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<string>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_value_slice_option_return() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  let f = aws.Make
  for x in f() {
    match x {
      Some(v) => fmt.Println(v),
      None => fmt.Println("none"),
    }
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<string>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_value_result_slice_option_return() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  let f = aws.Make
  match f() {
    Ok(xs) => {
      for x in xs {
        match x {
          Some(v) => fmt.Println(v),
          None => fmt.Println("none"),
        }
      }
    },
    Err(e) => { let _ = e },
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Result<Slice<Option<string>>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_result_slice_option_return() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  match aws.Make() {
    Ok(xs) => {
      for x in xs {
        match x {
          Some(v) => fmt.Println(v),
          None => fmt.Println("none"),
        }
      }
    },
    Err(e) => { let _ = e },
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Result<Slice<Option<string>>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_propagate_slice_option_return() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn run() -> Result<(), error> {
  let xs = aws.Make()?
  for x in xs {
    match x {
      Some(v) => fmt.Println(v),
      None => fmt.Println("none"),
    }
  }
  Ok(())
}

fn main() {
  let _ = run()
}
"#;
    let typedef = r#"
pub fn Make() -> Result<Slice<Option<string>>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_comma_ok_slice_option_return() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  match aws.Fetch() {
    Some(xs) => {
      for x in xs {
        match x {
          Some(v) => fmt.Println(v),
          None => fmt.Println("none"),
        }
      }
    },
    None => fmt.Println("missing"),
  }
}
"#;
    let typedef = r#"
#[go(comma_ok)]
pub fn Fetch() -> Option<Slice<Option<string>>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_tuple_slice_option_slot() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  let (xs, n) = aws.Make()
  fmt.Println(n)
  for x in xs {
    match x {
      Some(v) => fmt.Println(v),
      None => fmt.Println("none"),
    }
  }
}
"#;
    let typedef = r#"
pub fn Make() -> (Slice<Option<string>>, int)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_value_result_let_call() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  let f = aws.Make
  let r = f()
  match r {
    Ok(xs) => {
      for x in xs {
        match x {
          Some(v) => fmt.Println(v),
          None => fmt.Println("none"),
        }
      }
    },
    Err(e) => { let _ = e },
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Result<Slice<Option<string>>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_value_partial_slice_option() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  let f = aws.Read
  match f() {
    Ok(xs) => fmt.Println("ok", Slice.length(xs)),
    Both(xs, e) => fmt.Println("both", Slice.length(xs), e),
    Err(e) => fmt.Println("err", e),
  }
}
"#;
    let typedef = r#"
pub fn Read() -> Partial<Slice<Option<string>>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn fused_selective_partial_err_checks_nilable_value() {
    let input = r#"
import "go:fmt"
import "go:example.com/aws"

fn main() {
  match aws.Read() {
    Partial.Err(e) => fmt.Println("err", e),
    _ => {},
  }
}
"#;
    let typedef = r#"
pub fn Read() -> Partial<Slice<byte>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn selective_partial_err_sentinel_falls_back_to_tagged_match() {
    let input = r#"
import "go:example.com/aws"
import "go:io"

fn main() {
  match aws.Read() {
    Partial.Err(io.EOF) => panic("empty"),
    _ => {},
  }
}
"#;
    let typedef = r#"
pub fn Read() -> Partial<Slice<byte>, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn selective_partial_empty_interface_arms_do_not_import_prelude() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  if let Partial.Err(_) = aws.Read() {}
}
"#;
    let typedef = r#"
pub interface Item {}
pub fn Read() -> Partial<Item, error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_lisette_result_slice_option_let() {
    let input = r#"
import "go:fmt"

fn make() -> Result<Slice<Option<string>>, error> {
  Ok([Some("hi"), None])
}

fn main() {
  let r = make()
  match r {
    Ok(xs) => {
      for x in xs {
        match x {
          Some(v) => fmt.Println(v),
          None => fmt.Println("none"),
        }
      }
    },
    Err(e) => { let _ = e },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_fn_into_go_callback_param() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Use(aws.Make)
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<string>>

pub fn Use(f: fn() -> Slice<Option<string>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_go_fn_into_go_callback_param_result() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Use(aws.Make)
}
"#;
    let typedef = r#"
pub fn Make() -> Result<Slice<Option<string>>, error>

pub fn Use(f: fn() -> Result<Slice<Option<string>>, error>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_lisette_fn_into_go_callback_param() {
    let input = r#"
import "go:example.com/aws"

fn make_it() -> Slice<Option<string>> {
  [Some("hi"), None]
}

fn main() {
  aws.Use(make_it)
}
"#;
    let typedef = r#"
pub fn Use(f: fn() -> Slice<Option<string>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_lisette_fn_into_go_variadic_callback_param() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.UseOne(Ok)
  aws.UseMany(Ok, Ok)
}
"#;
    let typedef = r#"
pub fn UseOne(f: fn(int) -> Result<int, error>)

pub fn UseMany(fs: VarArgs<fn(int) -> Result<int, error>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_lisette_fn_slice_spread_into_go_variadic_callback_param() {
    let input = r#"
import "go:example.com/aws"
import "go:fmt"

fn double(x: int) -> Result<int, error> {
  if x < 0 { return Err(fmt.Errorf("neg")) }
  Ok(x * 2)
}

fn main() {
  let fs: Slice<fn(int) -> Result<int, error>> = [double, Ok]
  aws.UseMany(fs...)
}
"#;
    let typedef = r#"
pub fn UseMany(fs: VarArgs<fn(int) -> Result<int, error>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_go_variadic_callback_local_with_arguments_and_spread() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let fs: Slice<fn(int) -> Result<int, error>> = [Ok]
  let use_many = aws.UseMany
  use_many(Ok, fs...)
}
"#;
    let typedef = r#"
pub fn UseMany(fs: VarArgs<fn(int) -> Result<int, error>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_go_variadic_callback_function_as_lisette_value() {
    let input = r#"
import "go:example.com/aws"

fn apply(use_many: fn(VarArgs<fn(int) -> Result<int, error>>)) {
  use_many(Ok)
}

fn main() {
  apply(aws.UseMany)
}
"#;
    let typedef = r#"
pub fn UseMany(fs: VarArgs<fn(int) -> Result<int, error>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_closure_into_go_flattened_result_with_nilable_element() {
    let input = r#"
import "go:example.com/aws"
import "go:errors"

fn main() {
  aws.Use(|n| {
    if n < 0 {
      return Err(errors.New("negative"))
    }
    let v = n
    Ok((Some(&v), n))
  })
}
"#;
    let typedef = r#"
pub fn Use(f: fn(int) -> Result<(Option<Ref<int>>, int), error>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_go_fn_into_lisette_fn_param() {
    let input = r#"
import "go:example.com/aws"

fn apply(f: fn() -> Slice<Option<string>>) -> Slice<Option<string>> {
  f()
}

fn main() {
  let xs = apply(aws.Make)
  for x in xs {
    match x {
      Some(v) => { let _ = v },
      None => {},
    }
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<string>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_go_return_into_go_param() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Use(aws.Make())
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<int>>

pub fn Use(xs: Slice<Option<int>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_go_return_spread_into_go_variadic() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Use(aws.Make()...)
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<int>>

pub fn Use(xs: VarArgs<Option<int>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_fn_value_tuple_nested_option_slot() {
    let input = r#"
import "go:example.com/aws"

fn apply(f: fn() -> (Option<Slice<Option<string>>>, int)) -> (Option<Slice<Option<string>>>, int) {
  f()
}

fn main() {
  let (xs, n) = apply(aws.Make)
  let _ = n
  match xs {
    Some(inner) => { for x in inner { let _ = x } },
    None => {},
  }
}
"#;
    let typedef = r#"
pub fn Make() -> (Option<Slice<Option<string>>>, int)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_discarded_collection_return() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Make()
}
"#;
    let typedef = r#"
pub fn Make() -> Slice<Option<string>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_lisette_tuple_nested_option_slot() {
    let input = r#"
fn make() -> (Option<Slice<Option<string>>>, int) {
  (Some([Some("hi"), None]), 7)
}

fn main() {
  let t = make()
  let (xs, n) = t
  let _ = n
  match xs {
    Some(inner) => { for x in inner { let _ = x } },
    None => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_nested_option_return() {
    let input = r#"
fn make() -> Option<Slice<Option<string>>> {
  Some([Some("hi"), None])
}

fn use_it(o: Option<Slice<Option<string>>>) {
  match o {
    Some(inner) => { for x in inner { let _ = x } },
    None => {},
  }
}

fn main() {
  use_it(make())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_fn_arg_nested_option_slice() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  aws.Use(Some([Some("hi"), None]))
  aws.Use(None)
}
"#;
    let typedef = r#"
pub fn Use(x: Option<Slice<Option<string>>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_ref_slice_option_return_and_arg() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  let xs = aws.Make()
  aws.Use(xs)
}
"#;
    let typedef = r#"
pub fn Make() -> Ref<Slice<Option<string>>>

pub fn Use(x: Ref<Slice<Option<string>>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_option_ref_slice_option() {
    let input = r#"
import "go:example.com/aws"

fn main() {
  match aws.Make() {
    Some(xs) => aws.Use(Some(xs)),
    None => aws.Use(None),
  }
}
"#;
    let typedef = r#"
pub fn Make() -> Option<Ref<Slice<Option<string>>>>

pub fn Use(x: Option<Ref<Slice<Option<string>>>>)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/aws", typedef)]);
}

#[test]
fn interop_generic_go_method_no_type_args() {
    let input = r#"
import "go:example.com/ttl"

fn main() {
  let cache = ttl.New<string, int>()
  let _ = cache.Get("key")
  cache.Set("key", 1, ttl.DefaultTTL)
}
"#;
    let typedef = r#"
pub type Duration = int64

pub const DefaultTTL: Duration = 0

pub type Cache<K: Comparable, V>

pub fn New<K: Comparable, V>() -> Ref<Cache<K, V>>

impl<K: Comparable, V> Cache<K, V> {
  fn Get(self: Ref<Cache<K, V>>, key: K) -> V
  fn Set(self: Ref<Cache<K, V>>, key: K, value: V, ttl: Duration)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ttl", typedef)]);
}

#[test]
fn interop_nilable_map_return() {
    let input = r#"
import "go:example.com/reg"

fn main() {
  match reg.Registry(true) {
    Some(m) => { let _ = m.length() },
    None => { let _ = 0 },
  }
}
"#;
    let typedef = r#"
pub fn Registry(enabled: bool) -> Option<Map<string, int>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/reg", typedef)]);
}

#[test]
fn interop_nilable_channel_return() {
    let input = r#"
import "go:example.com/reg"

fn main() {
  match reg.Events() {
    Some(ch) => { let _ = ch.receive() },
    None => { let _ = 0 },
  }
}
"#;
    let typedef = r#"
pub fn Events() -> Option<Channel<int>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/reg", typedef)]);
}

#[test]
fn interop_zero_struct_channel_fields_keep_go_blocking() {
    let input = r#"
import "go:example.com/nilchan"

fn main() {
  let box = nilchan.Empty()
  let _ = box.Tx.send(1)
  let _ = box.Ch.receive()
  for _ in box.Rx {}
}
"#;
    let typedef = r#"
pub fn Empty() -> Box

pub struct Box {
  pub Rx: Receiver<int>,
  pub Tx: Sender<int>,
  pub Ch: Channel<int>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/nilchan", typedef)]);
}

#[test]
fn interop_comma_ok_map_return_keeps_bool() {
    let input = r#"
import "go:example.com/reg"

fn main() {
  match reg.Lookup("a") {
    Some(m) => { let _ = m.length() },
    None => { let _ = 0 },
  }
}
"#;
    let typedef = r#"
#[go(comma_ok)]
pub fn Lookup(key: string) -> Option<Map<string, int>>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/reg", typedef)]);
}

#[test]
fn interop_nilable_return_through_chained_newtypes() {
    let input = r#"
import "go:example.com/reg"

fn main() {
  match reg.Lookup() {
    Some(idx) => { let _ = idx },
    None => { let _ = 0 },
  }
}
"#;
    let typedef = r#"
pub struct Table(Map<string, int>)

pub struct Index(Table)

pub fn Lookup() -> Option<Index>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/reg", typedef)]);
}

#[test]
fn interop_go_newtype_underlying_value_read() {
    let input = r#"
import "go:example.com/query"

fn main() {
  let values = query.Parse()
  let raw = values.0
  let copied = query.Values(values.0.clone())
  let count = values.0.length()
  let _ = raw
  let _ = copied
  let _ = count
  let handler = query.Handler()
  let callback = handler.0
  callback(1)
}
"#;
    let typedef = r#"
pub struct Values(mut Map<string, mut Slice<string>>)

pub struct HandlerFunc(fn(int) -> ())

pub fn Parse() -> Values

pub fn Handler() -> HandlerFunc
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/query", typedef)]);
}

#[test]
fn interop_go_newtype_over_nilable_pointer() {
    let input = r#"
import "go:fmt"
import "go:example.com/ptr"

fn main() {
  let handle = ptr.Get()
  fmt.Println(handle.0.is_some())
  let ptr.Handle(node) = ptr.Get()
  fmt.Println(node.is_some())
}
"#;
    let typedef = r#"
pub struct Node {}

pub struct Handle(Option<Ref<Node>>)

pub fn Get() -> Handle
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ptr", typedef)]);
}

#[test]
fn interop_go_newtype_patterns_bind_the_field() {
    let input = r#"
import "go:fmt"
import "go:example.com/query"

fn main() {
  let query.HandlerFunc(callback) = query.Handler()
  callback(1)
  match query.Handler() {
    query.HandlerFunc(f) => f(2),
  }
  let query.Lookup(found) = query.Find()
  fmt.Println(found.is_some())
}
"#;
    let typedef = r#"
pub struct HandlerFunc(fn(int) -> ())

pub struct Lookup(Option<int>)

pub fn Handler() -> HandlerFunc

pub fn Find() -> Lookup
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/query", typedef)]);
}

#[test]
fn interop_promoted_nullable_field_wraps_option() {
    let input = r#"
import "go:errors"
import "go:example.com/promoted"

fn handler(client: Ref<promoted.Client>) -> Result<promoted.Handler, error> {
  client.Handler.ok_or_else(|| errors.New("handler is unavailable"))
}

fn group(client: Ref<promoted.Client>) -> Result<Ref<promoted.Group>, error> {
  client.Group.ok_or_else(|| errors.New("group is unavailable"))
}
"#;
    let typedef = r#"
pub type Handler = fn()

pub struct Group {}

pub struct API {
  pub Handler: Option<Handler>,
  pub Group: Option<Ref<Group>>,
}

pub struct Client {
  embed mut Ref<API>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/promoted", typedef)]);
}

#[test]
fn interop_twice_promoted_nullable_field_wraps_option() {
    let input = r#"
import "go:errors"
import "go:example.com/promoted"

fn group(client: Ref<promoted.Client>) -> Result<Ref<promoted.Group>, error> {
  client.Group.ok_or_else(|| errors.New("group is unavailable"))
}
"#;
    let typedef = r#"
pub struct Group {}

pub struct API {
  pub Group: Option<Ref<Group>>,
}

pub struct Base {
  embed mut Ref<API>,
}

pub struct Client {
  embed mut Base,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/promoted", typedef)]);
}

#[test]
fn interop_promoted_nullable_field_write_unwraps_option() {
    let input = r#"
import "go:example.com/promoted"

fn clear(client: mut Ref<promoted.Client>) {
  client.Group = None
}
"#;
    let typedef = r#"
pub struct Group {}

pub struct API {
  pub Group: Option<mut Ref<Group>>,
}

pub struct Client {
  embed mut Ref<API>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/promoted", typedef)]);
}

#[test]
fn interop_promoted_nullable_field_round_trip() {
    let input = r#"
import "go:errors"
import "go:fmt"
import "go:text/template"
import "go:text/template/parse"

fn root(t: mut Ref<template.Template>) -> Result<mut Ref<parse.ListNode>, error> {
  t.Root.ok_or_else(|| errors.New("root is unavailable"))
}

fn main() {
  let mut t = template.New("greeting")
  match t.Parse("hello {{.}}") {
    Ok(parsed) => {
      match root(parsed) {
        Ok(_) => fmt.Println("root is available"),
        Err(e) => fmt.Println("error", e),
      }
      parsed.Root = None
      match root(parsed) {
        Ok(_) => fmt.Println("root is available"),
        Err(e) => fmt.Println("error", e),
      }
    },
    Err(e) => fmt.Println("parse failed", e),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_promoted_nullable_field_shadowed_by_direct_field() {
    let input = r#"
import "go:example.com/promoted"

fn group(client: Ref<promoted.Client>) -> promoted.Group {
  client.Group
}
"#;
    let typedef = r#"
pub struct Group {}

pub struct API {
  pub Group: Option<Ref<Group>>,
}

pub struct Client {
  embed mut Ref<API>,
  pub Group: Group,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/promoted", typedef)]);
}

#[test]
fn interop_promoted_nullable_field_shadowed_by_method() {
    let input = r#"
import "go:example.com/promoted"

fn group(client: Ref<promoted.Client>) -> Option<Ref<promoted.Group>> {
  client.Group()
}
"#;
    let typedef = r#"
pub struct Group {}

pub struct API {
  pub Group: Option<Ref<Group>>,
}

pub struct Client {
  embed mut Ref<API>,
}

impl Client {
  fn Group(self: Ref<Client>) -> Option<Ref<Group>>
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/promoted", typedef)]);
}

#[test]
fn interop_go_fn_value_with_tuple_error_result_forwards_to_go_callback_param() {
    let input = r#"
import "go:bufio"
import "go:fmt"
import "go:strings"

fn main() {
  let mut scanner = bufio.NewScanner(strings.NewReader("one two three"))
  scanner.Split(bufio.ScanWords)
  let mut count = 0
  while scanner.Scan() {
    count += 1
  }
  fmt.Println(count)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_closure_with_tuple_error_result_flattens_for_go_callback_param() {
    let input = r#"
import "go:bufio"
import "go:fmt"
import "go:strings"

fn main() {
  let mut forwarded = bufio.NewScanner(strings.NewReader("one two three"))
  forwarded.Split(|data, at_eof| bufio.ScanWords(data, at_eof))
  let mut count = 0
  while forwarded.Scan() {
    count += 1
  }
  fmt.Println(count)

  let mut rebuilt = bufio.NewScanner(strings.NewReader("four five"))
  rebuilt.Split(|data, at_eof| {
    let (advance, token) = bufio.ScanWords(data, at_eof)?
    Ok((advance, token))
  })
  let mut words = 0
  while rebuilt.Scan() {
    words += 1
  }
  fmt.Println(words)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_value_with_tuple_error_result_adapts_to_go_callback_param() {
    let input = r#"
import "go:bufio"
import "go:fmt"
import "go:strings"

fn split_words(data: Slice<byte>, at_eof: bool) -> Result<(int, Slice<byte>), error> {
  bufio.ScanWords(data, at_eof)
}

fn count(input: string, split: bufio.SplitFunc) -> int {
  let mut scanner = bufio.NewScanner(strings.NewReader(input))
  scanner.Split(split)
  let mut n = 0
  while scanner.Scan() {
    n += 1
  }
  n
}

fn main() {
  fmt.Println(count("one two three", split_words))
  fmt.Println(count("four five", bufio.ScanWords))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_value_binds_to_annotated_go_fn_type() {
    let input = r#"
import "go:bufio"

fn split_words(data: mut Slice<byte>, at_eof: bool) -> Result<(int, Slice<byte>), error> {
  bufio.ScanWords(data, at_eof)
}

fn main() {
  let annotated: bufio.SplitFunc = split_words
  let forwarded: bufio.SplitFunc = bufio.ScanWords
  let literal: bufio.SplitFunc = |data, at_eof| bufio.ScanWords(data, at_eof)
  let _ = annotated
  let _ = forwarded
  let _ = literal
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_value_binds_to_annotated_go_fn_type_through_block() {
    let input = r#"
import "go:bufio"

fn split_words(data: mut Slice<byte>, at_eof: bool) -> Result<(int, Slice<byte>), error> {
  bufio.ScanWords(data, at_eof)
}

fn main() {
  let annotated: bufio.SplitFunc = { split_words }
  let staged: bufio.SplitFunc = {
    let f = split_words
    f
  }
  let literal: bufio.SplitFunc = { |data, at_eof| bufio.ScanWords(data, at_eof) }
  let _ = annotated
  let _ = staged
  let _ = literal
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_value_reaches_go_fn_type_through_prelude_methods() {
    let input = r#"
import "go:bufio"

fn split_words(data: mut Slice<byte>, at_eof: bool) -> Result<(int, Slice<byte>), error> {
  bufio.ScanWords(data, at_eof)
}

fn main() {
  let mut splits: Slice<bufio.SplitFunc> = []
  splits = splits.append(split_words)
  splits = splits.append(|data, at_eof| bufio.ScanWords(data, at_eof))
  let c = Channel.buffered<bufio.SplitFunc>(2)
  let _ = c.send(split_words)
  let _ = c.send(|data, at_eof| bufio.ScanWords(data, at_eof))
  let _ = splits
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_fn_value_converts_between_named_go_fn_types() {
    let input = r#"
import "go:go/ast"
import "go:go/doc"

fn take(f: ast.Filter) -> bool { f("ok") }

fn make() -> doc.Filter { |s: string| s == "ok" }

fn rename(f: ast.Filter) -> doc.Filter { f }

fn from_param(f: doc.Filter) -> bool { take(f) }

type LocalFilter = ast.Filter

fn take_local(f: LocalFilter) -> bool { f("ok") }

struct Holder { f: ast.Filter }

fn main() {
  let local: doc.Filter = |s: string| s == "ok"
  let from_call = make()
  let same: doc.Filter = from_call
  let holder = Holder { f: local }
  let mut assigned: ast.Filter = |s: string| s == "no"
  assigned = local
  let _ = holder.f("ok") && assigned("ok")
  let _ = take(local)
  let _ = take_local(local)
  let _ = take(from_call)
  let _ = take(make())
  let _ = from_param(rename(|s: string| s == "ok"))
  let _ = same
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_value_casts_to_go_fn_type() {
    let input = r#"
import "go:bufio"

fn split_words(data: mut Slice<byte>, at_eof: bool) -> Result<(int, Slice<byte>), error> {
  bufio.ScanWords(data, at_eof)
}

fn main() {
  let _ = split_words as bufio.SplitFunc
  let _ = bufio.ScanWords as bufio.SplitFunc
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_value_reaches_go_fn_type_return_field_and_assignment() {
    let input = r#"
import "go:bufio"

struct Splitter {
  split: bufio.SplitFunc,
}

fn split_words(data: mut Slice<byte>, at_eof: bool) -> Result<(int, Slice<byte>), error> {
  bufio.ScanWords(data, at_eof)
}

fn pick() -> bufio.SplitFunc {
  split_words
}

fn main() {
  let mut assigned: bufio.SplitFunc = bufio.ScanWords
  assigned = split_words
  let holder = Splitter { split: split_words }
  let _ = pick()
  let _ = assigned
  let _ = holder
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_fn_into_tuple_slot_with_nullable_option() {
    let input = r#"
import "go:encoding/pem"

fn apply(f: fn(Slice<byte>) -> (Option<Ref<pem.Block>>, Slice<byte>), data: Slice<byte>) -> bool {
  let (block, _) = f(data)
  block.is_some()
}

fn main() {
  let _ = apply(pem.Decode, [])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_fn_value_wrapper_with_nullable_tuple_slots() {
    let input = r#"
import "go:iter"
import "go:slices"

fn main() {
  let s: Option<iter.Seq<int>> = Some(slices.Values([1, 2, 3]))
  let _ = s.map(iter.Pull)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_fn_into_alias_tuple_slot_with_nullable_option() {
    let input = r#"
import "go:encoding/pem"

type Decoded = (Option<Ref<pem.Block>>, Slice<byte>)

fn apply(f: fn(Slice<byte>) -> Decoded, data: Slice<byte>) -> bool {
  let (block, _) = f(data)
  block.is_some()
}

fn main() {
  let _ = apply(pem.Decode, [])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_function_with_flat_tuple_payload_adapts_each_slot() {
    let input = r#"
import "go:example.com/cb"

fn run() -> Result<int, error> {
  let (f, n) = cb.Callback()?
  let Some(call) = f else { return Ok(n) }
  let a = call()?
  Ok(a + n)
}

fn matched() -> int {
  match cb.Callback() {
    Ok((Some(call), n)) => match call() {
      Ok(a) => a + n,
      Err(_) => -1,
    },
    Ok((None, n)) => n,
    Err(_) => -1,
  }
}

fn main() {
  let _ = run()
  let _ = matched()
}
"#;
    let typedef = r#"
pub fn Callback() -> Result<(Option<fn() -> Result<int, error>>, int), error>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn closure_in_go_function_slot_bridges_pointer_option_slots() {
    let input = r#"
import "go:example.com/cb"

fn named() -> Result<Option<int>, error> {
  Ok(Some(2))
}

fn main() {
  cb.Run(|| Ok(Some(1)))
  cb.Run(named)
  cb.Each(|v| { let _ = v })
}
"#;
    let typedef = r#"
pub fn Run(f: fn() -> Result<Option<int>, error>)
pub fn Each(f: fn(Option<int>))
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn function_value_in_go_function_slot_bridges_pointer_option_slots() {
    let input = r#"
import "go:example.com/cb"

fn named() -> Result<Option<int>, error> {
  Ok(Some(2))
}

fn pass(f: fn() -> Result<Option<int>, error>) {
  cb.Run(f)
}

fn pick() -> fn() -> Result<Option<int>, error> {
  named
}

fn main() {
  let local = named
  cb.Run(local)
  pass(named)
  cb.Run(pick())
  cb.R {}.Run(local)
}
"#;
    let typedef = r#"
pub fn Run(f: fn() -> Result<Option<int>, error>)

pub struct R {}

impl R {
  pub fn Run(self, f: fn() -> Result<Option<int>, error>)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn closure_in_nullable_go_function_field_takes_go_signature() {
    let input = r#"
import "go:errors"
import "go:net/http"

fn check(req: Ref<http.Request>) -> Result<(), error> {
  if req.Method == "" { return Err(errors.New("no method")) }
  Ok(())
}

fn main() {
  let client = http.Client {
    CheckRedirect: Some(|req, _| {
      check(req)?
      Ok(())
    }),
    ..
  }
  let _ = client
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn function_value_adapter_skips_nil_check_for_functions_and_closures() {
    let input = r#"
import "go:example.com/cb"

fn show(v: Option<int>) {
  let _ = v
}

fn pick() -> fn(Option<int>) {
  show
}

fn main() {
  cb.Each(show)
  cb.Each(|v| { let _ = v })
  cb.Each(pick())
}
"#;
    let typedef = r#"
pub fn Each(f: fn(Option<int>))
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cb", typedef)]);
}

#[test]
fn interop_read_only_go_variables_are_readable() {
    let input = r#"
import "go:encoding/binary"
import "go:io"
import "go:net/http"

fn main() {
  let order = binary.LittleEndian
  let _ = order.Uint16([1, 0])
  let body: io.ReadCloser = http.NoBody
  let _ = body.Close()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_constraint_as_bound() {
    let input = r#"
import "go:cmp"

fn largest<T: cmp.Ordered>(a: T, b: T) -> T {
  if a > b { a } else { b }
}

fn main() {
  let _ = largest(1, 2)
  let _ = largest("a", "b")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_go_constraint_alias_as_bound() {
    let input = r#"
import "go:cmp"

type Key = cmp.Ordered

fn smallest<T: Key>(a: T, b: T) -> T {
  if a < b { a } else { b }
}

fn main() {
  let _ = smallest(1, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_option_named_callback_param() {
    let input = r#"
import "go:example.com/lib"
import "go:errors"
import "go:strconv"

fn lookup(path: string) -> Result<string, error> {
  if path == "" {
    return Err(errors.New("empty"))
  }
  Ok(path)
}

fn find(key: string) -> Option<Ref<lib.Item>> {
  if key == "" {
    return None
  }
  Some(&lib.Item { Name: key })
}

fn split(s: string) -> (int, string) {
  (s.length(), s)
}

fn main() {
  let _ = lib.UseLookup(Some(lookup))
  let _ = lib.UseLookup(Some(|p| Ok(p)))
  let _ = lib.UseLookup(None)
  let _ = lib.UseFind(Some(find))
  let _ = lib.UseSplit(Some(split))
  let _ = lib.UseAtoi(Some(strconv.Atoi))
}
"#;
    let typedef = r#"
pub type Lookup = fn(string) -> Result<string, error>
pub type Find = fn(string) -> Option<Ref<Item>>
pub type Split = fn(string) -> (int, string)
pub type Atoi = fn(string) -> Result<int, error>

pub struct Item {
  pub Name: string,
}

pub fn UseLookup(lookup: Option<Lookup>) -> string
pub fn UseFind(find: Option<Find>) -> string
pub fn UseSplit(split: Option<Split>) -> string
pub fn UseAtoi(atoi: Option<Atoi>) -> string
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn interop_option_named_callback_field() {
    let input = r#"
import "go:example.com/lib"
import "go:errors"

fn lookup(path: string) -> Result<string, error> {
  if path == "" {
    return Err(errors.New("empty"))
  }
  Ok(path)
}

fn main() {
  let mut opts = lib.Opts { Lookup: Some(lookup) }
  opts.Lookup = Some(lookup)
  let _ = lib.Run(opts)
}
"#;
    let typedef = r#"
pub type Lookup = fn(string) -> Result<string, error>

pub struct Opts {
  pub Lookup: Option<Lookup>,
}

pub fn Run(opts: Opts) -> string
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn interop_option_named_callback_tuple_return() {
    let input = r#"
import "go:example.com/lib"
import "go:errors"

fn lookup(path: string) -> Result<string, error> {
  if path == "" {
    return Err(errors.New("empty"))
  }
  Ok(path)
}

fn pick(n: int) -> (Option<lib.Lookup>, int) {
  (Some(lookup), n)
}

fn main() {
  let _ = lib.Take(pick)
}
"#;
    let typedef = r#"
pub type Lookup = fn(string) -> Result<string, error>
pub type Picker = fn(int) -> (Option<Lookup>, int)

pub fn Take(p: Picker) -> string
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn interop_option_callback_into_go_importer() {
    let input = r#"
import "go:errors"
import "go:go/importer"
import "go:go/token"
import "go:io"
import "go:strings"

fn refuse(path: string) -> Result<io.ReadCloser, error> {
  Err(errors.New("refused " + path))
}

fn main() {
  let fset = token.NewFileSet()
  let Some(custom) = importer.ForCompiler(fset, "gc", Some(refuse)) else {
    panic("no gc importer")
  }
  match custom.Import("fmt") {
    Ok(_) => panic("custom lookup was not used"),
    Err(e) => {
      if !strings.Contains(e.Error(), "refused fmt") {
        panic(e.Error())
      }
    },
  }
  let Some(source) = importer.ForCompiler(fset, "source", None) else {
    panic("no source importer")
  }
  let Ok(_) = source.Import("errors") else {
    panic("source import")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_option_scalar_out_param_receives_write() {
    let input = r#"
import "go:os/exec"
import "go:syscall"

fn main() {
  let mut cmd = exec.Command("sh", "-c", "exit 3")
  let Ok(_) = cmd.Start() else {
    panic("start")
  }
  let Some(process) = cmd.Process else {
    panic("no process")
  }
  let mut status: syscall.WaitStatus = 0
  let Ok(wpid) = syscall.Wait4(process.Pid, Some(&status), 0, None) else {
    panic("wait")
  }
  if wpid != process.Pid || status.ExitStatus() != 3 {
    panic("wait status")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_callback_call_result_into_go_variable_and_field_converts_once() {
    let input = r#"
import "go:flag"
import "go:sync"

fn usage() -> fn() {
  || {}
}

fn main() {
  flag.Usage = sync.OnceFunc(|| {})
  flag.Usage = usage()
  let mut fs = flag.NewFlagSet("demo", flag.ContinueOnError)
  fs.Usage = Some(sync.OnceFunc(|| {}))
  fs.Usage = Some(usage())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_binding_of_go_callback_keeps_go_form() {
    let input = r#"
import "go:flag"
import "go:fmt"
import "go:strconv"
import "go:sync"

fn run(cb: fn()) { cb() }

fn apply(f: fn(string) -> Result<int, error>) -> bool { f("1").is_ok() }

fn main() {
  let usage = sync.OnceFunc(|| {})
  flag.Usage = usage
  run(usage)
  let parse = strconv.Atoi
  match parse("2") {
    Ok(n) => fmt.Println(n),
    Err(e) => fmt.Println(e),
  }
  fmt.Println(apply(parse))
  let stored: Unknown = parse
  fmt.Println(stored)
  let typed: fn(string) -> Result<int, error> = strconv.Atoi
  fmt.Println(typed("3"))
  let mut changing: fn(string) -> Result<int, error> = strconv.Atoi
  changing = |s| Ok(s.length())
  fmt.Println(changing("44"))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_branch_join_into_go_function_slot_takes_go_form() {
    let input = r#"
import "go:flag"
import "go:fmt"
import "go:net/http"
import "go:sync"

fn first() { fmt.Println("first") }

fn other() {}

fn main() {
  let verbose = flag.Args().length() > 0
  flag.Usage = if verbose { || fmt.Println("verbose") } else { other }
  let once = sync.OnceFunc(|| {})
  flag.Usage = match verbose {
    true => once,
    false => other,
  }
  let chosen = if verbose { first } else { other }
  flag.Usage = chosen
  let _ = pick(verbose)
}

fn pick(verbose: bool) -> http.HandlerFunc {
  if verbose { |_, r| fmt.Println(r.URL) } else { |_, _| {} }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_named_fn_passes_to_go_fn_slot_directly() {
    let input = r#"
import "go:flag"
import "go:strings"

type Visit = fn(mut Ref<flag.Flag>) -> ()

fn reset(f: mut Ref<flag.Flag>) {
  if let Some(v) = f.Value { let _ = v.Set(f.DefValue) }
}

fn bump(f: mut Ref<flag.Flag>) {
  if let Some(v) = f.Value { let _ = v.Set("7") }
}

fn is_comma(r: rune) -> bool {
  r == ','
}

fn test() {
  let mut fs = flag.NewFlagSet("demo", flag.ContinueOnError)
  let n = fs.Int("n", 1, "count")
  fs.VisitAll(bump)
  if n.* != 7 { panic("the named function should run for each flag") }
  fs.VisitAll(reset as Visit)
  if n.* != 1 { panic("the cast function should run for each flag") }
  let parts = strings.FieldsFunc("a,b,,c", is_comma)
  if parts.length() != 3 { panic("the predicate should split on commas") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_function_field_read_bridges_nullable_result_payload() {
    let input = r#"
import "go:example.com/ext"

fn resolve(t: ext.Transport) -> Result<Option<Ref<ext.Proxy>>, error> {
  let Some(proxy) = t.Proxy else {
    return Ok(None)
  }
  proxy(1)
}
"#;
    let typedef = r#"
pub struct Proxy {}

pub struct Transport {
  pub Proxy: Option<fn(int) -> Result<Option<Ref<Proxy>>, error>>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ext", typedef)]);
}

#[test]
fn interop_ast_visitor_receives_none_after_children() {
    let input = r#"
import "go:go/ast"

struct Counter { nodes: int, ends: int }

impl Counter {
  fn Visit(self: mut Ref<Counter>, node: Option<ast.Node>) -> Option<ast.Visitor> {
    match node {
      Some(_) => self.nodes += 1,
      None => self.ends += 1,
    }
    Some(self)
  }
}

fn main() {
  let mut counter = Counter { nodes: 0, ends: 0 }
  ast.Walk(&counter, ast.NewIdent("x"))
  if counter.nodes != 1 || counter.ends != 1 { panic("visitor did not see the end of the children") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_ast_visitor_adapter_peels_aliased_parameter() {
    let input = r#"
import "go:go/ast"

type MaybeNode = Option<ast.Node>

struct Counter { nodes: int, ends: int }

impl Counter {
  fn Visit(self: mut Ref<Counter>, node: MaybeNode) -> Option<ast.Visitor> {
    match node {
      Some(_) => self.nodes += 1,
      None => self.ends += 1,
    }
    Some(self)
  }
}

fn main() {
  let mut counter = Counter { nodes: 0, ends: 0 }
  ast.Walk(&counter, ast.NewIdent("x"))
  if counter.nodes != 1 || counter.ends != 1 { panic("visitor did not see the end of the children") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_proxy_callback_bridges_optional_url() {
    let input = r#"
import "go:net/http"
import "go:net/url"

fn main() {
  let Ok(req) = http.NewRequest("GET", "http://localhost", None) else { panic("request") }
  let Ok(None) = http.ProxyFromEnvironment(req) else { panic("localhost is never proxied") }

  let env = http.Transport { Proxy: Some(http.ProxyFromEnvironment), .. }
  let Some(proxy) = env.Proxy else { panic("no environment callback") }
  let Ok(None) = proxy(req) else { panic("environment callback found a proxy") }

  let none = http.Transport { Proxy: Some(|_| Ok(None)), .. }
  let Some(proxy) = none.Proxy else { panic("no closure callback") }
  let Ok(None) = proxy(req) else { panic("closure callback lost None") }

  let Ok(u) = url.Parse("http://proxy.example:8080") else { panic("url") }
  let fixed = http.Transport { Proxy: http.ProxyURL(u), .. }
  let Some(proxy) = fixed.Proxy else { panic("no fixed callback") }
  let Ok(Some(found)) = proxy(req) else { panic("fixed callback lost the url") }
  if found.String() != "http://proxy.example:8080" { panic("fixed callback changed the url") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nullable_function_wrapper_returns_constructor_directly() {
    let go = emit(
        r#"
import "go:flag"
fn lookup() -> fn(string) -> Option<Ref<flag.Flag>> { flag.Lookup }
"#,
    )
    .go_code();
    assert!(
        go.contains("return lisette.OptionFromNilable[*flag.Flag](raw, raw == nil)"),
        "{go}"
    );
}

#[test]
fn interop_lisette_closure_converted_to_go_named_function_type() {
    let input = r#"
import "go:fmt"
import "go:net/http"

fn handler(n: int) -> http.Handler {
  http.HandlerFunc(|w: http.ResponseWriter, r: Ref<http.Request>| {
    fmt.Println(n)
  })
}

fn main() {
  let _ = handler(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lisette_closure_with_option_parameters_converted_to_go_function_type() {
    let input = r#"
import "go:fmt"
import "go:io/fs"
import "go:path/filepath"

fn walker(n: int) -> filepath.WalkFunc {
  filepath.WalkFunc(|p: string, info: Option<fs.FileInfo>, err: Option<error>| -> Result<(), error> {
    fmt.Println(n, p, info.is_some(), err.is_none())
    Ok(())
  })
}

fn main() {
  let w = walker(1)
  let _ = filepath.Walk(".", w)
}
"#;
    assert_emit_snapshot!(input);
}

const NAMED_FUNC_VAR_TYPEDEF: &str = r#"
pub type Handler = fn(string) -> Result<string, error>
pub type Lookup = fn(string) -> Option<Ref<int>>

pub var Primary: Handler
pub var Find: Lookup
"#;

#[test]
fn go_variable_of_named_function_type_lowers_its_results() {
    let input = r#"
import "go:fmt"
import h "go:example.com/h"

fn call(f: fn(string) -> Result<string, error>) -> bool { f("z").is_ok() }

fn find(f: fn(string) -> Option<Ref<int>>) -> bool { f("k").is_some() }

fn main() {
  let f = h.Primary
  let r = f("y")
  let g = h.Find
  match g("k") {
    Some(n) => fmt.Println(n.*),
    None => fmt.Println("none"),
  }
  fmt.Println(r.is_ok(), call(h.Primary), find(h.Find), call(f), find(g))
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/h", NAMED_FUNC_VAR_TYPEDEF)]);
}

#[test]
fn go_variable_of_named_function_type_called_directly() {
    let input = r#"
import "go:fmt"
import h "go:example.com/h"

fn main() {
  let r = h.Primary("x")
  let n = h.Find("k")
  fmt.Println(r.is_ok(), n.is_some())
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/h", NAMED_FUNC_VAR_TYPEDEF)]);
}

#[test]
fn conversion_through_aliases_of_go_named_function_type() {
    let input = r#"
import "go:fmt"
import "go:net/http"

type Handler = http.HandlerFunc
type Route = Handler

fn main() {
  let h = |_w: http.ResponseWriter, _r: Ref<http.Request>| {
    let _ = fmt.Println("hi")
  }
  let a = Handler(h)
  let b = Route(h)
  fmt.Printf("%T %T\n", a, b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interop_lisette_fn_values_into_go_variadic_any_keep_go_results() {
    let input = r#"
import "go:fmt"
import "go:strconv"

fn get() -> Result<int, error> { Ok(1) }

fn opt() -> Option<int> { Some(1) }

fn main() {
  fmt.Printf("%T %T\n", get, opt)
  fmt.Printf("%T\n", |s: string| strconv.Atoi(s + ""))
}
"#;
    assert_emit_snapshot!(input);
}
