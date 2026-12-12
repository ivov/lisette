use crate::_harness::assert_completes_within;
use crate::_harness::infer::checker_errors;
use crate::_harness::infer::has_code;
use crate::_harness::{infer, infer_with_go_typedefs};
use crate::assert_infer_error_snapshot;
use std::time::Duration;

#[test]
fn direct_alias_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut b = a
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn block_tail_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut b = { a }
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn if_tail_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let c = [4]
  let mut b = if a.length() > 0 { a } else { c }
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn construction_demotes_write_refused() {
    infer(
        r#"struct Box2 { items: mut Slice<int> }
fn main() {
  let a = [1, 2, 3]
  let mut boxed = Box2 { items: a }
  boxed.items[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn tuple_component_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut pair = (a, 0)
  pair.0[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn slice_literal_element_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut b = [a]
  b[0][0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn projection_argument_refused() {
    infer(
        r#"import "go:slices"
struct Holder2 { items: mut Slice<int> }
fn main() {
  let s = Holder2 { items: [3, 1, 2] }
  slices.Sort(s.items)
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn subslice_binds_write_refused() {
    infer(
        r#"fn main() {
  let data = [1, 2, 3, 4]
  let mut rest = data[1..]
  rest = rest[1..]
  rest[0] = 9
  let _ = data
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn for_element_write_refused() {
    infer(
        r#"fn main() {
  let outer = [[1], [2]]
  for row in outer {
    row[0] = 9
  }
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

// Writes that used to slip through, now refused at the write or the store.

#[test]
fn spread_demotes_write_refused() {
    infer(
        r#"struct Box2 { items: mut Slice<int>, n: int }
fn main() {
  let orig = Box2 { items: [1], n: 1 }
  let mut b = Box2 { n: 5, ..orig }
  b.items[0] = 99
  let _ = orig
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn element_store_needs_writable() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut outer = [[9]]
  outer[0] = a
  let _ = a
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn map_store_needs_writable() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut m = Map.new<string, mut Slice<int>>()
  m["k"] = a
  let _ = a
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn block_local_indirection_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut b = { let x = a  x }
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn match_payload_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let opt = Some(a)
  let mut b = match opt { Some(x) => x, None => [0] }
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn tuple_variant_payload_refused_at_argument() {
    // Deviation from the matrix, recorded there: the tuple-variant
    // constructor checks its payload argument directly.
    infer(
        r#"enum Holder { Tags(mut Slice<string>), Empty }
fn main() {
  let a = ["x"]
  let h = Holder.Tags(a)
  let _ = h
  let _ = a
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn reassign_into_construction_write_refused() {
    infer(
        r#"struct Wrap2 { items: mut Slice<int> }
fn main() {
  let a = [1, 2, 3]
  let mut w = Wrap2 { items: [9] }
  w = Wrap2 { items: a }
  w.items[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn map_from_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut m = Map.from([("k", a)])
  m["k"][0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn struct_variant_payload_write_refused() {
    infer(
        r#"enum Holder { Tags { items: mut Slice<string> }, Empty }
fn main() {
  let a = ["x"]
  let h = Holder.Tags { items: a }
  match h {
    Holder.Tags { items } => { items[0] = "y" },
    Holder.Empty => {},
  }
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn field_store_needs_writable() {
    infer(
        r#"struct Wrap2 { items: mut Slice<int> }
fn main() {
  let a = [1, 2, 3]
  let mut w = Wrap2 { items: [9] }
  w.items = a
  let _ = a
}"#,
    )
    .assert_infer_code("needs_writable");
}

// Level 2 rows, closed by the type travelling through calls.

#[test]
fn identity_return_write_refused() {
    infer(
        r#"fn identity(x: Slice<int>) -> Slice<int> { x }
fn main() {
  let a = [1, 2, 3]
  let mut b = identity(a)
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn subslice_return_write_refused() {
    infer(
        r#"fn head(x: Slice<int>) -> Slice<int> { x[0..2] }
fn main() {
  let a = [1, 2, 3]
  let mut b = head(a)
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn laundered_argument_refused() {
    infer(
        r#"import "go:sort"
fn identity(x: Slice<int>) -> Slice<int> { x }
fn main() {
  let a = [3, 1, 2]
  sort.Ints(identity(a))
  let _ = a
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn receiver_projection_write_refused() {
    infer(
        r#"struct S2 { items: mut Slice<int> }
impl S2 {
  fn view(self) -> Slice<int> { self.items }
}
fn main() {
  let s = S2 { items: [1, 2] }
  let mut x = s.view()
  x[0] = 99
  let _ = s
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn closure_return_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let f = || a
  let mut b = f()
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn reassignment_needs_writable() {
    infer(
        r#"fn identity(x: Slice<int>) -> Slice<int> { x }
fn main() {
  let a = [1, 2, 3]
  let mut b = [1]
  b = identity(a)
  let _ = a
  let _ = b
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn generic_identity_write_refused() {
    infer(
        r#"fn identity<T>(x: T) -> T { x }
fn main() {
  let a = [1, 2, 3]
  let mut b = identity(a)
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn ref_param_store_refused_in_callee() {
    infer(
        r#"struct Wrap2 { items: mut Slice<int> }
fn stash(w: Ref<Wrap2>, v: Slice<int>) {
  w.items = v
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn shadow_parameter_write_refused() {
    infer(
        r#"fn poke(data: Slice<int>) {
  let mut data = data
  data[0] = 99
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn shadow_argument_needs_writable() {
    infer(
        r#"fn touch(items: mut Slice<int>) {
  items[0] = 99
}
fn main() {
  let xs = [1, 2, 3]
  let mut xs = xs
  touch(xs)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn none_arguments_do_not_alias() {
    infer(
        r#"struct Box { n: int }
fn fill(a: Option<mut Ref<Box>>, b: Option<Ref<Box>>) {
  let _ = (a, b)
}
fn main() {
  fill(None, None)
  fill(Option.None, Option.None)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn identical_place_aliased_argument_refused() {
    infer(
        r#"fn touch(a: mut Slice<int>, b: Slice<int>) {
  a[0] = 99
  let _ = b
}
fn main() {
  let mut xs = [1, 2, 3]
  touch(xs, xs)
}"#,
    )
    .assert_infer_code("aliased_writable_argument");
}

// Level 2b, the Go boundary, gated on the derived facts.

#[test]
fn trimspace_view_write_refused() {
    infer(
        r#"import "go:bytes"
fn main() {
  let data: Slice<byte> = [32, 104, 32]
  let mut t = bytes.TrimSpace(data)
  t[0] = 88
  let _ = data
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn clip_view_argument_refused() {
    infer(
        r#"import "go:sort"
import "go:slices"
fn main() {
  let a = [3, 1, 2]
  sort.Ints(slices.Clip(a))
  let _ = a
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn sort_immutable_refused() {
    infer(
        r#"import "go:slices"
fn main() {
  let a = [3, 1, 2]
  slices.Sort(a)
  let _ = a
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn compact_chain_accepted() {
    infer(
        r#"import "go:slices"
fn main() {
  let mut s = [1, 1, 2]
  s = slices.Compact(s)
  let _ = s
}"#,
    )
    .assert_no_errors();
}

#[test]
fn element_view_write_refused() {
    infer(
        r#"fn main() {
  let inner = [1, 2, 3]
  let a = [inner, inner]
  match a.get(0) {
    Some(g) => { g[0] = 99 },
    None => {},
  }
  let _ = inner
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn response_header_write_accepted() {
    infer(
        r#"import "go:net/http"
fn handler(w: http.ResponseWriter, _r: Ref<http.Request>) {
  w.Header().Set("Content-Type", "application/json")
}
fn main() {
  http.HandleFunc("/", handler)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn callback_param_pointer_receiver_call_accepted() {
    infer(
        r#"import "go:net/http"
fn main() {
  http.HandleFunc("/", |_w, r| {
    let _ = r.ParseForm()
  })
}"#,
    )
    .assert_no_errors();
}

#[test]
fn function_field_param_pointer_receiver_call_accepted() {
    infer(
        r#"import "go:net/http"
fn main() {
  let _ = http.Client {
    CheckRedirect: Some(|req, _via| req.ParseForm()),
    ..,
  }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn forwarding_to_callback_needs_writable_argument() {
    infer(
        r#"import "go:bytes"
import "go:net/http"
import "go:net/http/httptest"
fn main() {
  let h = http.HandlerFunc(|_w, r| {
    r.Method = "POST"
  })
  let mut rec = httptest.NewRecorder()
  let req = httptest.NewRequest("GET", "/", Some(bytes.NewBufferString("")))
  h.ServeHTTP(rec, req)
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn stored_callback_needs_writable_argument() {
    infer(
        r#"import "go:bytes"
import "go:net/http/httptest"
import "go:net/http/httputil"
fn main() {
  let proxy = httputil.ReverseProxy {
    ErrorHandler: Some(|_w, r, _err| { r.Method = "POST" }),
    ..,
  }
  let mut rec = httptest.NewRecorder()
  let req = httptest.NewRequest("GET", "/", Some(bytes.NewBufferString("")))
  proxy.ServeHTTP(rec, req)
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn unknown_param_callee_may_demand_less() {
    infer(
        r#"fn accepts_any(_v: Unknown) -> bool { true }
fn main() {
  let g: fn(mut Unknown) -> bool = accepts_any
  let _ = g
}"#,
    )
    .assert_no_errors();
}

#[test]
fn unknown_element_qualifier_stays_invariant_in_callee() {
    infer(
        r#"fn replace(xs: mut Slice<Unknown>, value: Unknown) { xs[0] = value }
fn main() {
  let f: fn(mut Slice<mut Unknown>, Unknown) -> () = replace
  let _ = f
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn unknown_param_callee_may_not_demand_more() {
    infer(
        r#"fn accepts_writable_any(_v: mut Unknown) -> bool { true }
fn main() {
  let g: fn(Unknown) -> bool = accepts_writable_any
  let _ = g
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn recorder_header_write_accepted() {
    infer(
        r#"import "go:net/http/httptest"
fn main() {
  let mut recorder = httptest.NewRecorder()
  recorder.Header().Set("Content-Type", "application/json")
}"#,
    )
    .assert_no_errors();
}

// Taking `&` of a read-only place must not produce a writable pointer.

#[test]
fn ref_of_immutable_binding_write_refused() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut r = &a
  r.*[0] = 99
  let _ = a
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn ref_of_call_result_is_writable() {
    infer(
        r#"struct Foo { x: int }
impl Foo {
  fn new() -> Foo { Foo { x: 0 } }
}
fn bazzle(foo: mut Ref<Foo>) { foo.x = 1 }
fn main() {
  bazzle(&Foo.new())
}"#,
    )
    .assert_no_errors();
}

#[test]
fn ref_of_primitive_call_result_is_writable() {
    infer(
        r#"fn make_int() -> int { 5 }
fn bump(n: mut Ref<int>) { n.* += 1 }
fn main() {
  bump(&make_int())
}"#,
    )
    .assert_no_errors();
}

#[test]
fn call_rooted_receiver_write_refused() {
    infer(
        r#"struct Foo { x: int }
impl Foo {
  fn bump(self: mut Ref<Foo>) { self.x += 1 }
}
fn make_slice() -> Slice<Foo> { [Foo { x: 0 }] }
fn main() {
  make_slice()[0].bump()
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn read_only_call_result_receiver_names_the_binding() {
    infer(
        r#"struct Foo { x: int }
impl Foo {
  fn bump(self: mut Ref<Foo>) { self.x += 1 }
}
fn make_slice() -> Slice<Foo> { [Foo { x: 0 }] }
fn main() {
  let mut s = make_slice()
  s[0].bump()
}"#,
    )
    .assert_infer_code("write_through_read_only")
    .assert_error_contains("`s` is read-only");
}

#[test]
fn receiver_on_call_result_accepted() {
    infer(
        r#"struct Foo { x: int }
impl Foo {
  fn new() -> Foo { Foo { x: 0 } }
  fn bump(self: mut Ref<Foo>) { self.x += 1 }
}
fn make_slice() -> mut Slice<Foo> { [Foo { x: 0 }] }
fn main() {
  Foo.new().bump()
  make_slice()[0].bump()
}"#,
    )
    .assert_no_errors();
}

// Programs that must stay accepted: false positives the model removes.

#[test]
fn fresh_block_local_accepted() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut b = { let mut x = [9, 9]  x }
  b[0] = 0
  let _ = a
  let _ = b
}"#,
    )
    .assert_no_errors();
}

#[test]
fn deep_clone_accepted() {
    infer(
        r#"fn main() {
  let inner = [1, 2]
  let a = [inner, inner]
  let mut b = a.clone()
  b[0][0] = 99
  let _ = a
}"#,
    )
    .assert_no_errors();
}

#[test]
fn append_fresh_accepted() {
    infer(
        r#"fn main() {
  let a = [1, 2, 3]
  let mut b = a.append(4)
  b[0] = 9
  let _ = a
}"#,
    )
    .assert_no_errors();
}

#[test]
fn encoder_cursor_accepted() {
    infer(
        r#"fn encode(dst: mut Slice<byte>, src: Slice<byte>) -> int {
  let mut cursor = dst
  let mut written = 0
  for b in src {
    if cursor.is_empty() { break }
    cursor[0] = b
    cursor = cursor[1..]
    written += 1
  }
  written
}"#,
    )
    .assert_no_errors();
}

#[test]
fn nested_element_writes_accepted() {
    infer(
        r#"fn double_all(rows: mut Slice<mut Slice<int>>) {
  for mut row in rows {
    row[0] = row[0] * 2
  }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn struct_state_flagship_accepted() {
    infer(
        r#"struct Index2 {
  counts: mut Map<string, int>,
  order: mut Slice<string>,
}
impl Index2 {
  fn add(self: mut Ref<Index2>, word: string) {
    self.counts[word] = self.counts.get(word).unwrap_or(0) + 1
    self.order = self.order.append(word)
  }
  fn words(self: Ref<Index2>) -> Slice<string> { self.order }
}
fn main() {
  let mut index = Index2 { counts: Map.new<string, int>(), order: Slice.new<string>() }
  index.add("hello")
  let _ = index.words()
}"#,
    )
    .assert_no_errors();
}

// The four hardening fixes from the deep review.

#[test]
fn nested_ref_qualifier_checked_per_hop() {
    infer(
        r#"fn bump(r: mut Ref<mut Ref<int>>) {
  r.*.* = 9
}
fn main() {
  let y = 0
  let mut inner = &y
  let mut outer = &inner
  bump(outer)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn deref_innermost_hop_governs() {
    infer(
        r#"struct S3 { x: int }
fn poke(r: mut Ref<Ref<S3>>) {
  r.*.x = 1
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn parenthesized_method_keeps_its_writable_receiver() {
    infer(
        r#"fn main() {
  let mut xs = [1, 2, 3]
  let _ = (xs.copy_from)(xs)
}"#,
    )
    .assert_infer_code_once("aliased_writable_argument");
}

#[test]
fn nested_calls_do_not_supply_the_outer_calls_writable_receiver() {
    infer(
        r#"struct Buffer { items: mut Slice<int> }
impl Buffer {
  fn read(self, other: Slice<int>) -> int { other.length() }
  fn update(self: mut Ref<Buffer>, other: Slice<int>) -> Buffer {
    self.items.copy_from(other)
    Buffer { items: [1, 2, 3] }
  }
}
fn main() {
  let mut buffer = Buffer { items: [1, 2, 3] }
  let xs = [4, 5, 6]
  let _ = buffer.update(xs).read(xs)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn receiver_aliased_with_argument_refused() {
    infer(
        r#"fn main() {
  let mut xs = [1, 2, 3]
  let _ = xs.copy_from(xs)
}"#,
    )
    .assert_infer_code("aliased_writable_argument");
}

const TOUCH: &str = "fn touch(a: mut Slice<int>, b: Slice<int>) {
  a[0] = 99
  let _ = b
}
";

#[test]
fn indices_that_may_be_equal_refused() {
    for (first, second) in [
        ("i", "j"),
        ("i + 1", "j + 1"),
        ("i", "k"),
        ("pick()", "0"),
        ("pick()", "pick()"),
        ("i", "i * 1"),
    ] {
        let source = format!(
            "{TOUCH}
fn pick() -> int {{
  0
}}

fn main() {{
  let mut rows = [[1], [2], [3]]
  let i = 0
  let j = 1
  let k = i + 1
  touch(rows[{first}], rows[{second}])
}}"
        );
        infer(&source).assert_infer_code("aliased_writable_argument");
    }
}

#[test]
fn indices_that_differ_accepted() {
    for (first, second) in [
        ("0", "1"),
        ("i", "i + 1"),
        ("i + 1", "i"),
        ("i", "1 + i"),
        ("i", "i - 1"),
        ("i + 1", "i + 2"),
    ] {
        let source = format!(
            "{TOUCH}
fn main() {{
  let mut rows = [[1], [2], [3]]
  let i = 1
  touch(rows[{first}], rows[{second}])
}}"
        );
        infer(&source).assert_no_errors();
    }
}

#[test]
fn ranges_that_may_overlap_refused() {
    for (first, second) in [("0..2", "1..3"), ("i..", "j.."), ("..i + 1", "i..")] {
        let source = format!(
            "{TOUCH}
fn main() {{
  let mut items = [1, 2, 3, 4]
  let i = 1
  let j = 2
  touch(items[{first}], items[{second}])
}}"
        );
        infer(&source).assert_infer_code("aliased_writable_argument");
    }
}

#[test]
fn ranges_that_differ_accepted() {
    for (first, second) in [
        ("0..1", "1..2"),
        ("i..i + 1", "i + 1.."),
        ("..=i", "i + 1.."),
    ] {
        let source = format!(
            "{TOUCH}
fn main() {{
  let mut items = [1, 2, 3, 4]
  let i = 1
  touch(items[{first}], items[{second}])
}}"
        );
        infer(&source).assert_no_errors();
    }
}

#[test]
fn identical_computed_index_refused() {
    infer(
        r#"fn touch(a: mut Slice<int>, b: Slice<int>) {
  a[0] = 99
  let _ = b
}
fn main() {
  let mut rows = [[1], [2], [3]]
  let i = 0
  touch(rows[i + 1], rows[i + 1])
}"#,
    )
    .assert_infer_code("aliased_writable_argument");
}

#[test]
fn nested_call_does_not_steal_the_receiver() {
    infer(
        r#"fn helper() -> Slice<int> { [7] }
fn main() {
  let mut xs = [1, 2, 3]
  let _ = xs.copy_from({ let h = helper()  h })
  let _ = xs.copy_from(xs)
}"#,
    )
    .assert_infer_code("aliased_writable_argument")
    .assert_infer_code("complex_sub_expression");
}

#[test]
fn cast_cannot_restore_permission() {
    infer(
        r#"type UserId = int
fn main() {
  let a = [1, 2, 3]
  let ids = a as mut Slice<UserId>
  let _ = ids
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn cast_cannot_restore_permission_through_alias() {
    infer(
        r#"type Ints = Slice<int>
fn main() {
  let a = [1, 2, 3]
  let ids = a as mut Ints
  let _ = ids
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn cast_may_demote_permission() {
    infer(
        r#"type UserId = int
fn main() {
  let mut a = [1, 2, 3]
  let ids = a as Slice<UserId>
  let _ = ids
}"#,
    )
    .assert_no_errors();
}

#[test]
fn identical_selector_index_refused() {
    infer(
        r#"struct State { i: int }
fn touch(a: mut Slice<int>, b: Slice<int>) {
  a[0] = 99
  let _ = b
}
fn main() {
  let mut rows = [[1], [2]]
  let state = State { i: 0 }
  touch(rows[state.i], rows[state.i])
}"#,
    )
    .assert_infer_code("aliased_writable_argument");
}

#[test]
fn identical_range_index_refused() {
    infer(
        r#"fn touch(a: mut Slice<int>, b: Slice<int>) {
  a[0] = 99
  let _ = b
}
fn main() {
  let mut rows = [1, 2, 3, 4]
  let i = 0
  let j = 2
  touch(rows[i..j], rows[i..j])
}"#,
    )
    .assert_infer_code("aliased_writable_argument");
}

#[test]
fn declared_sharing_accepted() {
    infer(
        r#"fn main() {
  let mut a = [1, 2, 3]
  let mut b = a
  b[0] = 99
  let _ = a
}"#,
    )
    .assert_no_errors();
}

#[test]
fn read_only_value_into_mut_unknown_refused() {
    infer(
        r#"fn sink(x: mut Unknown) {
  let _ = x
}
fn main() {
  let a = [1, 2, 3]
  let view: Slice<int> = a
  sink(view)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn writable_value_into_mut_unknown_accepted() {
    infer(
        r#"fn sink(x: mut Unknown) {
  let _ = x
}
fn main() {
  let mut a = [1, 2, 3]
  sink(a)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn unknown_value_into_mut_unknown_refused() {
    infer(
        r#"fn sink(x: mut Unknown) {
  let _ = x
}
fn pass(u: Unknown) {
  sink(u)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn mut_unknown_value_into_mut_unknown_accepted() {
    infer(
        r#"fn sink(x: mut Unknown) {
  let _ = x
}
fn pass(u: mut Unknown) {
  sink(u)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn assert_type_to_writable_refused() {
    infer(
        r#"fn narrow(u: Unknown) {
  let _ = assert_type<mut Slice<int>>(u)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn assert_type_to_nested_writable_refused() {
    infer(
        r#"struct Box<T> {
  value: T
}
fn narrow(u: Unknown) {
  let _ = assert_type<Box<mut Slice<int>>>(u)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn assert_type_to_writable_alias_refused() {
    infer(
        r#"type Rows = mut Slice<int>
fn narrow(u: Unknown) {
  let _ = assert_type<Rows>(u)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn assert_type_to_read_only_accepted() {
    infer(
        r#"fn narrow(u: Unknown) {
  let _ = assert_type<Slice<int>>(u)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn option_payload_survives_plain_let() {
    infer(
        r#"fn make() -> Option<mut Slice<int>> {
  Some([1, 2, 3])
}
fn main() {
  let maybe = make()
  match maybe {
    Some(xs) => xs[0] = 9,
    None => {}
  }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_component_survives_plain_let() {
    infer(
        r#"fn make() -> (mut Slice<int>, int) {
  ([1, 2, 3], 0)
}
fn main() {
  let pair = make()
  let (xs, _) = pair
  xs[0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn channel_payload_survives_plain_let() {
    infer(
        r#"fn main() {
  let ch = Channel.new<mut Slice<int>>()
  let (tx, rx) = ch.split()
  let mut xs = [1, 2]
  let _ = tx.send(xs)
  match rx.receive() {
    Some(got) => got[0] = 9,
    None => {}
  }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn promoted_field_gated_by_owner() {
    infer(
        r#"struct Rows {
  items: mut Slice<int>
}
struct Report {
  embed Rows
}
fn poke(r: Report) {
  r.items[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn promoted_method_needs_writable_receiver() {
    infer(
        r#"struct Rows {
  items: mut Slice<int>
}
impl Rows {
  fn zero(self: mut Ref<Rows>) {
    self.items[0] = 0
  }
}
struct Report {
  embed Rows
}
fn poke(r: Report) {
  r.zero()
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn promoted_method_through_writable_chain_accepted() {
    infer(
        r#"struct Rows {
  items: mut Slice<int>
}
impl Rows {
  fn zero(self: mut Ref<Rows>) {
    self.items[0] = 0
  }
}
struct Report {
  embed Rows
}
fn poke(r: mut Ref<Report>) {
  r.zero()
}"#,
    )
    .assert_no_errors();
}

#[test]
fn immutable_loop_binding_names_the_index_write() {
    let result = infer(
        r#"struct Todo { done: bool }
fn finish(todos: mut Slice<Todo>) {
  for todo in todos {
    todo.done = true
  }
}"#,
    );
    result.assert_infer_code_once("immutable");
}

#[test]
fn loop_copy_write_warns() {
    infer(
        r#"struct Todo { done: bool }
fn finish(todos: mut Slice<Todo>) {
  for mut todo in todos {
    todo.done = true
  }
}"#,
    )
    .assert_infer_code_once("loop_copy_write");
}

#[test]
fn loop_element_write_through_does_not_warn() {
    infer(
        r#"fn double_all(rows: mut Slice<mut Slice<int>>) {
  for mut row in rows {
    row[0] = row[0] * 2
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn shadowed_loop_binding_write_does_not_warn() {
    infer(
        r#"struct Todo { done: bool }
fn scan(todos: Slice<Todo>) {
  for todo in todos {
    let mut todo = Todo { done: todo.done }
    todo.done = true
    let _ = todo
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn loop_copy_read_after_write_does_not_warn() {
    infer(
        r#"fn show(n: int) {}
fn main() {
  let xs = [1, 2, 3]
  for mut x in xs {
    x += 1
    show(x)
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn loop_copy_write_after_last_read_warns() {
    infer(
        r#"fn show(n: int) {}
fn main() {
  let xs = [1, 2, 3]
  for mut x in xs {
    show(x)
    x += 1
  }
}"#,
    )
    .assert_infer_code_once("loop_copy_write");
}

#[test]
fn loop_copy_method_call_warns() {
    infer(
        r#"struct Todo { done: bool }
impl Todo {
  fn finish(self: mut Ref<Todo>) { self.done = true }
}
fn main() {
  let todos = [Todo { done: false }]
  for mut todo in todos { todo.finish() }
}"#,
    )
    .assert_infer_code_once("loop_copy_write");
}

#[test]
fn loop_copy_method_call_read_after_does_not_warn() {
    infer(
        r#"struct Todo { done: bool }
impl Todo {
  fn finish(self: mut Ref<Todo>) { self.done = true }
}
fn show(todo: Todo) {}
fn main() {
  let todos = [Todo { done: false }]
  for mut todo in todos {
    todo.finish()
    show(todo)
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn loop_copy_read_only_reference_after_write_does_not_warn() {
    infer(
        r#"struct Todo { done: bool }
fn show(todo: Ref<Todo>) {}
fn main() {
  let todos = [Todo { done: false }]
  for mut todo in todos {
    todo.done = true
    show(&todo)
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn loop_copy_write_in_nested_loop_read_before_does_not_warn() {
    infer(
        r#"fn show(n: int) {}
fn main() {
  let xs = [1, 2, 3]
  for mut x in xs {
    for _ in 0..2 {
      show(x)
      x += 1
    }
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn nested_loop_copy_checks_keep_reads_and_writes_with_their_binding() {
    infer(
        r#"fn main() {
  let xs = [1, 2, 3]
  for mut x in xs {
    x += 1
    for mut y in xs {
      y += 1
    }
    let _ = x
  }
}"#,
    )
    .assert_infer_code_once("loop_copy_write");
}

#[test]
fn shadowed_loop_bindings_do_not_share_observations() {
    infer(
        r#"fn main() {
  let xs = [1, 2, 3]
  for mut x in xs {
    x += 1
    for mut x in xs {
      x += 1
      let _ = x
    }
  }
}"#,
    )
    .assert_infer_code_once("loop_copy_write");
}

#[test]
fn loop_copy_write_captured_by_lambda_does_not_warn() {
    infer(
        r#"fn main() {
  let xs = [1, 2, 3]
  for mut x in xs {
    let show = || x
    x += 1
    let _ = show()
  }
}"#,
    )
    .assert_infer_code_count("loop_copy_write", 0);
}

#[test]
fn immutable_loop_binding_suggests_for_mut() {
    infer(
        r#"fn main() {
  let xs = [1, 2, 3]
  for x in xs {
    x += 1
  }
}"#,
    )
    .assert_infer_code_once("immutable")
    .assert_error_contains("for mut x");
}

#[test]
fn writable_reference_to_immutable_loop_binding_suggests_for_mut() {
    infer(
        r#"struct Todo { done: bool }
fn finish(todo: mut Ref<Todo>) { todo.*.done = true }
fn main() {
  let todos = [Todo { done: false }]
  for todo in todos { finish(&todo) }
}"#,
    )
    .assert_infer_code_once("immutable")
    .assert_error_contains("for mut todo");
}

#[test]
fn for_mut_with_destructuring_refused() {
    infer(
        r#"fn main() {
  let pairs = [(1, 2), (3, 4)]
  for mut (a, b) in pairs {
    let _ = a + b
  }
}"#,
    )
    .assert_infer_code_once("mut_not_allowed");
}

#[test]
fn mut_on_scalar_refused() {
    infer(
        r#"fn double(n: mut int) -> int {
  n * 2
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_scalar_field_refused() {
    infer(
        r#"struct Counter {
  n: mut int
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_scalar_let_refused() {
    infer(
        r#"fn main() {
  let x: mut int = 1
  let _ = x
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_under_read_only_ref_refused() {
    infer(
        r#"fn main() {
  let xs = [1, 2]
  let r: Ref<mut Slice<int>> = &xs
  let _ = r
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_under_read_only_slice_field_refused() {
    infer(
        r#"struct P { x: int }

struct Holder {
  items: Slice<mut Ref<P>>,
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_under_read_only_map_value_refused() {
    infer(
        r#"fn take(by_name: Map<string, mut Slice<int>>) {
  let _ = by_name
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_under_read_only_ref_through_option_refused() {
    infer(
        r#"fn take(maybe: Ref<Option<mut Slice<int>>>) {
  let _ = maybe
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_under_read_only_ref_reports_each_layer() {
    infer(
        r#"struct P { x: int }

fn take(items: Ref<mut Slice<mut Ref<P>>>) {
  let _ = items
}"#,
    )
    .assert_infer_code_count("mut_without_effect", 2);
}

#[test]
fn mut_under_writable_ref_accepted() {
    infer(
        r#"fn take(items: mut Ref<mut Slice<int>>) {
  let _ = items
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_in_function_parameter_under_read_only_ref_accepted() {
    infer(
        r#"fn take(callback: Ref<fn(mut Slice<int>) -> ()>) {
  let _ = callback
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_in_function_result_under_read_only_ref_refused() {
    infer(
        r#"fn take(factory: Ref<fn() -> mut Slice<int>>) {
  let _ = factory
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_impl_target_refused() {
    infer(
        r#"struct Batch {
  items: mut Slice<int>,
}

impl mut Batch {
  fn first(self) -> int {
    self.items[0]
  }
}"#,
    )
    .assert_infer_code("mut_on_impl_target");
}

#[test]
fn read_only_reference_does_not_satisfy_writing_interface() {
    infer(
        r#"interface Sink {
  fn push(value: int)
}

struct Bag {
  items: mut Slice<int>,
}

impl Bag {
  fn push(self: mut Ref<Bag>, value: int) {
    self.items[0] = value
  }
}

fn feed(s: Sink) {
  s.push(1)
}

fn main() {
  let bag = Bag { items: [0] }
  feed(&bag)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn writable_reference_satisfies_writing_interface() {
    infer(
        r#"interface Sink {
  fn push(value: int)
}

struct Bag {
  items: mut Slice<int>,
}

impl Bag {
  fn push(self: mut Ref<Bag>, value: int) {
    self.items[0] = value
  }
}

fn feed(s: Sink) {
  s.push(1)
}

fn main() {
  let mut bag = Bag { items: [0] }
  feed(&bag)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_type_parameter_refused() {
    infer(
        r#"fn hold<T>(x: mut T) {
  let _ = x
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_struct_without_writable_content_refused() {
    infer(
        r#"struct Point {
  x: int
}
fn shift(p: mut Point) {
  let _ = p
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_function_alias_refused() {
    infer(
        r#"type Handler = fn(int) -> int
fn install(h: mut Handler) {
  let _ = h
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_array_refused() {
    infer(
        r#"fn hold(a: mut Array<int, 3>) {
  let _ = a
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_tuple_alias_refused() {
    infer(
        r#"type Pair = (mut Slice<int>, int)
fn hold(p: mut Pair) {
  let _ = p
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_function_alias_with_writable_return_refused() {
    infer(
        r#"type Factory = fn() -> mut Slice<int>
fn install(g: mut Factory) {
  let _ = g
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_writable_alias_accepted() {
    infer(
        r#"type Rows = mut Slice<int>
fn set_first(r: mut Rows) {
  r[0] = 1
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_generic_tuple_alias_refused() {
    infer(
        r#"type Pair<T> = (T, int)
fn hold<T>(p: mut Pair<T>) {
  let _ = p
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_identity_alias_refused() {
    infer(
        r#"type Identity<T> = T
fn hold(x: mut Identity<Slice<int>>) {
  let _ = x
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_generic_slice_alias_accepted() {
    infer(
        r#"type Grid<T> = Slice<T>
fn fill<T>(g: mut Grid<T>, v: T) {
  g[0] = v
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_newtype_of_slice_accepted() {
    infer(
        r#"type Row = Slice<int>
fn set_first(items: mut Row) {
  items[0] = 1
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_struct_with_writable_field_accepted() {
    infer(
        r#"struct Holder {
  items: mut Slice<int>
}
fn hold(h: mut Holder) {
  let _ = h
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_enum_with_writable_payload_accepted() {
    infer(
        r#"enum Load {
  Data(mut Slice<int>),
  Empty
}
fn hold(load: mut Load) {
  let _ = load
}"#,
    )
    .assert_no_errors();
}

#[test]
fn writable_reference_to_loop_copy_warns() {
    infer(
        r#"struct Todo { done: bool }
fn finish(todo: mut Ref<Todo>) { todo.*.done = true }
fn main() {
  let todos = [Todo { done: false }]
  for mut todo in todos { finish(&todo) }
}"#,
    )
    .assert_infer_code_once("loop_copy_write");
}

#[test]
fn function_field_return_gated_by_owner() {
    infer(
        r#"struct Factory { get: fn() -> mut Slice<int> }
fn change(factory: Factory) {
  (factory.get)()[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn function_field_return_writable_through_mut_owner_accepted() {
    infer(
        r#"struct Factory { get: fn() -> mut Slice<int> }
fn change(factory: mut Ref<Factory>) {
  (factory.get)()[0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn assert_type_to_type_parameter_refused() {
    infer(
        r#"fn narrow<T>(value: Unknown) -> Option<T> {
  assert_type<T>(value)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn assert_type_to_parameter_carrier_refused() {
    infer(
        r#"struct Box<T> { value: T }
fn narrow<T>(value: Unknown) -> Option<Box<T>> {
  assert_type<Box<T>>(value)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn destructure_let_of_writable_struct_accepted() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
fn write(holder: mut Holder) {
  let Holder { items } = holder
  items[0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_alias_of_flagless_carrier_refused() {
    infer(
        r#"type Maybe = Option<mut Slice<int>>
fn hold(value: mut Maybe) {
  let _ = value
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn nested_qualifier_invariance_refused() {
    infer(
        r#"fn replace<T>(value: T, outer: mut Slice<T>) {
  outer[0] = value
}
fn main() {
  let view = [2]
  let mut outer = [[1]]
  replace(view, outer)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn mut_on_flagless_generic_carrier_refused() {
    infer(
        r#"struct Box<T> {
  value: T
}
fn hold(b: mut Box<mut Slice<int>>) {
  let _ = b
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_option_refused() {
    infer(
        r#"fn hold(value: mut Option<mut Slice<int>>) {
  let _ = value
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_result_refused() {
    infer(
        r#"fn hold(value: mut Result<mut Slice<int>, string>) {
  let _ = value
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn mut_on_generic_struct_with_scalar_argument_refused() {
    infer(
        r#"struct Box<T> {
  value: T
}
fn hold(b: mut Box<int>) {
  let _ = b
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn ref_to_demoted_construction_field_write_refused() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
fn poke(a: Slice<int>) {
  let mut h = Holder { items: a }
  let mut p = &h
  p.items[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn receiver_method_on_demoted_construction_refused() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
impl Holder {
  fn zap(self: mut Ref<Holder>) { self.items[0] = 9 }
}
fn poke(a: Slice<int>) {
  let mut h = Holder { items: a }
  h.zap()
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn ref_of_demoted_fresh_construction_write_refused() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
fn poke(a: Slice<int>) {
  let mut p = &Holder { items: a }
  p.items[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn writable_holder_through_ref_both_spellings_accepted() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
impl Holder {
  fn zap(self: mut Ref<Holder>) { self.items[0] = 9 }
}
fn main() {
  let mut h = Holder { items: [1, 2] }
  h.zap()
  let mut p = &h
  p.items[0] = 8
  p.*.items[1] = 7
}"#,
    )
    .assert_no_errors();
}

#[test]
fn deep_permission_mismatch_demotes_construction() {
    infer(
        r#"struct Grid { rows: mut Slice<mut Slice<int>> }
fn poke(a: Slice<int>) {
  let mut rows = [a]
  let mut g = Grid { rows: rows }
  g.rows[0][0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn nested_declared_permission_construction_accepted() {
    infer(
        r#"struct Holder { maybe: Option<mut Slice<int>> }
fn make() -> mut Holder {
  Holder { maybe: Some([1, 2]) }
}
fn make_empty() -> mut Holder {
  Holder { maybe: None }
}
fn main() {
  let _ = make()
  let _ = make_empty()
}"#,
    )
    .assert_no_errors();
}

#[test]
fn read_only_payload_into_writable_component_refused() {
    infer(
        r#"struct Holder { maybe: Option<mut Slice<int>> }
fn wrap(view: Slice<int>) -> mut Holder {
  Holder { maybe: Some(view) }
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn tuple_field_permission_construction_accepted() {
    infer(
        r#"struct Pair { parts: (mut Slice<int>, int) }
fn make() -> mut Pair {
  Pair { parts: ([1, 2], 0) }
}
fn main() {
  let _ = make()
}"#,
    )
    .assert_no_errors();
}

#[test]
fn method_value_then_unrelated_call_accepted() {
    infer(
        r#"struct Counter { n: int }
impl Counter {
  fn set(self: mut Ref<Counter>, v: int) { self.n = v }
}
fn observe(c: Counter) -> int { c.n }
fn main() {
  let mut c = Counter { n: 0 }
  let f = c.set
  let seen = observe(c)
  f(seen)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn fn_element_of_read_only_slice_write_refused() {
    infer(
        r#"fn invoke(fs: Slice<fn() -> mut Slice<int>>) {
  fs[0]()[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only")
    .assert_infer_code("mut_without_effect");
}

#[test]
fn scalar_field_write_through_ref_of_demoted_construction_accepted() {
    infer(
        r#"struct Holder { items: mut Slice<int>, n: int }
fn update(a: Slice<int>) -> int {
  let mut h = Holder { items: a, n: 0 }
  let mut p = &h
  p.n = 1
  h.n
}"#,
    )
    .assert_no_errors();
}

#[test]
fn self_referential_writable_ref_field_accepted() {
    infer(
        r#"struct Node { v: mut Slice<int>, next: Option<mut Ref<Node>> }
fn main() {
  let mut tail = Node { v: [1], next: None }
  let mut head = Node { v: [2], next: None }
  head.next = Some(&tail)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn alias_field_projection_demoted_refused() {
    infer(
        r#"type Items = mut Slice<int>
struct Holder { items: Items }
fn poke(h: Holder) {
  h.items[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn alias_binding_demotion_refused() {
    infer(
        r#"type Items = mut Slice<int>
fn poke(v: Items) {
  let w = v
  w[0] = 9
}"#,
    )
    .assert_infer_code("immutable");
}

#[test]
fn alias_parameter_write_accepted() {
    infer(
        r#"type Items = mut Slice<int>
fn poke(v: Items) {
  v[0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn newtype_of_writable_alias_demotes_refused() {
    infer(
        r#"type Items = mut Slice<int>
struct Wrapper(Items)
fn mutate(xs: mut Slice<int>) {
  xs[0] = 9
}
fn leak(w: Wrapper) {
  mutate(w)
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn newtype_of_writable_alias_cast_refused() {
    infer(
        r#"type Items = mut Slice<int>
struct Wrapper(Items)
fn leak(w: Wrapper) {
  let _ = w as mut Slice<int>
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn newtype_of_writable_alias_writable_owner_accepted() {
    infer(
        r#"type Items = mut Slice<int>
struct Wrapper(Items)
fn mutate(xs: mut Slice<int>) {
  xs[0] = 9
}
fn grant(w: mut Wrapper) {
  mutate(w)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_alias_component_survives_plain_let() {
    infer(
        r#"type Pair = (mut Slice<int>, int)
fn touch(p: Pair) {
  let q = p
  q.0[0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn aliased_writable_arguments_behind_alias_refused() {
    infer(
        r#"type Items = mut Slice<int>
fn touch(a: Items, b: Items) {
  a[0] = 9
}
fn main() {
  let mut xs = [1, 2, 3]
  touch(xs, xs)
}"#,
    )
    .assert_infer_code("aliased_writable_argument");
}

#[test]
fn lambda_initializer_grants_construction() {
    infer(
        r#"struct S { get: fn() -> mut Slice<int> }
fn need(s: mut S) {
  let _ = s
}
fn main() {
  let mut s = S { get: || [1, 2] }
  need(s)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn lambda_initializer_cannot_fake_permission() {
    infer(
        r#"struct S { get: fn() -> mut Slice<int> }
fn hold(cached: Slice<int>) {
  let _ = S { get: || cached }
}"#,
    )
    .assert_infer_code("needs_writable");
}

#[test]
fn generic_call_initializer_construction_accepted() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
fn identity<T>(x: T) -> T { x }
fn make() -> mut Holder {
  Holder { items: identity([1, 2]) }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn unit_variant_of_gated_enum_writable_accepted() {
    infer(
        r#"enum Load {
  Data(mut Slice<int>),
  Empty,
}
fn empty() -> mut Load {
  Load.Empty
}"#,
    )
    .assert_no_errors();
}

#[test]
fn mut_on_generic_carrier_with_writable_argument_refused() {
    infer(
        r#"struct Box<T> { value: Option<T> }
fn hold(b: mut Box<mut Slice<int>>) {
  let _ = b
}"#,
    )
    .assert_infer_code("mut_without_effect");
}

#[test]
fn forward_referenced_enum_payload_constructor_accepted() {
    infer(
        r#"enum Wrap { Holds(mut Ref<Node>) }
struct Node { v: mut Slice<int> }
fn main() {
  let mut node = Node { v: [1] }
  let w = Wrap.Holds(&node)
  let _ = w
}"#,
    )
    .assert_no_errors();
}

#[test]
fn forward_referenced_alias_target_stays_writable() {
    infer(
        r#"type Handle = mut Ref<Node>
struct Node { v: mut Slice<int> }
fn poke(h: Handle) {
  h.v[0] = 9
}
fn main() {
  let mut node = Node { v: [1] }
  poke(&node)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn generic_method_initializer_construction_accepted() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
struct Factory { n: int }
impl Factory {
  fn make<T>(self: Ref<Factory>, x: T) -> T { x }
}
fn build(f: Factory) -> mut Holder {
  Holder { items: f.make([1, 2]) }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn method_on_literal_receiver_initializer_accepted() {
    infer(
        r#"struct Carrier { items: mut Slice<int> }
struct Id { n: int }
impl Id {
  fn call<T>(self: Ref<Id>, x: T) -> T { x }
}
fn build() -> mut Carrier {
  Carrier { items: Id { n: 0 }.call([1, 2]) }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn tuple_struct_read_only_input_demotes() {
    infer(
        r#"struct Holder(mut Slice<int>, int)
fn wrap(view: Slice<int>) -> Holder {
  Holder(view, 0)
}
fn poke(view: Slice<int>) {
  let mut h = wrap(view)
  h.0[0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn tuple_struct_writable_input_grants() {
    infer(
        r#"struct Holder(mut Slice<int>, int)
fn make() -> mut Holder {
  Holder([1, 2], 0)
}
fn main() {
  let mut h = make()
  h.0[0] = 5
}"#,
    )
    .assert_no_errors();
}

#[test]
fn fresh_prelude_producers_are_writable() {
    infer(
        r#"fn main() {
  let mut parts = "a,b".split(",")
  parts[0] = "z"
  let mut bytes = "abc".bytes()
  bytes[0] = 65
  let mut runes = "abc".runes()
  runes[0] = 'z'
  let fixed: Array<int, 3> = [1, 2, 3]
  let mut copied = fixed.to_slice()
  copied[0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn for_mut_element_write_counts_as_collection_use() {
    infer(
        r#"fn main() {
  let mut rows = [[1, 2], [3, 4]]
  for mut r in rows {
    r[0] = 9
  }
}"#,
    )
    .assert_no_errors();
}

#[test]
fn nested_literal_fills_writable_component() {
    infer(
        r#"struct Grid { rows: mut Slice<mut Slice<int>> }
fn main() {
  let mut g = Grid { rows: [[1]] }
  g.rows[0][0] = 9
}"#,
    )
    .assert_no_errors();
}

#[test]
fn nested_literal_holding_read_only_demotes_construction() {
    infer(
        r#"struct Grid { rows: mut Slice<mut Slice<int>> }
fn main() {
  let view = [1]
  let mut g = Grid { rows: [view] }
  g.rows[0][0] = 9
}"#,
    )
    .assert_infer_code("write_through_read_only");
}

#[test]
fn repeated_writes_to_one_place_report_once() {
    infer(
        r#"struct Doc { tags: Slice<string> }
fn main() {
  let mut d = Doc { tags: ["a", "b"] }
  d.tags[0] = "x"
  d.tags[1] = "y"
  d.tags[0] = "z"
}"#,
    )
    .assert_infer_code_once("write_through_read_only");
}

#[test]
fn read_only_construction_behind_ref_names_the_field() {
    infer(
        r#"struct Rock { size: int }
struct Beam { rocks: mut Ref<mut Slice<mut Ref<Rock>>>, hits: int }
fn make(rocks: mut Ref<Slice<mut Ref<Rock>>>) -> mut Ref<Beam> {
  &Beam { rocks, hits: 0 }
}"#,
    )
    .assert_infer_code_once("needs_writable")
    .assert_infer_code("mut_without_effect")
    .assert_error_contains("`rocks` is declared `mut Ref<mut Slice<mut Ref<Rock>>>`")
    .assert_error_contains("Declare the parameter `rocks` as `mut Ref<mut Slice<mut Ref<Rock>>>`");
}

#[test]
fn read_only_construction_names_every_withholding_field() {
    infer(
        r#"struct Pair2 { left: mut Slice<int>, right: mut Slice<int> }
fn make(a: Slice<int>, b: Slice<int>) -> mut Pair2 {
  Pair2 { left: a, right: b }
}"#,
    )
    .assert_infer_code_once("needs_writable")
    .assert_error_contains("`left` is declared `mut Slice<int>`, but receives `Slice<int>`")
    .assert_error_contains("`right` is declared `mut Slice<int>`, but receives `Slice<int>`")
    .assert_error_contains("`left` and `right` received less `mut` than declared");
}

#[test]
fn read_only_construction_names_the_spread_base() {
    infer(
        r#"struct Holder { items: mut Slice<int>, name: string }
fn rename(base: Holder) -> mut Holder {
  Holder { name: "x", ..base }
}"#,
    )
    .assert_infer_code_once("needs_writable")
    .assert_error_contains("`items` comes from a read-only `Holder`")
    .assert_error_contains("Declare the parameter `base` as `mut Holder`");
}

#[test]
fn read_only_construction_names_the_immutable_binding() {
    infer(
        r#"struct Holder { items: mut Slice<int> }
fn make() -> mut Holder {
  let a = [1, 2, 3]
  Holder { items: a }
}"#,
    )
    .assert_infer_code_once("needs_writable")
    .assert_error_contains("Declare `let mut a`");
}

#[test]
fn read_only_tuple_construction_names_the_component() {
    infer(
        r#"struct Pair(mut Slice<int>, int)
fn make(view: Slice<int>) -> mut Pair {
  Pair(view, 0)
}"#,
    )
    .assert_infer_code_once("needs_writable")
    .assert_error_contains("`.0` is declared `mut Slice<int>`, but receives `Slice<int>`");
}

#[test]
fn read_only_variant_construction_names_the_field() {
    infer(
        r#"enum Load { Heavy { items: mut Slice<int> }, Empty }
fn make(view: Slice<int>) -> mut Load {
  Load.Heavy { items: view }
}"#,
    )
    .assert_infer_code_once("needs_writable")
    .assert_error_contains("`items` is declared `mut Slice<int>`, but receives `Slice<int>`");
}

#[test]
fn tuple_component_write_names_the_read_only_owner() {
    infer(
        r#"struct Pair(mut Slice<int>, int)
fn poke(p: Pair) {
  p.0[0] = 1
}"#,
    )
    .assert_infer_code_once("write_through_read_only")
    .assert_error_contains("`.0` is declared writable, but `p` is read-only");
}

const GRAPHICS_TYPEDEF: &str = r#"
pub type Image

pub interface Game {
  fn Draw(screen: Ref<Image>)
}

pub fn FillCircle(screen: mut Ref<Image>)

pub fn RunGame(game: Game)
"#;

#[test]
fn go_interface_accepts_writing_parameter() {
    let input = r#"import "go:example.com/gfx"

struct Board {}

impl Board {
  fn Draw(self, screen: mut Ref<gfx.Image>) {
    gfx.FillCircle(screen)
  }
}

fn main() {
  gfx.RunGame(Board {})
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/gfx", GRAPHICS_TYPEDEF)]).assert_no_errors();
}

#[test]
fn go_interface_call_keeps_the_declared_permission() {
    let input = r#"import "go:example.com/gfx"

fn drive(game: gfx.Game, screen: Ref<gfx.Image>) {
  game.Draw(screen)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/gfx", GRAPHICS_TYPEDEF)]).assert_no_errors();
}

#[test]
fn go_interface_accepts_writing_parameter_element() {
    let typedef = r#"
pub struct Node {
  pub Value: int,
}

pub interface Filler {
  fn Fill(nodes: Slice<Ref<Node>>)
}

pub fn Run(f: Filler)
"#;
    let input = r#"import "go:example.com/lib"

struct Zeroing {}

impl Zeroing {
  fn Fill(self, nodes: mut Slice<mut Ref<lib.Node>>) {
    nodes[0].Value = 0
  }
}

fn main() {
  lib.Run(Zeroing {})
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn go_generic_interface_accepts_writable_type_argument() {
    let typedef = r#"
pub struct Message {}

pub interface BaseModel<M> {
  fn Generate(input: mut Slice<M>) -> Result<M, error>
}

pub type ChatModel

impl ChatModel {
  fn Generate(self, input: mut Slice<mut Ref<mut Message>>) -> Result<mut Ref<mut Message>, error>
}

pub fn NewChatModel() -> mut Ref<ChatModel>

pub fn Use(m: BaseModel<Ref<Message>>)
"#;
    let input = r#"import "go:example.com/lib"
fn main() {
  lib.Use(lib.NewChatModel())
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)]).assert_no_errors();
}

#[test]
fn go_interface_refuses_read_only_return() {
    let typedef = r#"
pub struct Node {}

pub interface Source {
  fn Next() -> mut Ref<Node>
}

pub fn Run(s: Source)
"#;
    let input = r#"import "go:example.com/lib"

struct Once {}

impl Once {
  fn Next(self) -> Ref<lib.Node> {
    &lib.Node {}
  }
}

fn main() {
  lib.Run(Once {})
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", typedef)])
        .assert_infer_code("interface_not_implemented");
}

const GO_POINTER_SLICE_TYPEDEF: &str = r#"
pub type File

pub struct Attr {
  pub Files: mut Slice<Option<mut Ref<File>>>,
  pub Chains: mut Slice<mut Slice<Option<mut Ref<File>>>>,
}
"#;

#[test]
fn go_pointer_slice_field_accepts_direct_writes() {
    let input = r#"import "go:example.com/lib"

fn reset(attr: mut Ref<lib.Attr>) {
  attr.Files[0] = None
  attr.Chains[0][0] = None
  attr.Files = []
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_POINTER_SLICE_TYPEDEF)])
        .assert_no_errors();
}

#[test]
fn go_pointer_slice_field_copy_write_refused() {
    let input = r#"import "go:example.com/lib"

fn reset(attr: mut Ref<lib.Attr>) {
  let mut files = attr.Files
  files[0] = None
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_POINTER_SLICE_TYPEDEF)])
        .assert_infer_code_once("write_through_read_only")
        .assert_error_contains("Each read of `attr.Files` copies it out of a Go field");
}

#[test]
fn go_pointer_slice_field_mut_argument_refused() {
    let input = r#"import "go:example.com/lib"

fn clear(files: mut Slice<Option<mut Ref<lib.File>>>) {
  files[0] = None
}

fn reset(attr: mut Ref<lib.Attr>) {
  clear(attr.Files)
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_POINTER_SLICE_TYPEDEF)])
        .assert_infer_code_once("needs_writable")
        .assert_error_contains("Write to `attr.Files[i]` directly");
}

#[test]
fn write_through_failed_reference_reports_once() {
    let input = r#"interface Shape {
  fn area() -> int
}

fn replace(shape: Shape, other: Shape) {
  let mut r = &shape
  r.* = other
}
"#;
    infer(input).assert_infer_code_once("ref_of_interface");
}

#[test]
fn go_pointer_slice_field_reference_write_refused() {
    let input = r#"import "go:example.com/lib"

fn reset(attr: mut Ref<lib.Attr>) {
  let mut files = &attr.Files
  files.*[0] = None
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_POINTER_SLICE_TYPEDEF)])
        .assert_infer_code_once("converted_go_slot_reference");
}

#[test]
fn go_pointer_slice_promoted_field_copy_write_refused() {
    let input = r#"import "go:example.com/lib"

struct Wrapper {
  embed mut lib.Attr
}

fn reset(wrapper: mut Ref<Wrapper>) {
  wrapper.Files[0] = None
  let mut files = wrapper.Files
  files[0] = None
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_POINTER_SLICE_TYPEDEF)])
        .assert_infer_code_once("write_through_read_only")
        .assert_error_contains("Each read of `wrapper.Files` copies it out of a Go field");
}

#[test]
fn go_pointer_slice_field_inner_copy_write_refused() {
    let input = r#"import "go:example.com/lib"

fn reset(attr: mut Ref<lib.Attr>) {
  let mut chain = attr.Chains[0]
  chain[0] = None
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_POINTER_SLICE_TYPEDEF)])
        .assert_infer_code_once("write_through_read_only")
        .assert_error_contains("Write to `attr.Chains[0][i]` directly");
}

const GO_CONTAINER_COPY_TYPEDEF: &str = r#"
pub type File

pub struct Attr {
  pub Files: mut Slice<Option<mut Ref<File>>>,
  pub Chains: mut Slice<mut Slice<Option<mut Ref<File>>>>,
  pub ByName: Option<mut Map<string, Option<mut Ref<File>>>>,
  pub Grouped: mut Slice<Option<mut Slice<Option<mut Ref<File>>>>>,
  pub Names: mut Slice<string>,
}

pub var Shared: mut Slice<Option<mut Ref<File>>>

pub fn Open() -> Option<mut Ref<File>>
"#;

fn assert_go_container_copy_refused(body: &str, needle: &str) {
    let input = format!(
        "import \"go:example.com/lib\"\n\nfn keep(files: mut Slice<Option<mut Ref<lib.File>>>) -> mut Slice<Option<mut Ref<lib.File>>> {{\n  files\n}}\n\nfn reset(attr: mut Ref<lib.Attr>, other: mut Ref<lib.Attr>, flag: bool) {{\n{body}\n}}\n"
    );
    infer_with_go_typedefs(&input, &[("go:example.com/lib", GO_CONTAINER_COPY_TYPEDEF)])
        .assert_error_contains(needle)
        .assert_infer_code_once("go_container_copy");
}

fn assert_go_container_copy_accepted(body: &str) {
    let input = format!(
        "import \"go:example.com/lib\"\n\nfn reset(attr: mut Ref<lib.Attr>, other: mut Ref<lib.Attr>, flag: bool) {{\n{body}\n}}\n"
    );
    infer_with_go_typedefs(&input, &[("go:example.com/lib", GO_CONTAINER_COPY_TYPEDEF)])
        .assert_no_errors();
}

#[test]
fn infer_go_field_assignment_of_local_container_asks_for_clone() {
    let input = r#"import "go:example.com/lib"

fn reset(attr: mut Ref<lib.Attr>) {
  let mut files = [lib.Open()]
  attr.Files = files
  files[0] = None
}
"#;
    assert_infer_error_snapshot!(input, &[("go:example.com/lib", GO_CONTAINER_COPY_TYPEDEF)]);
}

#[test]
fn go_field_assignment_of_local_container_refused() {
    assert_go_container_copy_refused(
        "  let mut files = [lib.Open()]\n  attr.Files = files",
        "Pass `files.clone()`",
    );
}

#[test]
fn go_field_assignment_of_branch_local_refused() {
    assert_go_container_copy_refused(
        "  let mut files = [lib.Open()]\n  attr.Files = if flag { files } else { [None] }",
        "Pass `files.clone()`",
    );
}

#[test]
fn go_field_assignment_of_lisette_call_result_refused() {
    assert_go_container_copy_refused(
        "  let mut files = [lib.Open()]\n  attr.Files = keep(files)",
        "Pass a `.clone()` of the value",
    );
}

#[test]
fn go_struct_literal_field_of_local_container_refused() {
    assert_go_container_copy_refused(
        "  let mut files = [lib.Open()]\n  let built = lib.Attr { Files: files, Chains: [], ByName: None, Grouped: [], Names: [] }\n  let _ = built",
        "`Files` stores `None` elements as Go `nil`",
    );
}

#[test]
fn go_option_map_field_of_wrapped_local_refused() {
    assert_go_container_copy_refused(
        "  let mut names = Map.new<string, Option<mut Ref<lib.File>>>()\n  attr.ByName = Some(names)",
        "Pass `names.clone()`",
    );
}

#[test]
fn go_nested_field_literal_of_local_refused() {
    assert_go_container_copy_refused(
        "  let mut chain = [lib.Open()]\n  attr.Chains = [chain]",
        "Pass `chain.clone()`",
    );
}

#[test]
fn go_nested_field_filter_refused() {
    assert_go_container_copy_refused(
        "  let mut chains = [[lib.Open()]]\n  attr.Chains = chains.filter(|chain| chain.length() > 0)",
        "Pass a `.clone()` of the value",
    );
}

#[test]
fn go_field_under_option_layer_clone_refused() {
    assert_go_container_copy_refused(
        "  let mut groups = [Some([lib.Open()])]\n  attr.Grouped = groups.clone()",
        "Build the value with a new literal",
    );
}

#[test]
fn go_package_variable_assignment_of_local_refused() {
    let input = r#"import "go:example.com/lib"

fn reset() {
  let mut files = [lib.Open()]
  lib.Shared = files
}
"#;
    infer_with_go_typedefs(input, &[("go:example.com/lib", GO_CONTAINER_COPY_TYPEDEF)])
        .assert_infer_code_once("go_container_copy")
        .assert_error_contains("Copy into a Go variable");
}

#[test]
fn go_field_assignment_of_new_storage_accepted() {
    assert_go_container_copy_accepted(
        r#"  let mut files = [lib.Open()]
  attr.Files = [lib.Open(), None]
  attr.Files = files.clone()
  attr.Files = files.filter(|file| file.is_some())
  attr.Files = files.map(|file| file)
  attr.Files = Slice.new()
  attr.Files = { files.clone() }
  attr.Files = if flag { [None] } else { files.clone() }
  attr.Files = other.Files
  attr.Files[0] = files[0]
  attr.ByName = Some(Map.new())
  attr.ByName = None
  attr.Chains = [files.clone(), [None]]
  attr.Chains = other.Chains.clone()
  attr.Grouped = [Some([None])]
  files[0] = None"#,
    );
}

#[test]
fn go_field_without_conversion_accepts_shared_container() {
    assert_go_container_copy_accepted(
        "  let mut names = [\"a\"]\n  attr.Names = names\n  names[0] = \"b\"",
    );
}

#[test]
fn infer_writable_container_of_adapted_elements_is_refused() {
    let input = r#"import "go:context"

fn reset(fns: mut Slice<fn() -> ()>) {
  fns[0] = || {}
}

fn main() {
  let (_c, cancel) = context.WithCancel(context.Background())
  let mut cancel_fns: mut Slice<context.CancelFunc> = [cancel]
  reset(cancel_fns)
  cancel_fns[0]()
}
"#;
    assert_infer_error_snapshot!(input);
}

#[test]
fn infer_writable_container_copy_in_constructor_names_no_receiver() {
    let input = r#"import "go:context"

fn reset(fns: Option<mut Slice<fn() -> ()>>) {
  if let Some(fns) = fns { fns[0] = || {} }
}

fn main() {
  let (_c, cancel) = context.WithCancel(context.Background())
  let mut cancel_fns: mut Slice<context.CancelFunc> = [cancel]
  let optional: Option<mut Slice<fn() -> ()>> = Some(cancel_fns)
  reset(optional)
  cancel_fns[0]()
}
"#;
    assert_infer_error_snapshot!(input);
}

#[test]
fn infer_writable_container_copy_outside_a_call_names_no_receiver() {
    let input = r#"import "go:context"

fn main() {
  let (_c, cancel) = context.WithCancel(context.Background())
  let mut cancel_fns: mut Slice<context.CancelFunc> = [cancel]
  let mut fns: mut Slice<fn() -> ()> = cancel_fns
  fns[0] = || {}
  cancel_fns[0]()
}
"#;
    assert_infer_error_snapshot!(input);
}

#[test]
fn infer_write_through_read_only_go_result_suggests_receiver_method() {
    let input = r#"import "go:bytes"

fn clear_first(buf: mut Ref<bytes.Buffer>) {
  buf.Bytes()[0] = 0
}
"#;
    assert_infer_error_snapshot!(input);
}

#[test]
fn infer_write_through_bound_read_only_go_result_suggests_receiver_method() {
    let input = r#"import "go:bytes"

fn clear_first(buf: mut Ref<bytes.Buffer>) {
  let data = buf.Bytes()
  data[0] = 0
}
"#;
    assert_infer_error_snapshot!(input);
}

#[test]
fn optional_writable_container_of_adapted_elements_refused() {
    infer(
        r#"import "go:context"

fn set(fs: Option<mut Slice<fn() -> ()>>) {
  if let Some(fs) = fs {
    fs[0] = || {}
  }
}

fn main() {
  let (_c, cancel) = context.WithCancel(context.Background())
  let mut fs: mut Slice<context.CancelFunc> = [cancel]
  let optional = Some(fs)
  set(optional)
  fs[0]()
}
"#,
    )
    .assert_infer_code_once("writable_container_copy");
}

#[test]
fn read_only_container_of_adapted_elements_accepted() {
    let input = r#"import "go:context"

fn count(fs: Slice<fn() -> ()>) -> int {
  fs.length()
}

fn set(fs: mut Slice<fn() -> ()>) {
  fs[0] = || {}
}

fn main() {
  let (_c, cancel) = context.WithCancel(context.Background())
  let gs: Slice<context.CancelFunc> = [cancel]
  let _ = count(gs)
  let mut fs: mut Slice<fn() -> ()> = [cancel]
  set(fs)
  set([cancel])
  fs[0]()
}
"#;
    infer(input).assert_no_errors();
}

#[test]
fn go_scan_into_read_only_variable_refused() {
    infer(
        r#"import "go:fmt"
fn main() {
  let x = 0
  let _ = fmt.Sscan("42", &x)
}"#,
    )
    .assert_infer_code_once("immutable");
}

#[test]
fn go_scan_into_writable_variable_accepted() {
    infer(
        r#"import "go:fmt"
fn main() {
  let mut x = 0
  let _ = fmt.Sscan("42", &x)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn go_asn1_unmarshal_into_read_only_target_refused() {
    infer(
        r#"import "go:encoding/asn1"
import "go:os"
fn decode(bytes: Slice<byte>, err: error) {
  let target: Ref<os.PathError> = &os.PathError { Op: "", Path: "", Err: err }
  let _ = asn1.Unmarshal(bytes, &target)
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_logger_set_prefix_through_read_only_ref_refused() {
    infer(
        r#"import "go:log"
fn configure(l: Ref<log.Logger>) {
  l.SetPrefix("app: ")
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_multipart_part_close_through_read_only_ref_refused() {
    infer(
        r#"import "go:mime/multipart"
fn finish(p: Ref<multipart.Part>) {
  let _ = p.Close()
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_rpc_codec_body_into_read_only_variable_refused() {
    infer(
        r#"import "go:net/rpc"
fn read(codec: rpc.ClientCodec) {
  let reply = 0
  let _ = codec.ReadResponseBody(&reply)
}"#,
    )
    .assert_infer_code_once("immutable");
}

#[test]
fn go_rpc_codec_body_into_writable_variable_accepted() {
    infer(
        r#"import "go:net/rpc"
fn read(codec: rpc.ClientCodec) {
  let mut reply = 0
  let _ = codec.ReadResponseBody(&reply)
}"#,
    )
    .assert_no_errors();
}

#[test]
fn go_multipart_part_read_through_read_only_ref_refused() {
    infer(
        r#"import "go:mime/multipart"
fn drain(part: Ref<multipart.Part>) {
  let mut buf = [0 as byte, 0, 0, 0]
  let _ = part.Read(buf)
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn speculative_initializer_preserves_mutation_diagnostics() {
    let source = r#"
struct Callbacks { values: mut Slice<fn()> }
fn main() {
    let x = 1
    let callbacks = Callbacks { values: [|| { x = 2 }] }
    callbacks.values[0]()
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(has_code(&errors, "infer.immutable"), "{errors:?}");
}

#[test]
fn writable_arguments_reject_overlapping_storage() {
    let errors = checker_errors(
        r#"
fn touch(a: mut Slice<mut Slice<int>>, b: Slice<int>) { a[0][0] = 9; let _ = b[0] }
fn main() { let mut rows: mut Slice<mut Slice<int>> = [[1], [2]]; touch(rows, rows[0]) }
"#,
        &[],
    );
    assert!(
        has_code(&errors, "infer.aliased_writable_argument"),
        "{errors:?}"
    );
}

#[test]
fn writable_arguments_accept_copied_fields() {
    let source = r#"
struct Value<T> { n: T }
struct Container { value: Value<int>, pair: (int, int), array: Array<int, 2> }
impl Container {
    fn take(self: mut Ref<Container>, v: Value<int>, pair: (int, int), array: Array<int, 2>) { self.value.n += v.n + pair.0 + array[0] }
}
fn main() {
    let mut c = Container { value: Value { n: 1 }, pair: (2, 3), array: [4, 5] }
    c.take(c.value, c.pair, c.array)
}
"#;
    let errors = checker_errors(source, &[]);
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn writable_arguments_reject_fields_containing_shared_storage() {
    for (ty, value) in [
        ("Slice<int>", "[1]"),
        ("Ref<int>", "&n"),
        ("Map<int, int>", "Map.new<int, int>()"),
        ("Box<Slice<int>>", "Box { value: [1] }"),
        ("Option<Slice<int>>", "Some([1])"),
        ("(int, Slice<int>)", "(1, [2])"),
        ("Array<Slice<int>, 1>", "[[1]]"),
    ] {
        let source = format!(
            "struct Box<T> {{ value: T }}; struct C {{ value: {ty} }}; impl C {{ fn take(self: mut Ref<C>, v: {ty}) {{ let _ = v }} }}; fn main() {{ let n = 1; let mut c = C {{ value: {value} }}; c.take(c.value) }}"
        );
        let errors = checker_errors(&source, &[]);
        assert!(
            has_code(&errors, "infer.aliased_writable_argument"),
            "{source}\n{errors:?}"
        );
        assert_eq!(errors.len(), 1, "{source}\n{errors:?}");
    }
}

#[test]
fn writable_arguments_inspect_nested_instances_of_the_same_generic() {
    for (ty, value) in [
        ("Box<Box<Slice<int>>>", "Box { value: Box { value: [1] } }"),
        ("Option<Option<Slice<int>>>", "Some(Some([1]))"),
    ] {
        let source = format!(
            "struct Box<T> {{ value: T }}; struct C {{ value: {ty} }}; impl C {{ fn take<T>(self: mut Ref<C>, v: T) {{ let _ = v }} }}; fn main() {{ let mut c = C {{ value: {value} }}; c.take(c.value) }}"
        );
        let errors = checker_errors(&source, &[]);
        assert_eq!(errors.len(), 1, "{source}\n{errors:?}");
        assert_eq!(
            errors[0].code_str(),
            Some("infer.aliased_writable_argument")
        );
        let copied = source.replace("Slice<int>", "int").replace("[1]", "1");
        let errors = checker_errors(&copied, &[]);
        assert!(errors.is_empty(), "{copied}\n{errors:?}");
    }
}

#[test]
fn writable_arguments_stop_growing_recursive_storage() {
    assert_completes_within(Duration::from_secs(5), || {
        for payload in ["(T, T)", "W<T>"] {
            let source = format!(
                r#"
struct W<T> {{ v: T }}
enum Tree<T> {{ Leaf(T), Node(Tree<{payload}>) }}
struct S {{ t: Tree<int>, xs: mut Slice<int> }}
fn f(a: mut Slice<int>, _b: S) {{ a[0] = 1 }}
fn main() {{ let mut s = S {{ t: Tree.Leaf(1), xs: [1] }}; f(s.xs, s) }}
"#
            );
            let errors = checker_errors(&source, &[]);
            assert!(
                has_code(&errors, "infer.aliased_writable_argument"),
                "{errors:?}"
            );
            assert!(has_code(&errors, "infer.instantiation_cycle"), "{errors:?}");
        }
    });
}

#[test]
fn writable_generic_alias_keeps_writable_type_argument_accepted() {
    infer(
        r#"type Rows<T> = Slice<T>
fn f(r: mut Rows<mut Slice<int>>) {
  r[0][0] = 1
}"#,
    )
    .assert_no_errors();
}

#[test]
fn go_slice_view_of_read_only_stack_record_refused() {
    infer(
        r#"import "go:runtime"
fn clobber(r: Ref<runtime.StackRecord>) {
  let mut s = r.Stack()
  s[0] = 7
}"#,
    )
    .assert_infer_code_once("write_through_read_only");
}

#[test]
fn go_list_move_through_read_only_list_refused() {
    infer(
        r#"import "go:container/list"
fn reorder(ro: Ref<list.List>, e: mut Ref<list.Element>) {
  ro.MoveToFront(e)
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_textproto_read_through_read_only_reader_refused() {
    infer(
        r#"import "go:net/textproto"
fn first(r: Ref<textproto.Reader>) -> string {
  r.ReadLine().unwrap_or("")
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_round_trip_of_read_only_request_refused() {
    infer(
        r#"import "go:net/http"
fn send(request: Ref<http.Request>) {
  let _ = http.DefaultTransport.RoundTrip(request)
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_checker_of_read_only_info_refused() {
    infer(
        r#"import "go:go/token"
import "go:go/types"
fn run(info: Ref<types.Info>) {
  let mut fset = token.NewFileSet()
  let pkg = types.NewPackage("a", "a")
  let _ = types.NewChecker(None, fset, pkg, Some(info))
}"#,
    )
    .assert_infer_code_once("needs_writable");
}

#[test]
fn go_written_variadic_from_read_only_spread_refused() {
    infer(
        r#"import "go:text/template"
fn escape(args: Slice<Unknown>) -> string {
  template.HTMLEscaper(args...)
}"#,
    )
    .assert_infer_code_once("needs_writable");
}
