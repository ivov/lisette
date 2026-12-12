use crate::_harness::emit::emit;
use crate::assert_emit_snapshot;
use crate::assert_emit_snapshot_with_go_typedefs;

#[test]
fn simple_struct_definition() {
    let input = r#"
struct Point { x: int, y: int }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_struct_field_emits_anonymously() {
    let input = r#"
pub struct Base { pub id: int }

struct Outer {
  embed Base,
  extra: int,
}

fn make() -> Outer {
  Outer { Base: Base { id: 1 }, extra: 2 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_write_matches_read_name() {
    let input = r#"
pub struct Base { pub id: int, tag: string }

struct Outer {
  embed Base,
}

fn main() {
  let mut o = Outer { Base: Base { id: 1, tag: "a" } }
  o.id = 2
  o.tag = "b"
  let _ = o.id
  let _ = o.tag
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_json_field_keeps_forced_export_name() {
    let input = r#"
#[json]
struct Base {
  value: int,
  other_name: string,
}

struct Outer {
  embed Base,
}

fn main() {
  let mut o = Outer { Base: Base { value: 1, other_name: "a" } }
  o.value = 2
  o.other_name = "b"
  let _ = o.value
  let _ = o.other_name
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_write_survives_specialized_method_name() {
    let input = r#"
pub struct Base { pub id: int }

struct Outer<T> {
  embed Base,
  pub value: T,
}

impl Outer<int> {
  fn id(self) -> int {
    0
  }
}

fn main() {
  let mut o: Outer<int> = Outer { Base: Base { id: 1 }, value: 5 }
  o.id = 2
  let _ = o.id
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_pointer_field_emits_star_type() {
    let input = r#"
pub struct Base { pub id: int }

struct Outer {
  embed Ref<Base>,
}

fn make(b: Ref<Base>) -> Outer {
  Outer { Base: b }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_unexported_field_key_matches_type() {
    let input = r#"
struct inner { x: int }

struct Outer {
  embed inner,
}

fn make() -> Outer {
  Outer { inner: inner { x: 1 } }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_lowercase_alias_field_keeps_case() {
    let input = r#"
pub struct Base { pub id: int }
type p = Base

struct Outer {
  embed p,
}

fn read(o: Outer) -> int {
  o.p.id
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_prelude_error_keeps_its_go_name() {
    let input = r#"
struct Wrapped { embed error }

fn message(w: Wrapped) -> string {
  let inner = w.error
  inner.Error()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_field_untagged_under_struct_json() {
    let input = r#"
struct inner { x: int }

#[json]
struct Outer {
  embed inner,
}

fn read(o: Outer) -> int {
  o.inner.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn private_type_name_shared_with_function_and_local() {
    let input = r#"
import "go:fmt"

struct User { name: string }

fn user() -> int { 3 }

struct Point { x: int }

fn build(name: string) -> fn() -> User {
  let user = User { name }
  || User { name: user.name + "!" }
}

fn shift(x: int) -> fn() -> Point {
  let point = Point { x }
  || Point { x: point.x + 1 }
}

fn main() {
  let user = user()
  let make = build("ann")
  let users = [make(), User { name: "bob" }]
  let point = shift(1)()
  fmt.Println(user, users[0].name, users.length(), point.x)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn private_type_named_like_go_predeclared_name_keeps_exported_name() {
    let input = r#"
import "go:fmt"

struct Error { msg: string }

struct Copy { n: int }

struct Fmt { n: int }

struct Plain { n: int }

fn main() {
  let mut xs = [0, 0]
  let _ = xs.copy_from([1, 2])
  let e = Error { msg: "boom" }
  let c = Copy { n: 2 }
  let f = Fmt { n: 3 }
  let p = Plain { n: 4 }
  let error = 5
  fmt.Println(e.msg, c.n, f.n, p.n, error, xs[0])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_private_type_keeps_exported_name_when_a_member_shares_its_name() {
    let input = r#"
import "go:fmt"

struct Base { n: int }

impl Base {
  fn inner(self) -> int { self.n }
}

struct Inner { m: int }

struct Outer { embed Base, embed Inner }

struct Top { embed Outer }

interface HasInner {
  fn inner() -> int
}

fn read(h: HasInner) -> int { h.inner() }

fn main() {
  let o = Outer { Base: Base { n: 1 }, Inner: Inner { m: 2 } }
  let t = Top { Outer: o }
  fmt.Println(o.inner(), o.Inner.m, read(o), t.inner(), read(t))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_parameter_named_like_private_type_gets_a_new_name() {
    let input = r#"
struct Box {}

fn is_box<box>(_marker: box) -> bool {
  let value: Unknown = 7
  assert_type<Box>(value).is_some()
}

fn main() {
  if is_box(1) {
    panic("an int asserts as Box")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn make_function_parameter_named_like_private_type() {
    let input = r#"
enum Arg0 { Item(int) }

fn main() {
  let make = Arg0.Item
  let _ = make(7)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn make_function_parameter_named_like_generic_parameter() {
    let input = r#"
enum Arg0<arg0_2> { Item(arg0_2) }

fn main() {
  let make = Arg0.Item
  let _ = make(7)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn adapter_local_named_like_private_type() {
    let input = r#"
struct Raw {}

interface Cache {
  #[go(comma_ok)]
  fn get() -> Option<Ref<Raw>>
}

struct Item {}

impl Item {
  fn get(self) -> Option<Ref<Raw>> { None }
}

struct A {}

interface Store {
  #[go(comma_ok)]
  fn get() -> Option<Ref<A>>
}

struct Shelf {}

impl Shelf {
  fn get(self) -> Option<Ref<A>> { None }
}

fn main() {
  let c: Cache = Item {}
  let _ = c.get()
  let s: Store = Shelf {}
  let _ = s.get()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn adapter_names_avoid_user_names() {
    let input = r#"
struct Raw { n: int }

interface Cache {
  #[go(comma_ok)]
  fn get() -> Option<Ref<Raw>>
}

struct Item { raw: Ref<Raw> }

impl Item {
  fn get(self) -> Option<Ref<Raw>> { Some(self.raw) }
}

struct ItemCacheAdapter { n: int }

fn first() -> int {
  let c: Cache = Item { raw: &Raw { n: 1 } }
  match c.get() {
    Some(raw) => raw.n,
    None => 0,
  }
}

fn second() -> int {
  let item_cache_adapter4 = ItemCacheAdapter { n: 2 }
  let c: Cache = Item { raw: &Raw { n: item_cache_adapter4.n } }
  match c.get() {
    Some(raw) => raw.n,
    None => 0,
  }
}

fn third<itemCacheAdapter, itemCacheAdapter3>(x: itemCacheAdapter, y: itemCacheAdapter3) -> int {
  let _ = x
  let _ = y
  let c: Cache = Item { raw: &Raw { n: 3 } }
  match c.get() {
    Some(raw) => raw.n,
    None => 0,
  }
}

fn test() {
  if first() != 1 { panic("first") }
  if second() != 2 { panic("second") }
  if third(0, 0) != 3 { panic("third") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn adapter_local_respelling_avoids_generic_parameters() {
    let input = r#"
struct A {}

struct Raw {}

interface Cache {
  #[go(comma_ok)]
  fn get() -> Option<Ref<A>>
}

interface Store {
  #[go(comma_ok)]
  fn get() -> Option<Ref<Raw>>
}

struct Item<T> { value: T }

impl<T> Item<T> {
  fn get(self) -> Option<Ref<A>> { None }
}

struct Shelf<T> { value: T }

impl<T> Shelf<T> {
  fn get(self) -> Option<Ref<Raw>> { None }
}

fn cache<a2>(x: a2) {
  let c: Cache = Item { value: x }
  let _ = c.get()
}

fn store<raw2>(x: raw2) {
  let s: Store = Shelf { value: x }
  let _ = s.get()
}

fn main() {
  cache(7)
  store(7)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_error_local_named_like_tag_constant() {
    let input = r#"
#[json]
enum E { rr, Payload(int) }

fn main() {
  let _ = E.Payload(7)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_through_embedded_private_types() {
    let input = r#"
import "go:encoding/json"

struct Hidden { pub x: int }

struct Outer { embed Ref<Hidden> }

interface Value { fn get() -> int }

struct Inner { pub n: int }

impl Inner {
  fn get(self) -> int { self.n }
}

#[json]
struct Holder { embed Value }

fn check(ok: bool, what: string) {
  if !ok {
    panic(what)
  }
}

fn main() {
  let mut items: Slice<Outer> = []
  check(json.Unmarshal("[{\"X\":7}]" as Slice<byte>, &items).is_ok(), "decoding through an embedded Ref to a private type fails")
  check(items[0].x == 7, "decoding through an embedded Ref to a private type drops the field")
  let text = json.Marshal(Holder { Value: Inner { n: 7 } }).unwrap_or([])
  check(text as string == "{\"Value\":{\"N\":7}}", "encoding drops an embedded private interface")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn iterate_enum_variants() {
    let input = r#"
#[iterate]
pub enum BuildPhase {
  Validate,
  Parse,
  Codegen,
}

fn count() -> int {
  let mut total = 0
  for _phase in BuildPhase.variants() {
    total = total + 1
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_struct_synthesizes_to_string() {
    let input = r#"
#[display]
struct Point { x: int, y: int }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_enum_synthesizes_to_string() {
    let input = r#"
#[display]
enum Color { Red, Green }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_empty_struct_to_string() {
    let input = r#"
#[display]
struct Blank {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_tuple_struct_to_string() {
    let input = r#"
#[display]
struct UserId(int)
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_unit_fields_print_parens() {
    let input = r#"
import "go:fmt"

#[display]
struct Mixed { u: (), n: int }

#[display]
struct OnlyUnit { u: () }

#[display]
struct Pair((), int)

#[display]
struct Done(())

#[display]
enum Event { Fired(()), Moved { u: (), n: int }, Idle }

fn test() {
  let got = fmt.Sprint(Mixed { u: (), n: 1 }, "|", OnlyUnit { u: () }, "|", Pair((), 2), "|", Done(()))
  if got != "Mixed { u: (), n: 1 }|OnlyUnit { u: () }|Pair((), 2)|Done(())" {
    panic(got)
  }
  let events = fmt.Sprint(Event.Fired(()), "|", Event.Moved { u: (), n: 3 }, "|", Event.Idle)
  if events != "Fired(())|Moved { u: (), n: 3 }|Idle" {
    panic(events)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_generic_struct_to_string() {
    let input = r#"
#[display]
struct Box<T> { value: T }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_user_to_string_suppresses_synthesis() {
    let input = r#"
#[display]
struct Point { x: int, y: int }

impl Point {
  fn to_string(self) -> string {
    "p"
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn public_display_with_private_user_to_string_exports_it() {
    let input = r#"
#[display]
pub struct Point { x: int, y: int }

impl Point {
  fn to_string(self) -> string {
    "p"
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn user_methods_with_alias_return_types_replace_synthesized_ones() {
    let input = r#"
import "go:fmt"

type Text = string
type Flag = bool

#[display]
struct Point { x: int, y: int }

impl Point {
  fn to_string(self) -> Text { "p" }
}

struct Cell { v: int, tags: Slice<string> }

impl Cell {
  fn equals(self, other: Cell) -> Flag { self.v == other.v }
}

#[equality]
struct Row { cell: Cell }

struct Tag { v: int }

impl Tag {
  pub fn string(self) -> Text { "tag" }
}

fn main() {
  if (Point { x: 1, y: 2 }).to_string() != "p" { panic("user to_string ignored") }
  let a = Cell { v: 1, tags: ["a"] }
  let b = Cell { v: 1, tags: ["b"] }
  if ![a].equals([b]) { panic("user equals ignored") }
  if !(Row { cell: a }).equals(Row { cell: b }) { panic("nested user equals ignored") }
  if fmt.Sprint(Tag { v: 1 }) != "tag" { panic("user string ignored") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_to_string_delegates_to_user_stringer() {
    let input = r#"
#[display]
struct Point { x: int, y: int }

impl Point {
  fn string(self) -> string {
    "p"
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_display_struct_gets_shadow_stringer() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

struct Server {
  embed Logger,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_display_shadow_is_transitive() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

struct Server {
  embed Logger,
  pub port: int,
}

struct Cluster {
  embed Server,
  pub name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_plain_struct_gets_no_shadow_stringer() {
    let input = r#"
struct Plain { pub v: int }

struct Wrapper {
  embed Plain,
  pub tag: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_outer_over_embedded_display_needs_no_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

#[display]
struct Server {
  embed Logger,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_user_stringer_promotes_without_shadow() {
    let input = r#"
struct Named { pub who: string }

impl Named {
  fn string(self) -> string {
    "Named!"
  }
}

struct Holder {
  embed Named,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_display_with_user_stringer_promotes_without_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

impl Logger {
  fn string(self) -> string {
    "custom"
  }
}

struct Server {
  embed Logger,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn deeper_promoted_stringer_does_not_block_shallower_display_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

struct N { pub n: int }

impl N {
  fn string(self) -> string {
    "N"
  }
}

struct P {
  embed N,
}

struct C {
  embed D,
  embed P,
  pub c: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_intermediate_user_stringer_stops_shadow_walk() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

struct Server {
  embed Logger,
  pub port: int,
}

impl Server {
  fn string(self) -> string {
    "srv"
  }
}

struct Cluster {
  embed Server,
  pub name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_alias_of_display_gets_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

type Alias = Logger

struct Server {
  embed Alias,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_display_pointer_gets_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

struct Server {
  embed Ref<Logger>,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_alias_to_ref_display_gets_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

type P = Ref<Logger>

struct Server {
  embed P,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_ref_to_alias_display_gets_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

type L = Logger

struct Server {
  embed Ref<L>,
  pub port: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn two_embedded_display_stringers_are_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct A { pub a: int }

#[display]
struct B { pub b: int }

struct C {
  embed A,
  embed B,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_display_and_user_stringer_are_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct A { pub a: int }

struct N { pub n: int }

impl N {
  fn string(self) -> string {
    "N!"
  }
}

struct C {
  embed A,
  embed N,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn single_embedded_display_beside_plain_embed_shadows() {
    let input = r#"
#[display]
struct A { pub a: int }

struct P { pub p: int }

struct C {
  embed A,
  embed P,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interface_stringer_and_display_are_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

interface I {
  fn string() -> string
}

struct C {
  embed D,
  embed I,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interface_parent_stringer_and_display_are_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

interface Base {
  fn string() -> string
}

interface I {
  embed Base
  fn area() -> int
}

struct C {
  embed D,
  embed I,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interface_without_stringer_leaves_display_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

interface I {
  fn area() -> int
}

struct C {
  embed D,
  embed I,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interface_non_stringer_string_method_is_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

interface I {
  fn string() -> int
}

struct C {
  embed D,
  embed I,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_generic_interface_stringer_and_display_are_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

interface Base<T> {
  fn string() -> T
}

struct C {
  embed D,
  embed Base<string>,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_generic_parent_interface_stringer_and_display_are_ambiguous_no_shadow() {
    let input = r#"
#[display]
struct D { pub x: int }

interface Base<T> {
  fn string() -> T
}

interface I {
  embed Base<string>
  fn area() -> int
}

struct C {
  embed D,
  embed I,
  pub n: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn string_field_beside_embedded_display_blocks_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

struct Server {
  embed Logger,
  pub string: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tag_exported_string_field_on_embed_blocks_outer_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

#[json]
struct Inner {
  embed Logger,
  string: int,
}

struct Outer {
  embed Inner,
  pub name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_tag_does_not_force_export_so_outer_still_shadows() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

#[tag]
struct Inner {
  embed Logger,
  string: int,
}

struct Outer {
  embed Inner,
  pub name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn keyed_tag_forces_export_so_string_field_blocks_outer_shadow() {
    let input = r#"
#[display]
struct Logger { pub prefix: string }

#[tag("validate", "required")]
struct Inner {
  embed Logger,
  string: int,
}

struct Outer {
  embed Inner,
  pub name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_struct_comparable_fields() {
    let input = r#"
#[equality]
struct Point { x: int, y: int }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_struct_synthesizes_equals() {
    let input = r#"
#[equality]
struct Order { id: int, tags: Slice<string> }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_struct_ref_field_compares_by_identity() {
    let input = r#"
#[equality]
struct Node { value: int, next: Ref<Node> }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_struct_map_field() {
    let input = r#"
#[equality]
struct Counts { name: string, totals: Map<string, int> }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_struct_nested_equality_field() {
    let input = r#"
#[equality]
struct Inner { items: Slice<int> }

#[equality]
struct Outer { name: string, inner: Inner }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_slice_of_equality_struct_dispatches_equals() {
    let input = r#"
#[equality]
struct Order { id: int, tags: Slice<string> }

fn test(a: Slice<Order>, b: Slice<Order>) -> bool {
  a.equals(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_map_of_equality_struct_dispatches_equals() {
    let input = r#"
#[equality]
struct Order { id: int, tags: Slice<string> }

fn test(a: Map<string, Order>, b: Map<string, Order>) -> bool {
  a.equals(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_empty_struct() {
    let input = r#"
#[equality]
struct Blank {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_generic_struct_comparable() {
    let input = r#"
#[equality]
struct Box<T: Comparable> { value: T }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_generic_struct_custom_equatable_bound() {
    let input = r#"
interface Equatable<T> {
  fn equals(other: T) -> bool
}

#[equality]
struct Box<T: Equatable<T>> { value: T }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_generic_enum_custom_equatable_bound() {
    let input = r#"
interface Equatable<T> {
  fn equals(other: T) -> bool
}

#[equality]
enum Pair<T: Equatable<T>> { Both(T, T) }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_generic_struct_slice_of_custom_equatable_bound() {
    let input = r#"
interface Equatable<T> {
  fn equals(other: T) -> bool
}

#[equality]
struct Box<T: Equatable<T>> { values: Slice<T> }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_user_equals_suppresses_synthesis() {
    let input = r#"
#[equality]
struct Caseless { value: string }

impl Caseless {
  fn equals(self, other: Caseless) -> bool {
    self.value == other.value
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_enum_unit_variants() {
    let input = r#"
#[equality]
enum Color { Red, Green, Blue }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_enum_payload_variants() {
    let input = r#"
#[equality]
enum Shape {
  Circle(float64),
  Rectangle(float64, float64),
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_enum_mixed_variants() {
    let input = r#"
#[equality]
enum Message {
  Quit,
  Move { x: int, y: int },
  Write(string),
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_enum_slice_payload() {
    let input = r#"
#[equality]
enum Event {
  Tags(Slice<string>),
  Empty,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_generic_instantiation_compares_natively() {
    let input = r#"
struct Box<T: Comparable> {
  value: T,
}

fn same(a: Box<Box<int>>, b: Box<Box<int>>) -> bool {
  a == b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_recursive_enum_derefs_pointer_payload() {
    let input = r#"
#[equality]
enum List {
  Nil,
  Cons(int, List),
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_mutually_recursive_enums_deref_pointer_payloads() {
    let input = r#"
#[equality]
enum A {
  End,
  X(B),
}

#[equality]
enum B {
  Y(A),
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_indirect_recursive_enum_through_struct() {
    let input = r#"
#[equality]
enum Tree {
  Leaf,
  Node(Pair),
}

#[equality]
struct Pair {
  l: Tree,
  r: Tree,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_user_equals_over_function_field() {
    let input = r#"
#[equality]
struct Handler { run: fn(int) -> int }

impl Handler {
  fn equals(self, other: Handler) -> bool {
    true
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_matching_bound_generic_equals() {
    let input = r#"
#[equality]
struct Box<T: Comparable> { value: T }

impl<T: Comparable> Box<T> {
  fn equals(self, other: Box<T>) -> bool {
    self.value == other.value
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_weaker_method_bound_is_usable() {
    let input = r#"
#[equality]
struct Box<T: Ordered> { value: T }

impl<T: Comparable> Box<T> {
  fn equals(self, other: Box<T>) -> bool {
    self.value == other.value
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_weaker_interface_method_bound_is_usable() {
    let input = r#"
interface Parent {
  fn p()
}

interface Child {
  embed Parent

  fn c()
}

#[equality]
struct Box<T: Child> { value: T }

impl<T: Parent> Box<T> {
  fn equals(self, other: Box<T>) -> bool {
    true
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_field_private_cross_package_equals_uses_native() {
    let input = r#"
struct Foo { x: int }

impl Foo {
  fn equals(self, other: int) -> bool {
    false
  }
}

#[equality]
struct Wrap { foo: Foo }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_slice_of_generic_synthesized_equality() {
    let input = r#"
#[equality]
struct Box<T: Comparable> { items: Slice<T> }

fn test(a: Slice<Box<int>>, b: Slice<Box<int>>) -> bool {
  a.equals(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_nested_generic_synthesized_equality() {
    let input = r#"
#[equality]
struct Box<T: Comparable> { items: Slice<T> }

#[equality]
struct Wrap { box: Box<int> }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_enum_payload_generic_synthesized_equality() {
    let input = r#"
#[equality]
struct Box<T: Comparable> { items: Slice<T> }

#[equality]
enum Wrap { Wrapped(Box<int>) }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_renamed_generic_param_equals() {
    let input = r#"
#[equality]
struct Box<T: Comparable> { value: T }

impl<U: Comparable> Box<U> {
  fn equals(self, other: Box<U>) -> bool {
    self.value == other.value
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_equals_keeps_user_equals_live() {
    let input = r#"
struct Point { x: int }

impl Point {
  fn equals(self, other: Point) -> bool {
    self.x == other.x
  }
}

fn test(a: Slice<Point>, b: Slice<Point>) -> bool {
  a.equals(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_contains_keeps_user_equals_live() {
    let input = r#"
struct Point { x: int, y: int }

impl Point {
  fn equals(self, other: Point) -> bool {
    self.x == other.x
  }
}

fn main() {
  let xs: Slice<Point> = [Point { x: 1, y: 0 }]
  if !xs.contains(Point { x: 1, y: 9 }) {
    panic("contains must use the user equals, not Go ==")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_equals_keeps_user_equals_live() {
    let input = r#"
struct Point { x: int }

impl Point {
  fn equals(self, other: Point) -> bool {
    self.x == other.x
  }
}

fn test(a: Map<string, Point>, b: Map<string, Point>) -> bool {
  a.equals(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_synthesized_keeps_nested_user_equals_live() {
    let input = r#"
struct Inner { x: int }

impl Inner {
  fn equals(self, other: Inner) -> bool {
    self.x == other.x
  }
}

#[equality]
struct Outer { inner: Inner }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn equality_synthesized_keeps_nested_slice_user_equals_live() {
    let input = r#"
struct Inner { x: int }

impl Inner {
  fn equals(self, other: Inner) -> bool {
    self.x == other.x
  }
}

#[equality]
struct Outer { items: Slice<Inner> }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_satisfies_display_interface() {
    let input = r#"
interface Display {
  fn to_string() -> string
}

#[display]
struct Point { x: int, y: int }

fn render(d: Display) -> string {
  d.to_string()
}

fn use_it() -> string {
  render(Point { x: 1, y: 2 })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_instantiation() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> Point {
  Point { x: 10, y: 20 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_different_types() {
    let input = r#"
struct User { name: string, age: int, active: bool }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn empty_struct() {
    let input = r#"
struct Blank {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_struct() {
    let input = r#"
struct Box<T> { value: T }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_struct_instantiation() {
    let input = r#"
struct Box<T> { value: T }

fn test() -> Box<int> {
  Box { value: 42 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn simple_enum() {
    let input = r#"
enum Color { Red, Green, Blue }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_unit_enum_keeps_the_struct_form() {
    let input = r#"
enum Marker<T> { Only, Other }

fn test() -> Marker<int> {
  Marker.Only
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn address_of_an_empty_record_variant_of_a_unit_enum_uses_a_temp() {
    let input = r#"
enum Mode { Fast {}, Slow {} }

impl Mode {
  fn touch(self: Ref<Mode>) -> int { 1 }
}

fn test() -> int {
  let mode = &Mode.Fast {}
  let _ = mode
  (Mode.Slow {}).touch()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_receiver_on_a_unit_enum_constant_uses_a_temp() {
    let input = r#"
enum Color { Red, Green }
enum Mode { Fast {}, Slow {} }

impl Color {
  fn is_red(self: Ref<Color>) -> bool { self.* == Color.Red }
  fn pick<T>(self: Ref<Color>, a: T, _b: T) -> T { a }
}

impl Mode {
  fn pick<T>(self: Ref<Mode>, a: T, _b: T) -> T { a }
}

fn test() -> int {
  let c = Color.Green
  let _ = c.is_red()
  let _ = Color.Red.is_red()
  let _ = Color.Red.pick(1, 2)
  (Mode.Fast {}).pick(1, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn method_value_on_a_unit_enum_constant_keeps_a_variable() {
    let input = r#"
enum Mode { Fast {}, Slow {} }
enum Color { Red, Green }

impl Mode {
  fn touch(self: Ref<Mode>) -> int { 1 }
}

impl Color {
  fn is_red(self: Ref<Color>) -> bool { self.* == Color.Red }
}

fn test() -> int {
  let color = Color.Red
  let check = color.is_red
  let _ = check()
  let touch = (Mode.Fast {}).touch
  touch()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn method_value_on_a_copy_binds_the_copy() {
    let input = r#"
enum Mode { Fast, Slow }

impl Mode {
  fn is_fast(self: Ref<Mode>) -> bool { self.* == Mode.Fast }
}

fn test() -> bool {
  let mut original = Mode.Fast
  let copied = original
  let f = copied.is_fast
  original = Mode.Slow
  let _ = original
  f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_enum_with_257_variants_is_a_uint16() {
    let variants: Vec<String> = (0..257).map(|index| format!("V{index}")).collect();
    let input = format!("enum Many {{ {} }}\n", variants.join(", "));
    let go_code = emit(&input).go_code();
    assert!(
        go_code.contains("type many uint16") && go_code.contains("manyV0 many = iota"),
        "an enum with more than 256 unit variants is a `uint16`, got:\n{go_code}"
    );
}

#[test]
fn enum_variant_construction_simple() {
    let input = r#"
enum Color { Red, Green, Blue }

fn test() -> Color {
  Color.Red
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_variant_construction_with_data() {
    let input = r#"
fn test() -> Option<int> {
  Some(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_variant_through_alias_of_generic_enum() {
    let input = r#"
enum Shape<T> {
  Dot(T),
  Rect { w: T, h: T },
}

type IntShape = Shape<int>

fn test() -> IntShape {
  IntShape.Rect { w: 2, h: 3 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_enum_with_constrained_impl_make_functions() {
    let input = r#"
interface Displayable {
  fn display() -> string
}

enum Either<L: Displayable, R: Displayable> {
  Left(L),
  Right(R),
}

impl<L: Displayable, R: Displayable> Either<L, R> {
  fn display(self) -> string {
    match self {
      Either.Left(l) => {
        let s = l.display()
        f"Left({s})"
      },
      Either.Right(r) => {
        let s = r.display()
        f"Right({s})"
      },
    }
  }
}

struct Name { value: string }
impl Name { fn display(self) -> string { self.value } }

fn test() -> Either<Name, Name> {
  Either.Left(Name { value: "hello" })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn simple_type_alias() {
    let input = r#"
type UserId = int
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_with_generic() {
    let input = r#"
type IntBox = Box<int>

struct Box<T> { value: T }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn non_generic_alias_pins_unconstrained_type_param() {
    let input = r#"
struct Phantom<T, P> { pub value: T }

type IntPhantom = Phantom<int, string>

fn make() -> IntPhantom {
  IntPhantom { value: 7, .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_field_access() {
    let input = r#"
struct Point { pub x: int, pub y: int }

type Location = Point

fn get_x(loc: Location) -> int {
  loc.x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_in_return_type() {
    let input = r#"
struct Point { pub x: int, pub y: int }

type Location = Point

fn origin() -> Location {
  Point { x: 0, y: 0 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_generic_in_param_and_return() {
    let input = r#"
type Numbers = Slice<int>

fn sum(nums: Numbers) -> int {
  let mut total = 0
  for n in nums {
    total += n
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_in_struct_field() {
    let input = r#"
struct Inner { pub val: int }

type Wrapper = Inner

struct Outer { pub item: Wrapper }

fn get_val(o: Outer) -> int {
  o.item.val
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_type_alias_preserved_at_use_sites() {
    let input = r#"
type Pair = (int, int)

struct Holder { p: Pair }

fn use_it(h: Holder, x: Pair) -> int { h.p.0 + x.1 }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn direct_tuple_field_stays_expanded() {
    let input = r#"
struct Holder { p: (int, int) }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_chained() {
    let input = r#"
struct Point { pub x: int, pub y: int }

type Location = Point
type GeoPoint = Location

fn origin() -> GeoPoint {
  Point { x: 0, y: 0 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_chained_slice_iter_and_index() {
    let input = r#"
type Numbers = Slice<int>
type MoreNumbers = Numbers

fn first(nums: MoreNumbers) -> int {
  nums[0]
}

fn sum(nums: MoreNumbers) -> int {
  let mut total = 0
  for n in nums {
    total += n
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_block_generic() {
    let input = r#"
struct Box<T> { value: T }

impl<T> Box<T> {
  fn new(value: T) -> Box<T> {
    Box { value: value }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_block_bare_self() {
    let input = r#"
struct Point { x: int, y: int }

impl Point {
  fn sum(self) -> int {
    self.x + self.y
  }
}

fn main() {
  let p = Point { x: 10, y: 20 };
  let s = p.sum();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_block_bare_self_generic() {
    let input = r#"
struct Container<T> { value: T }

impl<T> Container<T> {
  fn get(self) -> T {
    self.value
  }
}

fn main() {
  let c = Container { value: 42 };
  let v = c.get();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_static_method_inferred() {
    let input = r#"
struct Box<T> { value: T }

impl<T> Box<T> {
  fn new(value: T) -> Box<T> {
    Box { value: value }
  }
}

fn main() -> int {
  let b: Box<int> = Box.new(42);
  b.value
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_static_method_uses_receiver_bound() {
    let input = r#"
struct Box<T: Comparable> { value: T }

impl<U> Box<U> {
  fn new(value: U) -> Box<U> {
    Box { value: value }
  }
}

fn main() -> int {
  let b = Box.new(42)
  b.value
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_static_method_explicit_type_arg() {
    let input = r#"
struct Box<T> { value: T }

impl<T> Box<T> {
  fn new(value: T) -> Box<T> {
    Box { value: value }
  }
}

fn main() -> int {
  let b = Box.new<int>(42);
  b.value
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_receiver_method_ufcs_explicit_type_arg() {
    let input = r#"
struct Box<T> { value: T }

impl<T> Box<T> {
  fn get(self) -> T {
    self.value
  }
}

fn main() -> int {
  let b = Box { value: 42 };
  Box.get<int>(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_fn_explicit_unknown_type_arg() {
    let input = r#"
fn foo<T>(args: T) -> T {
  args
}

fn test() {
  let result = foo<Unknown>("Lilian")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_enum_variant_non_t_data_needs_type_arg() {
    let input = r#"
enum MyResult<T> {
  Ok(T),
  Fail(string),
}

fn main() {
  let ok: MyResult<int> = MyResult.Ok(42);
  let fail: MyResult<int> = MyResult.Fail("oops");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_type() {
    let input = r#"
fn test() {
  (42, "hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_destructuring() {
    let input = r#"
fn test() -> int {
  let pair = (10, 20);
  let (a, b) = pair;
  a + b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_pattern_in_function_param() {
    let input = r#"
fn sum((x, y): (int, int)) -> int {
  x + y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_return_annotation() {
    let input = r#"
fn get_pair() -> (int, string) {
  (42, "hello")
}

fn test() {
  let (x, y) = get_pair();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_generic_struct() {
    let input = r#"
struct Box<T> { value: T }

fn test() -> Box<Box<int>> {
  Box { value: Box { value: 42 } }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_simple() {
    let input = r#"
import "go:fmt"

interface Drawable {
  fn draw();
}

fn test() {
  fmt.Print("Interfaces work")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_with_methods() {
    let input = r#"
import "go:fmt"

interface Reader {
  fn read() -> int;
  fn close();
}

fn test() {
  fmt.Print("Interface with methods")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_with_generics() {
    let input = r#"
import "go:fmt"

interface Container<T> {
  fn get() -> T;
  fn set(value: T);
}

fn test() {
  fmt.Print("Generic interface")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_self_referential_fbound_erased() {
    let input = r#"
pub interface Cloner<T: Cloner<T>> {
  fn clone() -> T
}

struct Foo{}

impl Foo {
  fn clone(self) -> Foo { Foo{} }
}

fn squiggle<A: Cloner<B>, B>(_: A, _: B) {}

fn main() {
  squiggle(Foo{}, Foo{})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_methods_emit_without_receiver() {
    let input = r#"
interface Greetable {
  fn greet() -> string;
  fn name() -> string;
  fn reset();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_enum_with_variant_field() {
    let input = r#"
enum MyResult<T> { Success(T), Failure }

fn test() -> MyResult<int> {
  MyResult.Success(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_enum_with_multiple_variant_fields() {
    let input = r#"
enum Either<L, R> { Left(L), Right(R) }

fn test() -> Either<int, string> {
  Either.Left(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_spread_update() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> Point {
  let p = Point { x: 1, y: 2 };
  Point { x: 10, ..p }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_spread_update_multiple_fields() {
    let input = r#"
struct Config { host: string, port: int, timeout: int }

fn test() -> Config {
  let default_config = Config { host: "localhost", port: 8080, timeout: 30 };
  Config { port: 9000, timeout: 60, ..default_config }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_spread_only() {
    let input = r#"
struct Point { x: int, y: int }

fn test() -> Point {
  let base = Point { x: 1, y: 2 };
  Point { ..base }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_spread_update_public_fields() {
    let input = r#"
struct Point { pub x: int, pub y: int }

fn test() -> Point {
  let p = Point { x: 1, y: 2 };
  Point { x: 10, ..p }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_spread_temp_var_no_collision() {
    let input = r#"
import "go:fmt"

struct Point { x: int, y: int }

fn main() {
  let p1 = Point { x: 1, y: 2 }
  let p2 = Point { x: 3, ..p1 }
  let copy_1 = 7
  fmt.Println(p2.x, copy_1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_update_writes_a_dead_base_in_place() {
    let input = r#"
struct P { a: int, b: int, c: int }

impl P {
  fn ptr(self: Ref<P>) -> Ref<P> { self }
}

fn own_field(p: P) -> P { P { a: p.a + 1, ..p } }

fn later_field(p: P) -> P { P { a: p.b, b: 50, ..p } }

fn swap(p: P) -> P { P { a: p.b, b: p.a, ..p } }

fn whole_after_a_write(p: P, f: fn(P) -> int) -> P { P { a: 10, b: f(p), ..p } }

fn read_after(p: P) -> int {
  let q = P { a: 5, ..p }
  q.a + p.a
}

fn address_before(p: P) -> P {
  let r = p.ptr()
  let q = P { a: r.a + 1, ..p }
  q
}

fn per_element(ps: Slice<P>) -> Slice<P> {
  let mut out: Slice<P> = []
  for p in ps {
    out = out.append(P { b: p.b + 1, ..p })
  }
  out
}

fn captured(p: P) -> fn(int) -> P {
  |x: int| P { b: x, ..p }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_update_copies_the_base_once() {
    let input = r#"
struct Config { debug: bool, port: int, tags: Slice<string> }

fn next() -> int { 8080 }

fn tweak(c: Config) -> Config {
  let out = Config { debug: true, port: next(), ..c }
  out
}

fn with_tags(c: Config) -> Config {
  Config { tags: c.tags.clone(), ..c }
}

fn rebound(start: Config) -> Config {
  let mut c = start
  let mut reset = || -> int {
    c = Config { debug: false, port: 0, tags: [] }
    1
  }
  let out = Config { port: reset(), ..c }
  out
}

fn shadowed(base: Config) -> int {
  let out = base
  {
    let out = Config { port: out.port + 1, ..base }
    out.port
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_spread_field_before_base_eval_order() {
    let input = r#"
import "go:fmt"

struct Point { x: int, y: int }

fn make_x() -> int { fmt.Println("x"); 1 }
fn make_base() -> Point { fmt.Println("base"); Point { x: 0, y: 0 } }

fn main() {
  let _ = Point { x: make_x(), ..make_base() }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn none_field_omitted_from_fresh_struct() {
    let input = r#"
struct Person { name: string, email: Option<string> }

fn fresh(name: string) -> Person { Person { name, email: None } }

fn clear(person: Person) -> Person { Person { email: None, ..person } }

fn lookup(log: Channel<int>) -> Option<string> {
  log.send(1)
  None
}

fn test() {
  let old = Person { name: "a", email: Some("old") }
  if !fresh("b").email.is_none() {
    panic("a fresh email should be None")
  }
  if !clear(old).email.is_none() {
    panic("a cleared email should be None")
  }
  if !old.email.is_some() {
    panic("an update should leave the original alone")
  }
  let log = Channel.buffered<int>(4)
  let looked_up = Person { name: "d", email: lookup(log) }
  if !looked_up.email.is_none() {
    panic("a looked-up email should be None")
  }
  if log.length() != 1 {
    panic(f"expected one lookup, got {log.length()}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn none_field_before_effectful_field() {
    let input = r#"
import "go:fmt"

struct Person { name: string, email: Option<string> }

fn marked_name() -> string { fmt.Println("name once"); "c" }

fn test() -> Person {
  Person { email: None, name: marked_name() }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn none_field_kept_in_enum_variant() {
    let input = r#"
enum Slot {
  Filled { email: Option<string> },
  Empty,
}

fn test() -> Slot {
  Slot.Filled { email: None }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn none_field_omitted_when_struct_autofills() {
    let input = r#"
struct Person { name: string, email: Option<string> }

fn explicit() -> Person {
  Person { email: None, .. }
}

fn unspecified() -> Person {
  Person { name: "x", .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn empty_struct_literal() {
    let input = r#"
struct Empty {}

fn test() -> Empty {
  Empty {}
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_type_definition() {
    let input = r#"
fn test(m: Map<string, int>) -> int {
  m["key"]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_exclusive() {
    let input = r#"
fn test(arr: Slice<int>) -> Slice<int> {
  arr[1..4]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_inclusive() {
    let input = r#"
fn test(arr: Slice<int>) -> Slice<int> {
  arr[1..=4]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_from() {
    let input = r#"
fn test(arr: Slice<int>) -> Slice<int> {
  arr[2..]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_to() {
    let input = r#"
fn test(arr: Slice<int>) -> Slice<int> {
  arr[..3]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn slice_range_full() {
    let input = r#"
fn test(arr: Slice<int>) -> Slice<int> {
  arr[..]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn mutable_subslice_cloned() {
    let input = r#"
fn test(arr: Slice<int>) {
  let view = arr[1..4]
  let mut owned = arr[1..4].clone()
  owned[0] = 99
  let _ = view
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn mutable_subslice_through_alias_cloned() {
    let input = r#"
type Numbers = Slice<int>

fn test() {
  let xs: Numbers = [1, 2, 3]
  let mut part = xs[0..2].clone()
  part[0] = 99
  let _ = xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn immutable_subslice_through_alias_capacity_capped() {
    let input = r#"
type Numbers = Slice<int>

fn test() {
  let xs: Numbers = [1, 2, 3]
  let view = xs[0..2]
  let grown = view.append(9)
  let _ = grown
  let _ = xs
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_field_access() {
    let input = r#"
fn test() -> int {
  let r = 0..10;
  r.start + r.end
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_struct_literal() {
    let input = r#"
fn test() -> int {
  let r: Range<int> = Range{ start: 0, end: 10 };
  r.start + r.end
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn range_ref_field_access() {
    let input = r#"
fn get_start(r: Ref<Range<int>>) -> int {
  r.start
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_struct() {
    let input = r#"
/// A 2D point with x and y coordinates.
struct Point { x: int, y: int }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_struct_fields() {
    let input = r#"
/// A user in the system.
struct User {
  /// The user's display name.
  pub name: string,
  /// The user's age in years.
  age: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_enum() {
    let input = r#"
/// Represents the status of a task.
enum Status { Pending, Running, Complete }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_enum_variants() {
    let input = r#"
/// Result of a network operation.
enum NetworkResult {
  /// The operation succeeded.
  Success,
  /// The operation timed out.
  Timeout,
  /// The operation failed with an error code.
  Error(int),
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_type_alias() {
    let input = r#"
/// A unique identifier for a user.
type UserId = int
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_interface() {
    let input = r#"
/// Types that can be displayed as text.
interface Displayable {
  fn display() -> string;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_const() {
    let input = r#"
/// The maximum number of connections.
const MAX_CONNECTIONS: int = 100
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_on_impl_method() {
    let input = r#"
struct Counter { count: int }

impl Counter {
  /// Creates a new counter starting at zero.
  fn new() -> Counter {
    Counter { count: 0 }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_starts_with_const_name() {
    let input = r#"
/// MAX_RETRIES is the retry limit.
pub const MAX_RETRIES: int = 3
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_starts_with_method_name() {
    let input = r#"
struct Counter { count: int }

impl Counter {
  /// new_counter builds a counter at zero.
  fn new_counter() -> Counter { Counter { count: 0 } }

  /// get_count returns the count.
  pub fn get_count(self) -> int { self.count }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_starts_with_struct_name() {
    let input = r#"
/// len counts items.
struct len { items: int }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_starts_with_field_name() {
    let input = r#"
struct User {
  /// user_id is the key.
  pub user_id: string,
  /// created_at is the creation time.
  created_at: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_starts_with_embedded_field_name() {
    let input = r#"
struct len { items: int }

struct Outer {
  /// len holds the items.
  embed len,
}

fn items(outer: Outer) -> int {
  let inner = outer.len
  inner.items
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn doc_comment_starts_with_enum_name() {
    let input = r#"
/// cap is a size class.
enum cap { Small, Large }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_single_field_def() {
    let input = r#"
struct UserId(int)
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pointer_backed_newtype_emits_no_stringer() {
    let input = r#"
struct Handle(Ref<int>)
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_single_field_construction() {
    let input = r#"
struct UserId(int)

fn test() -> UserId {
  UserId(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_single_field_access() {
    let input = r#"
struct UserId(int)

fn test(id: UserId) -> int {
  id.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_over_result_less_func_field_access() {
    let input = r#"
struct Cb(fn(int) -> ())

fn test(cb: Cb) {
  cb.0(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_over_func_with_result_field_access() {
    let input = r#"
struct Mapper(fn(int) -> int)

fn test(m: Mapper) -> int {
  m.0(21)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_over_receive_only_channel_field_access() {
    let input = r#"
struct Ticks(Receiver<int>)

fn test(t: Ticks) -> Receiver<int> {
  t.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn display_newtype_over_func_parenthesizes() {
    let input = r#"
#[display]
struct Cb(fn(int) -> ())
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_over_func_keeps_name_in_function_parameter() {
    let input = r#"
#[display]
struct Cb(fn(int) -> ())

fn apply(g: fn(Cb) -> string, c: Cb) -> string {
  g(c)
}

fn main() {
  let cb = Cb(|_| {})
  let _ = apply(|c| c.to_string(), cb)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_over_type_named_like_func_keyword() {
    let input = r#"
struct funcRegistry { pub n: int }
struct Holder(funcRegistry)

fn test(h: Holder) -> int {
  h.0.n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_field_autofill_casts() {
    let input = r#"
struct GameModeParam(string)

struct Inner { pub x: int }
struct Wrapper(Inner)

struct Name(string)
struct DoubleName(Name)

struct Command {
  pub gamemode: GameModeParam,
  pub wrapper: Wrapper,
  pub double: DoubleName,
}

fn register() -> Command {
  Command { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_field_autofill_uses_f_names() {
    let input = r#"
struct MP(int, string)

struct Holder {
  pub p: MP,
}

fn make() -> Holder {
  Holder { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_field_autofill_uses_constructor() {
    let input = r#"
struct Probe {
  pub pair: (int, string),
  pub nested: (Option<int>, (int, int)),
}

fn make() -> Probe {
  Probe { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_field_autofill_zeros_carry_their_element_types() {
    let input = r#"
type Meters = float64
type Count = int
struct Ticket(int)
struct Weight(float64)

struct Probe {
  pub plain: (int, string),
  pub floaty: (int, float64),
  pub small: (float32, uint8),
  pub bytes: (byte, string),
  pub aliased: (Meters, int),
  pub alias_of_int: (Count, string),
  pub newtype: (Ticket, int),
  pub newtype_float: (Weight, int),
  pub nested: (int, (int, float64)),
}

fn make() -> Probe {
  Probe { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn autofill_omits_zero_fields_and_keeps_maps() {
    let input = r#"
struct Counter {
  label: string,
  i: int,
  rows: int,
  ratio: float64,
  done: bool,
  parent: Option<int>,
  tags: Slice<string>,
  hits: Map<string, int>,
}

fn make() -> Counter {
  Counter { label: "x", .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_tuple_return_zero_is_a_composite_literal() {
    let input = r#"
fn pair(ok: bool) -> Option<(string, int)> {
  if ok { Some(("a", 1)) } else { None }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_multi_field_def() {
    let input = r#"
struct Point(int, int)
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_multi_field_construction() {
    let input = r#"
struct Point(int, int)

fn test() -> Point {
  Point(10, 20)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_multi_field_access() {
    let input = r#"
struct Point(int, int)

fn test(p: Point) -> int {
  p.0 + p.1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_generic_single_field() {
    let input = r#"
struct Wrapper<T>(T)

fn test() -> Wrapper<int> {
  Wrapper(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_generic_multi_field() {
    let input = r#"
struct Pair<A, B>(A, B)

fn test() -> Pair<int, string> {
  Pair(42, "hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_zero_field() {
    let input = r#"
struct Marker()

fn test() -> Marker {
  Marker()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_method_self_access() {
    let input = r#"
struct Point(int, int)

impl Point {
  fn x(self: Point) -> int {
    self.0
  }

  fn sum(self: Point) -> int {
    self.0 + self.1
  }
}

fn test() -> int {
  let p = Point(10, 20);
  p.sum()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_generic_method() {
    let input = r#"
struct Wrapper<T>(T)

impl<T> Wrapper<T> {
  fn unwrap(self: Wrapper<T>) -> T {
    self.0
  }
}

fn test() -> int {
  let w = Wrapper(42);
  w.unwrap()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_if_let() {
    let input = r#"
struct Point(int, int)

fn test(p: Option<Point>) -> int {
  if let Some(Point(x, y)) = p {
    x + y
  } else {
    0
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_match_guard() {
    let input = r#"
struct Point(int, int)

fn test(p: Point) -> int {
  match p {
    Point(x, y) if x > 0 => x + y,
    Point(_, y) => y,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_bound_method_call() {
    let input = r#"
import "go:fmt"

interface Stringer {
  fn string_value() -> string
}

fn print_it<T: Stringer>(x: T) {
  let s = x.string_value();
  fmt.Print(f"{s}\n");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_tag() {
    let input = r#"
#[json]
struct User {
  name: string,
  age: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_snake_case() {
    let input = r#"
#[json(snake_case)]
struct User {
  first_name: string,
  last_name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_omitempty() {
    let input = r#"
#[json]
struct User {
  #[json(omitempty)]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_name_override() {
    let input = r#"
#[json]
struct User {
  #[json("userName")]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_skip() {
    let input = r#"
#[json]
struct User {
  #[json(skip)]
  password: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_multiple_tags() {
    let input = r#"
#[json]
#[db]
struct User {
  #[json(omitempty)]
  #[db("user_name")]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_tag_raw_mode() {
    let input = r#"
#[tag]
struct User {
  #[tag(`json:"name,omitempty" validate:"required"`)]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_tag_value_with_backtick_is_an_interpreted_string() {
    let input = r#"
struct Row {
  #[tag("note", "a`b")]
  pub name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_tag_structured_defaults() {
    let input = r#"
#[tag("bson", snake_case)]
struct User {
  userName: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_negated_omitempty() {
    let input = r#"
#[json(omitempty)]
struct User {
  #[json(!omitempty)]
  id: int,
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn later_struct_tag_attribute_can_disable_omitempty() {
    let input = r#"
#[json(omitempty)]
#[json(!omitempty)]
struct User {
  id: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_snake_case_oauth() {
    let input = r#"
#[json(snake_case)]
struct Auth {
  OAuth2Token: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_tag_ordering() {
    let input = r#"
#[yaml]
#[json]
#[xml]
#[db]
struct User {
  #[yaml("user")]
  #[json("user")]
  #[xml("user")]
  #[db("user")]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_option_omitempty() {
    let input = r#"
#[json(omitempty)]
struct User {
  name: string,
  email: Option<string>,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_tag_json_omitempty_option() {
    let input = r#"
struct User {
  #[tag("json", omitempty)]
  email: Option<string>,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_omitzero() {
    let input = r#"
#[json]
struct User {
  #[json(omitzero)]
  created: Array<int, 2>,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_json_omitempty_and_omitzero() {
    let input = r#"
#[json]
struct User {
  #[json(omitempty, omitzero)]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_level_omitzero_reaches_fields() {
    let input = r#"
#[json(omitzero)]
struct User {
  id: int,
  #[json(!omitzero)]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn negated_omitzero_keeps_option_omitempty() {
    let input = r#"
#[json]
struct User {
  #[json(omitempty, !omitzero)]
  email: Option<string>,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_yaml_option_omitempty() {
    let input = r#"
#[yaml(omitempty)]
struct User {
  name: string,
  email: Option<string>,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_multiple_raw_tags() {
    let input = r#"
#[tag("validate")]
#[tag("custom")]
struct User {
  #[tag(`validate:"required"`)]
  #[tag(`custom:"foo"`)]
  name: string,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_with_option_alias_omitempty() {
    let input = r#"
type Maybe<T> = Option<T>

#[json(omitempty)]
struct User {
  name: Maybe<string>,
  email: Option<string>,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_alias_of_option_in_return_position() {
    let input = r#"
type Maybe<T> = Option<T>

fn test() -> Maybe<int> {
  Some(42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binds_call_returning_option_alias() {
    let input = r#"
type MyOpt = Option<int>

fn source() -> MyOpt {
  Some(3)
}

fn main() {
  let a = source()
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binds_call_returning_result_alias() {
    let input = r#"
type MyRes = Result<int, error>

fn source() -> MyRes {
  Ok(3)
}

fn main() {
  let a = source()
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binds_call_returning_partial_alias() {
    let input = r#"
type MyPartial = Partial<int, error>

fn source() -> MyPartial {
  Partial.Ok(3)
}

fn main() {
  let a = source()
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_binds_call_returning_nullable_option_alias() {
    let input = r#"
struct Point {
  pub x: int,
}

type MaybePoint = Option<Ref<Point>>

fn source(p: Ref<Point>) -> MaybePoint {
  Some(p)
}

fn main() {
  let point = Point { x: 1 }
  let a = source(&point)
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagates_call_returning_result_alias() {
    let input = r#"
type MyRes = Result<int, error>

fn source() -> MyRes {
  Ok(5)
}

fn consume() -> Result<int, error> {
  let n = source()?
  Ok(n + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagates_call_returning_option_alias() {
    let input = r#"
type MyOpt = Option<int>

fn source() -> MyOpt {
  Some(5)
}

fn consume() -> Option<int> {
  let n = source()?
  Some(n + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn try_block_annotated_with_result_alias() {
    let input = r#"
type MyRes = Result<int, error>

fn source() -> MyRes {
  Ok(5)
}

fn main() {
  let r: MyRes = try {
    let n = source()?
    n + 1
  }
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recover_block_annotated_with_result_alias() {
    let input = r#"
type Recovered = Result<int, PanicValue>

fn main() {
  let r: Recovered = recover {
    42
  }
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tail_call_forwards_option_alias_return() {
    let input = r#"
type MyOpt = Option<int>

fn source() -> MyOpt {
  Some(3)
}

fn forward() -> MyOpt {
  source()
}

fn main() {
  let _ = forward()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn function_value_passed_to_result_alias_callback() {
    let input = r#"
type MyRes = Result<int, error>

fn make(x: int) -> Result<int, error> {
  Ok(x)
}

fn apply(f: fn(int) -> MyRes) -> MyRes {
  f(1)
}

fn main() {
  let _ = apply(make)
  let _ = apply(Ok)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn function_value_passed_to_generic_result_alias_callback() {
    let input = r#"
type Res<T> = Result<T, error>

fn make(x: int) -> Result<int, error> {
  Ok(x)
}

fn apply(f: fn(int) -> Res<int>) -> Res<int> {
  f(1)
}

fn main() {
  let _ = apply(make)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn constructor_passed_to_option_alias_callback() {
    let input = r#"
type MyOpt = Option<int>

fn apply(f: fn(int) -> MyOpt) -> MyOpt {
  f(1)
}

fn main() {
  let _ = apply(Some)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn prelude_type_shadowing_struct_and_methods() {
    let input = r#"
struct Span {
  start: int,
  end: int,
}

impl Span {
  fn new(start: int, end: int) -> Span {
    Span { start: start, end: end }
  }

  fn contains(self: Span, val: int) -> bool {
    val >= self.start && val < self.end
  }

  fn len(self: Span) -> int {
    self.end - self.start
  }
}

fn test() -> int {
  let r = Span.new(0, 10);
  r.len()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_tree() {
    let input = r#"
enum Tree {
  Leaf(int),
  Node(Tree, Tree),
}

fn test() -> Tree {
  Tree.Node(Tree.Leaf(1), Tree.Leaf(2))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_layout_keeps_value_function_and_recursive_fields_distinct() {
    let input = r#"
enum Node {
  Value(int),
  Callback(fn() -> int),
  Child(Node),
}

fn read(node: Node) -> int {
  match node {
    Node.Value(value) => value,
    Node.Callback(call) => call(),
    Node.Child(child) => read(child),
  }
}

fn main() {
  if read(Node.Child(Node.Callback(|| 7))) != 7 { panic("wrong field layout") }
  if read(Node.Value(3)) != 3 { panic("wrong value field") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_function_vs_constructor() {
    let input = r#"
struct Point(int, int)

fn add_points(a: Point, b: Point) -> Point {
  let Point(x1, y1) = a;
  let Point(x2, y2) = b;
  Point(x1 + x2, y1 + y2)
}

fn test() -> Point {
  let p1 = Point(1, 2);
  let p2 = Point(3, 4);
  add_points(p1, p2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn single_field_tuple_struct_destructure() {
    let input = r#"
struct Wrapper(int)

fn test() -> int {
  let w = Wrapper(42);
  let Wrapper(val) = w;
  val
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_generic_enum_list() {
    let input = r#"
enum List<T> {
  Nil,
  Cons(T, List<T>)
}

fn test() -> List<int> {
  List.Cons(1, List.Cons(2, List.Nil))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_ref_argument_no_double_pointer() {
    let input = r#"
enum List {
  Cons(int, Ref<List>),
  Nil,
}

fn test() -> List {
  let nil = List.Nil;
  List.Cons(3, &nil)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_ref_value_no_double_pointer() {
    let input = r#"
enum Tree {
  Leaf(int),
  Node(Ref<Tree>, Ref<Tree>),
}

fn leaf(n: int) -> Ref<Tree> {
  let t = Tree.Leaf(n);
  &t
}

fn node(l: Ref<Tree>, r: Ref<Tree>) -> Ref<Tree> {
  let t = Tree.Node(l, r);
  &t
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_pattern_match_derefs_pointer() {
    let input = r#"
enum List {
  Cons(int, List),
  Nil,
}

fn list_sum(l: List) -> int {
  match l {
    List.Cons(head, tail) => head + list_sum(tail),
    List.Nil => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_indirect_through_struct() {
    let input = r#"
enum Tree {
  Leaf(int),
  Node(Pair),
}

struct Pair {
  l: Tree,
  r: Tree,
}

fn sum(t: Tree) -> int {
  match t {
    Tree.Leaf(n) => n,
    Tree.Node(p) => sum(p.l) + sum(p.r),
  }
}

fn test() -> Tree {
  Tree.Node(Pair { l: Tree.Leaf(1), r: Tree.Leaf(2) })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_through_array_payload() {
    let input = r#"
enum Tree {
  Leaf(int),
  Node(Array<Tree, 2>),
}

fn sum(t: Tree) -> int {
  match t {
    Tree.Leaf(n) => n,
    Tree.Node(kids) => sum(kids[0]) + sum(kids[1]),
  }
}

fn test() -> Tree {
  Tree.Node([Tree.Leaf(1), Tree.Leaf(2)])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_generic_enum_payload_wrapped() {
    let input = r#"
enum Cycle<T> {
  End,
  Next(Link<T>),
}

struct Link<T> {
  pub value: T,
  pub next: Cycle<T>,
}

fn total(c: Cycle<int>) -> int {
  match c {
    Cycle.End => 0,
    Cycle.Next(l) => l.value + total(l.next),
  }
}

fn test() -> int {
  total(Cycle.Next(Link { value: 5, next: Cycle.Next(Link { value: 6, next: Cycle.End }) }))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enums_mutual() {
    let input = r#"
enum A {
  End,
  X(B),
}

enum B {
  Y(A),
}

fn test() -> A {
  A.X(B.Y(A.End))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_indirect_through_mixed_generic_instantiations() {
    let input = r#"
enum Tree {
  Leaf,
  Node(Outer),
}

struct Outer {
  a: Box<int>,
  b: Box<Tree>,
}

struct Box<T> {
  value: T,
}

fn test() -> Tree {
  Tree.Node(Outer { a: Box { value: 1 }, b: Box { value: Tree.Leaf } })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn recursive_enum_indirect_through_alias() {
    let input = r#"
enum Tree {
  Leaf(int),
  Node(P),
}

type P = Pair

struct Pair {
  l: Tree,
  r: Tree,
}

fn test() -> Tree {
  Tree.Node(Pair { l: Tree.Leaf(1), r: Tree.Leaf(2) })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pub_field_assignment_capitalizes() {
    let input = r#"
pub struct Counter {
  pub value: int,
}

fn test() {
  let mut c = Counter { value: 0 };
  c.value = 10
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_static_method_emits_type_params() {
    let input = r#"
struct Stack<T> { items: Slice<T> }

impl<T> Stack<T> {
  fn new() -> Stack<T> {
    Stack { items: [] }
  }
}

fn test() {
  let s: Stack<int> = Stack.new();
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn method_call_on_enum_variant() {
    let input = r#"
enum Color { Red, Green, Blue }

impl Color {
  fn name(self) -> string {
    match self {
      Color.Red => "red",
      Color.Green => "green",
      Color.Blue => "blue",
    }
  }
}

fn test() -> string {
  Color.Red.name()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn void_fn_in_tuple_return_type() {
    let input = r#"
fn make_pair() -> (fn() -> int, fn()) {
  let get = || -> int { 42 };
  let inc = || { };
  (get, inc)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_static_method_non_inferred_type_arg() {
    let input = r#"
struct Container<T> {
  items: Slice<T>,
  label: string,
}

impl<T> Container<T> {
  fn new(label: string) -> Container<T> {
    Container { items: Slice.new<T>(), label }
  }
}

fn test() -> string {
  let c = Container.new<int>("numbers")
  c.label
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn function_type_alias_callable() {
    let input = r#"
type Transformer = fn(int) -> int

fn apply(t: Transformer, val: int) -> int {
  t(val)
}

fn double(x: int) -> int {
  x * 2
}

fn test() -> int {
  apply(double, 21)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_struct_variant_with_ref_field() {
    let input = r#"
enum Tree {
  Leaf(int),
  Node { value: int, left: Ref<Tree>, right: Ref<Tree> },
}

fn test() -> Tree {
  let l = Tree.Leaf(1);
  let r = Tree.Leaf(2);
  Tree.Node { value: 0, left: &l, right: &r }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ok_with_same_type_params() {
    let input = r#"
fn test() -> Result<string, string> {
  Ok("hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_tuple_variant_with_fn_type() {
    let input = r#"
enum Transform<T> {
  Identity,
  Apply(fn(T) -> T),
}

fn test() -> int {
  let t = Transform.Apply(|x: int| x + 1);
  match t {
    Transform.Identity => 0,
    Transform.Apply(f) => f(41),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_interface_constraint_with_type_args() {
    let input = r#"
interface Mapper<A, B> {
  fn map_value(a: A) -> B
}

fn apply_mapper<M: Mapper<int, string>>(m: M, val: int) -> string {
  m.map_value(val)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bounded_generic_accepts_reference_type_argument() {
    let input = r#"
interface Counter {
  fn increment()
}

struct Hits {
  total: int,
}

impl Hits {
  fn increment(self: mut Ref<Hits>) {
    self.total += 1
  }
}

fn increment_all<T: Counter>(items: Slice<T>) {
  for item in items {
    item.increment()
  }
}

fn test() {
  let mut home = Hits { total: 0 }
  let mut away = Hits { total: 3 }
  increment_all([&home, &away])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_bounded_generic_explicit_deref() {
    let input = r#"
interface Greetable {
  fn greet() -> string
}

struct Person { name: string }

impl Person {
  fn greet(self) -> string { f"Hello, {self.name}" }
}

fn greet_ref<T: Greetable>(item: Ref<T>) -> string {
  item.*.greet()
}

fn test() {
  let p = Person { name: "Alice" }
  greet_ref(&p)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_builtin_bounded_generic_stays_a_pointer() {
    let input = r#"
fn store_if_new<T: Comparable>(slot: mut Ref<T>, value: T) -> bool {
  if slot.* == value {
    return false
  }
  slot.* = value
  true
}

fn store_if_larger<T: Ordered>(slot: mut Ref<T>, value: T) {
  if value > slot.* {
    slot.* = value
  }
}

fn test() {
  let mut count = 7
  let _ = store_if_new(&count, 1)
  store_if_larger(&count, 2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_bounded_generic_in_value_position_stays_a_pointer() {
    let input = r#"
interface Speaker {
  fn speak() -> string
}

struct Person { name: string }

impl Person {
  fn speak(self) -> string { self.name }
}

fn set_speaker<T: Speaker>(slot: mut Ref<T>, value: T) -> string {
  slot.* = value
  slot.speak()
}

fn read_speaker<T: Speaker>(slot: Ref<T>) -> T {
  let _ = slot.speak()
  slot.*
}

fn test() {
  let mut p = Person { name: "a" }
  let _ = set_speaker(&p, Person { name: "b" })
  let _ = read_speaker(&p)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_bounded_generic_writes_through_the_pointer() {
    let input = r#"
interface Speaker {
  fn speak() -> string
}

struct Person { name: string }

impl Person {
  fn speak(self) -> string { self.name }
}

fn copy_over<T: Speaker>(dst: mut Ref<T>, src: Ref<T>) -> string {
  dst.* = src.*
  dst.speak()
}

fn test() {
  let mut a = Person { name: "a" }
  let b = Person { name: "b" }
  let _ = copy_over(&a, &b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_receiver_camel_cases_public_snake_case_field() {
    let input = r#"
struct Foo {
  pub bar_baz: string,
}

impl Foo {
  fn show(self: Ref<Foo>) -> string {
    self.bar_baz
  }
}

fn test() {
  let mut foo = Foo { bar_baz: "quux" }
  let _ = foo.show()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_map() {
    let input = r#"
fn test(m: Ref<Map<string, int>>) {
  let _ = m
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_slice() {
    let input = r#"
fn test(s: Ref<Slice<int>>) {
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_channel() {
    let input = r#"
fn test(c: Ref<Channel<string>>) {
  let _ = c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_slice_auto_deref_native_method() {
    let input = r#"
fn main() {
  let s = [1, 2, 3]
  let r = &s
  let _ = r.length()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_slice_auto_deref_for_loop() {
    let input = r#"
fn main() {
  let s = [1, 2, 3]
  let r = &s
  for v in r {
    let _ = v
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_collection_auto_deref_for_loop_yields_elements() {
    let input = r#"
fn main() {
  let s = [1, 2]
  let a: Array<int, 2> = [3, 4]
  let m = Map.from([("a", 5)])
  let rs = &s
  let ra = &a
  let rm = &m
  let mut total = 0
  for v in rs {
    let w = { v }
    total += w
  }
  for v in ra {
    total += v
  }
  for (_, v) in rm {
    total += v
  }
  if total != 15 { panic("wrong") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_ref_auto_deref_for_loop() {
    let input = r#"
fn sum(xs: Ref<Ref<Slice<int>>>, rs: Ref<Ref<Range<int>>>) -> int {
  let mut total = 0
  for v in xs {
    total += v
  }
  for v in rs {
    total += v
  }
  total
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_newtype_dot0_auto_deref() {
    let input = r#"
struct UserId(int)

fn main() {
  let id = UserId(5)
  let r = &id
  let _ = r.0
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_newtype_dot0_assignment_auto_deref() {
    let input = r#"
struct UserId(int)

fn main() {
  let mut id = UserId(1)
  let mut r = &id
  r.* = UserId(2)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_channel_auto_deref_select() {
    let input = r#"
fn main() {
  let ch = Channel.buffered<int>(1)
  ch.send(42)
  let r = &ch
  let _ = select {
    let Some(v) = r.receive() => v,
    _ => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_nested_field_assignment() {
    let input = r#"
struct Inner { x: int }
struct Wrap(Inner)

fn main() {
  let mut w = Wrap(Inner { x: 1 })
  let mut inner = w.0
  inner.x = 2
  w = Wrap(inner)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_slice_append() {
    let input = r#"
struct Wrap(Slice<int>)

fn main() {
  let mut w = Wrap([1])
  w = Wrap(w.0.append(2))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn double_newtype_nested_field_assignment() {
    let input = r#"
struct Inner { x: int }
struct A(Inner)
struct B(A)

fn main() {
  let mut w = B(A(Inner { x: 1 }))
  let mut inner = w.0.0
  inner.x = 2
  w = B(A(inner))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn double_newtype_slice_append() {
    let input = r#"
struct A(Slice<int>)
struct B(A)

fn main() {
  let mut w = B(A([]))
  w = B(A(w.0.0.append(1)))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn double_newtype_option_return_stays_nil_encoded() {
    let input = r#"
struct Handle(Ref<int>)
struct Alias(Handle)
struct Table(Map<string, int>)
struct Index(Table)

fn handle(present: bool, n: Ref<int>) -> Option<Alias> {
  if present { Some(Alias(Handle(n))) } else { None }
}

fn index(present: bool) -> Option<Index> {
  if present { Some(Index(Table(Map.new<string, int>()))) } else { None }
}

fn main() {
  let n = 1
  let _ = handle(true, &n)
  let _ = index(false)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn double_newtype_direct_assignment() {
    let input = r#"
struct A(int)
struct B(A)

fn main() {
  let mut w = B(A(1))
  w = B(A(2))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_concrete_generic_method() {
    let input = r#"
import "go:fmt"

type MyInt = int
type MyString = string

enum Either<L, R> {
  Left(L),
  Right(R),
}

impl Either<MyInt, MyString> {
  fn describe(self) -> MyString {
    match self {
      Either.Left(n) => fmt.Sprintf("int(%d)", n),
      Either.Right(s) => fmt.Sprintf("str(%s)", s),
    }
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_concrete_generic_call() {
    let input = r#"
import "go:fmt"

type MyInt = int
type MyString = string

enum Either<L, R> {
  Left(L),
  Right(R),
}

impl Either<MyInt, MyString> {
  fn describe(self) -> MyString {
    match self {
      Either.Left(n) => fmt.Sprintf("int(%d)", n),
      Either.Right(s) => fmt.Sprintf("str(%s)", s),
    }
  }
}

fn test() -> MyString {
  let e: Either<MyInt, MyString> = Either.Left(42)
  e.describe()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_method_pattern_binding_no_receiver_shadow() {
    let input = r#"
struct Node {
  pub value: int,
  pub next: Option<int>,
}

impl Node {
  fn sum(self) -> int {
    match self.next {
      Some(n) => self.value + n,
      None => self.value,
    }
  }
}

fn test() -> int {
  let node = Node { value: 10, next: Some(5) }
  node.sum()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pub_interface_methods_exported() {
    let input = r#"
pub interface Describable {
  fn describe() -> string
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn private_interface_methods_unexported() {
    let input = r#"
interface Describable {
  fn describe() -> string
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn pub_interface_impl_method_capitalized() {
    let input = r#"
pub interface Printable {
  fn display() -> string
}

struct Box {
  value: string,
}

impl Box {
  fn display(self) -> string {
    self.value
  }
}

fn describe(p: Printable) -> string {
  p.display()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ref_of_ref_collapses_in_codegen() {
    let input = r#"
fn test() {
  let mut x = 42
  let r1 = &x
  let r2 = &r1
  let val = r2.*
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn mutable_interface_var_uses_var_declaration() {
    let input = r#"
pub interface Printable {
  fn to_string() -> string
}

struct Box { label: string }
impl Box {
  pub fn to_string(self) -> string { self.label }
}

fn test() {
  let p: Printable = Box { label: "hello" }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn typed_let_loop_interface_declares_annotated_type() {
    let input = r#"
interface Printable {
  fn text() -> string
}

struct A {}
struct B {}

impl A { fn text(self) -> string { "a" } }
impl B { fn text(self) -> string { "b" } }

fn test() {
  let mut p: Printable = loop {
    break A {}
  }
  p = B {}
  let _ = p
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn typed_let_propagate_interface_declares_annotated_type() {
    let input = r#"
interface Printable {
  fn text() -> string
}

struct A {}
struct B {}

impl A { fn text(self) -> string { "a" } }
impl B { fn text(self) -> string { "b" } }

fn make_a() -> Result<A, string> { Ok(A {}) }

fn run() -> Result<(), string> {
  let mut p: Printable = make_a()?
  p = B {}
  let _ = p
  Ok(())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_tagged_struct_field_access() {
    let input = r#"
#[json]
struct User {
  name: string,
  age: int,
}

fn test() -> string {
  let u = User { name: "Alice", age: 30 };
  u.name
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_tagged_struct_field_access_before_definition() {
    let input = r#"
fn test() -> string {
  let u = User { name: "Alice", age: 30 };
  u.name
}

#[json]
struct User {
  name: string,
  age: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn assoc_fn_returning_option_self() {
    let input = r#"
struct Thing {
  name: string,
}

impl Thing {
  fn maybe_create(name: string) -> Option<Thing> {
    if name.length() > 0 { Some(Thing { name: name }) }
    else { None }
  }
}

fn test() -> Option<Thing> {
  Thing.maybe_create("hello")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_static_method_return_only_type_param() {
    let input = r#"
struct Container<T> {
  items: Slice<T>,
  name: string,
}

impl<T> Container<T> {
  fn new(name: string) -> Container<T> {
    Container { items: [], name: name }
  }
}

fn test() -> Container<string> {
  Container.new("things")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn function_type_alias() {
    let input = r#"
type IntPredicate = fn(int) -> bool

fn apply(f: IntPredicate, x: int) -> bool {
  f(x)
}

fn test() -> bool {
  apply(|x| x > 0, 42)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_enum_simple_no_payload() {
    let input = r#"
#[json]
enum Status { Active, Inactive, Suspended }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_enum_without_variants() {
    let input = r#"
#[json]
enum Nothing {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_enum_with_single_payload() {
    let input = r#"
#[json]
enum Shape {
  Circle(float64),
  Square(float64),
  Unknown,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_enum_with_multi_payload() {
    let input = r#"
#[json]
enum Shape {
  Rectangle(float64, float64),
  Point,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_enum_with_struct_variant() {
    let input = r#"
#[json]
enum Message {
  Move { x: int, y: int },
  Quit,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_marshal_json_method_without_json_attribute() {
    let input = r#"
enum Status {
  Ready,
}

impl Status {
  fn MarshalJSON(self) -> Result<Slice<byte>, error> {
    Ok([])
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_return_only_type_param_string_vs_int() {
    let input = r#"
enum Validated<T> { Valid(T), Invalid(string) }

struct ValidationResult<T> {
  value: Validated<T>,
  field_name: string,
}

impl<T> ValidationResult<T> {
  fn new_invalid(field: string, msg: string) -> ValidationResult<T> {
    ValidationResult { value: Validated.Invalid(msg), field_name: field }
  }
}

fn validate_positive(field: string, val: int) -> ValidationResult<int> {
  ValidationResult.new_invalid(field, "must be positive")
}

fn validate_non_empty(field: string, val: string) -> ValidationResult<string> {
  ValidationResult.new_invalid(field, "must not be empty")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_function_type_alias() {
    let input = r#"
type Transform<T> = fn(T) -> T

fn apply_transform<T>(val: T, f: Transform<T>) -> T {
  f(val)
}

fn test() -> int {
  apply_transform(42, |x| x + 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn user_defined_unit_enum() {
    let input = r#"
enum Tag { A, B, C }

fn test() -> bool {
  let u1 = Tag.A
  let u2 = Tag.B
  u1 == u2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn constrained_impl_block_emits_bound() {
    let input = r#"
interface Displayable {
  fn display() -> string
}

struct Labeled<T: Displayable> {
  label: string,
  value: T,
}

impl<T: Displayable> Labeled<T> {
  fn show(self) -> string {
    self.label
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn specialized_impl_uses_ufcs() {
    let input = r#"
type MyInt = int

struct Box<T> { val: T }

impl Box<MyInt> {
  fn doubled(self) -> MyInt { self.val * 2 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn specialized_impl_builtin_type_string() {
    let input = r#"
struct Wrapper<T> {
  value: T,
}

impl Wrapper<string> {
  fn greet(self) -> string {
    "hello"
  }
}

fn test() -> string {
  let w = Wrapper { value: "world" };
  w.greet()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn specialized_impl_builtin_type_int() {
    let input = r#"
struct Box<T> {
  item: T,
}

impl Box<int> {
  fn unwrap(self) -> int {
    self.item
  }
}

fn test() -> int {
  let b = Box { item: 42 };
  b.unwrap()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_repeated_type_var_uses_ufcs() {
    let input = r#"
struct Pair<A, B> {
  a: A,
  b: B,
}

impl<T> Pair<T, T> {
  fn first(self) -> T {
    self.a
  }
}

fn test() -> int {
  let p = Pair { a: 1, b: 2 };
  p.first()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_primitive_arg_uses_ufcs() {
    let input = r#"
struct Pair<A, B> {
  a: A,
  b: B,
}

impl<B> Pair<int, B> {
  fn left(self) -> int {
    self.a
  }
}

fn test() -> int {
  let p = Pair { a: 1, b: "x" };
  p.left()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_nominal_arg_uses_ufcs() {
    let input = r#"
struct User {
  name: string,
}

struct Pair<A, B> {
  a: A,
  b: B,
}

impl<B> Pair<User, B> {
  fn left(self) -> User {
    self.a
  }
}

fn test() -> string {
  let p = Pair { a: User { name: "x" }, b: 1 };
  p.left().name
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn specialized_impl_explicit_type_args() {
    let input = r#"
struct Box<T> { value: T }

impl Box<int> {
  fn keep<U>(self, x: U) -> U { x }
}

fn test() -> string {
  let b = Box { value: 1 };
  b.keep<string>("ok")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_repeated_explicit_type_args() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<T> Pair<T, T> {
  fn keep<U>(self, x: U) -> U { x }
}

fn test() -> string {
  let p = Pair { a: 1, b: 2 };
  p.keep<int, string>("ok")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn specialized_impl_return_only_type_args() {
    let input = r#"
struct Box<T> { value: T }

impl Box<int> {
  fn make<U>(self) -> U { panic("boom") }
}

fn test() {
  let b = Box { value: 1 };
  let x: string = b.make();
  let _ = x;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_repeated_return_only_type_args() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<T> Pair<T, T> {
  fn make<U>(self) -> U { panic("boom") }
}

fn test() {
  let p = Pair { a: 1, b: 2 };
  let x: string = p.make();
  let _ = x;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_primitive_receiver_return_only_type_args() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<B> Pair<int, B> {
  fn make<U>(self) -> U { panic("boom") }
}

fn test() {
  let p: Pair<int, bool> = Pair { a: 1, b: true };
  let x: string = p.make();
  let _ = x;
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_partial_impl_ufcs_call() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<T> Pair<T, T> {
  fn first(self) -> T { self.a }
}

type IntPair = Pair<int, int>

fn test() -> int {
  let p: IntPair = Pair { a: 1, b: 2 };
  p.first()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_specialized_impl_ufcs_call() {
    let input = r#"
struct Box<T> { value: T }

impl Box<int> {
  fn only_int(self) -> int { self.value }
}

type IntBox = Box<int>

fn test() -> int {
  let b: IntBox = Box { value: 7 };
  b.only_int()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn specialized_impl_phantom_type_arg() {
    let input = r#"
struct Box<T> { value: T }

impl Box<int> {
  fn tag<U>(self) -> int { 1 }
}

fn test() -> int {
  let b = Box { value: 1 };
  b.tag<string>()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_phantom_type_arg() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<T> Pair<T, T> {
  fn tag<U>(self) -> int { 1 }
}

fn test() -> int {
  let p = Pair { a: 1, b: 2 };
  p.tag<string>()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_impl_method_only_explicit_type_arg() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<T> Pair<T, T> {
  fn keep<U>(self, x: U) -> U { x }
}

fn test() -> string {
  let p = Pair { a: 1, b: 2 };
  p.keep<string>("ok")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn full_arity_type_args_with_nonreceiver_impl_generic() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<X, T> Pair<T, T> {
  fn pick(self, x: X) -> X { x }
}

fn test() -> bool {
  let p = Pair { a: 1, b: 2 };
  p.pick<bool, int>(true)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn multi_impl_generic_method_only_type_arg() {
    let input = r#"
struct Pair<A, B> { a: A, b: B }

impl<A, B> Pair<A, B> {
  fn snd<U>(self, u: U) -> U { u }
}

fn test() -> bool {
  let p: Pair<int, string> = Pair { a: 1, b: "x" };
  p.snd<bool>(true)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_variant_named_string() {
    let input = r#"
enum ASTNode {
  Number(int),
  String(string),
  Null,
}

fn visit(node: ASTNode) -> string {
  match node {
    ASTNode.Number(n) => f"number:{n}",
    ASTNode.String(s) => f"string:{s}",
    ASTNode.Null => "null",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn err_with_errors_new() {
    let input = r#"
import "go:errors"

fn might_fail(n: int) -> Result<int, error> {
  if n < 0 {
    return Err(errors.New("negative"))
  }
  Ok(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn single_variant_unit_enum() {
    let input = r#"
enum Marker {
  Value,
}

fn test() -> Marker {
  Marker.Value
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_enum_with_map_key_type_parameter() {
    let input = r#"
enum Container<K: Comparable, V> {
  Empty,
  Indexed(Map<K, V>),
}

fn test() {
  let mut m = Map.new<string, int>()
  m["hello"] = 1
  let c = Container.Indexed<string, int>(m)
  c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_enum_unit_variant() {
    let input = r#"
enum Color {
  Red,
  Green,
  Blue,
}

type MyColor = Color

fn test() -> MyColor {
  MyColor.Red
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_map_comparable_constraint() {
    let input = r#"
type KeyVal<K: Comparable, V> = Map<K, V>

fn test() -> KeyVal<string, int> {
  let mut m = Map.new<string, int>()
  m["a"] = 1
  m
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_map_key_comparable_constraint() {
    let input = r#"
interface Store<K: Comparable, V> {
  fn entries() -> Map<K, V>
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_field_assignment() {
    let input = r#"
import "go:fmt"

struct New(int)

fn main() {
  let mut n = New(1)
  n = New(2)
  fmt.Println(n.0)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_private_method_keyword_escape() {
    let input = r#"
import "go:fmt"

interface Worker {
  fn range() -> int
}

struct S {
  value: int,
}

impl S {
  fn range(self) -> int { self.value }
}

fn main() {
  let s = S { value: 3 }
  let w: Worker = s
  fmt.Println(w.range())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_tuple_struct_constructor_type_args() {
    let input = r#"
struct Wrapper<T>(T)

fn main() {
  let w = Wrapper<int>(1)
  let z = w.0 + 1
  let _ = z
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_struct_static_method() {
    let input = r#"
struct Box { v: int }

impl Box {
  fn new(v: int) -> Box { Box { v } }
}

type Alias = Box

fn main() {
  let b = Alias.new(1)
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_static_method_solves_impl_params_from_owner() {
    let input = r#"
import "go:fmt"

struct Pair<X, Y> { x: X, y: Y }

impl<A, B> Pair<B, A> {
  fn names() -> string {
    let a: Option<A> = None
    let b: Option<B> = None
    fmt.Sprintf("%T %T", a, b)
  }
}

struct Q<X, Y> { x: X, y: Y }

impl<T> Q<int, T> {
  fn name() -> string {
    let t: Option<T> = None
    fmt.Sprintf("%T", t)
  }
}

type P = Pair<int, string>
type R = Q<int, string>

fn main() {
  let f = P.names
  fmt.Println(f(), P.names())
  let g = R.name
  fmt.Println(g(), R.name())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_native_ufcs_method() {
    let input = r#"
import "go:fmt"

type MyString = string

fn main() {
  let n = MyString.length("hi")
  fmt.Println(n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_alias_tuple_struct_constructor() {
    let input = r#"
import "go:fmt"

struct Wrap(int)
type Alias = Wrap

fn main() {
  let v = Alias(1)
  fmt.Println(v)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interface_uses_declared_comparable_bound() {
    let input = r#"
interface A<K: Comparable> {
  fn get(m: Map<K, int>) -> int
}

interface B<K: Comparable> {
  embed A<K>
}

fn main() { let _ = 0 }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interfaces_that_name_a_method_result_through_an_alias_accept_an_implementation() {
    let input = r#"
type Count = int

interface A {
  fn size() -> Count
}

interface B {
  fn size() -> int
}

interface AB {
  embed A
  embed B
}

struct Bag { n: int }

impl Bag {
  fn size(self) -> int {
    self.n
  }
}

fn show(x: AB) -> int {
  x.size()
}

fn test() {
  if show(Bag { n: 3 }) != 3 { panic("a bag of 3 should have size 3") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_interface_chain_uses_declared_comparable_bounds() {
    let input = r#"
interface A<K: Comparable> {
  fn get(m: Map<K, int>) -> int
}

interface B<K: Comparable> {
  embed A<K>
}

interface C<K: Comparable> {
  embed B<K>
}

fn main() { let _ = 0 }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_constructor_value_type_args() {
    let input = r#"
enum Wrap<T> { W(T) }

fn main() {
  let f = Wrap.W
  let w = f(1)
  let _ = w
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn user_fn_option_tuple_return_call() {
    let input = r#"
fn maybe_pair(n: int) -> Option<(int, int)> {
  if n > 0 { Some((n, n + 1)) } else { None }
}
fn main() {
  let r = maybe_pair(5)
  let _ = r
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn prelude_some_ok_constructor_value() {
    let input = r#"
fn main() {
  let f = Some
  let x = f(42)
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_struct_variant_named_tag() {
    let input = r#"
enum E {
  Tag { x: int },
  Other { x: int },
}

fn main() {
  let e = E.Tag { x: 1 }
  let _ = e
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_contested_field_slots_are_variant_prefixed() {
    let input = r#"
enum Event {
  Click { target: int },
  Hover { target: string },
}

fn main() {
  let a = Event.Click { target: 1 }
  let b = Event.Hover { target: "x" }
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_contested_field_slot_prefixes_only_the_struct_field() {
    let input = r#"
enum Shape {
  Circle(string),
  Other { circle: int },
}

fn main() {
  let a = Shape.Circle("x")
  let b = Shape.Other { circle: 1 }
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_contested_field_slots_contest_through_normalization() {
    let input = r#"
enum Event {
  Click { foo_bar: int, x_: int },
  Hover { fooBar: string, x: string },
}

fn main() {
  let a = Event.Click { foo_bar: 1, x_: 2 }
  let b = Event.Hover { fooBar: "y", x: "z" }
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_uncontested_field_slot_stays_shared() {
    let input = r#"
enum Shape {
  Rect { w: float64, h: float64 },
  Square { w: float64 },
}

fn main() {
  let a = Shape.Rect { w: 1.0, h: 2.0 }
  let b = Shape.Square { w: 3.0 }
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_contested_field_json_keys_stay_source_spelled() {
    let input = r#"
#[json]
enum Shape {
  Rect { w: float64 },
  Square { w: int },
}

fn main() {
  let a = Shape.Square { w: 3 }
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_user_string_method_emits_go_string() {
    let input = r#"
struct Point { x: int, y: int }

impl Point {
  pub fn string(self) -> string {
    "custom"
  }
}

fn main() {
  let p = Point { x: 1, y: 2 }
  let _ = p
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_user_string_method_emits_go_string() {
    let input = r#"
struct UserId(int)

impl UserId {
  pub fn string(self) -> string {
    "custom"
  }
}

fn main() {
  let u = UserId(1)
  let _ = u
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_user_string_method_emits_go_string() {
    let input = r#"
enum Color {
  Red,
  Blue,
}

impl Color {
  pub fn string(self) -> string {
    "custom"
  }
}

fn main() {
  let c = Color.Red
  let _ = c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_user_string_and_go_string_methods() {
    let input = r#"
struct Point { x: int, y: int }

impl Point {
  pub fn string(self) -> string {
    "custom display"
  }

  pub fn goString(self) -> string {
    "custom debug"
  }
}

fn main() {
  let p = Point { x: 1, y: 2 }
  let _ = p
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_user_string_and_go_string_methods() {
    let input = r#"
struct UserId(int)

impl UserId {
  pub fn string(self) -> string {
    "custom display"
  }

  pub fn goString(self) -> string {
    "custom debug"
  }
}

fn main() {
  let u = UserId(1)
  let _ = u
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_user_string_and_go_string_methods() {
    let input = r#"
enum Color {
  Red,
  Blue,
}

impl Color {
  pub fn string(self) -> string {
    "custom display"
  }

  pub fn goString(self) -> string {
    "custom debug"
  }
}

fn main() {
  let c = Color.Red
  let _ = c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_user_pascal_string_method_suppresses_auto_stringer() {
    let input = r#"
struct A { a: string }

impl A {
  fn String(self) -> string {
    self.a + "asdf"
  }
}

fn main() {
  let a = A { a: "text" }
  let _ = a
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_user_pascal_string_method_suppresses_auto_stringer() {
    let input = r#"
struct UserId(int)

impl UserId {
  fn String(self) -> string {
    "custom"
  }
}

fn main() {
  let u = UserId(1)
  let _ = u
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn enum_user_pascal_string_method_suppresses_auto_stringer() {
    let input = r#"
enum Color {
  Red,
  Blue,
}

impl Color {
  fn String(self) -> string {
    "custom"
  }
}

fn main() {
  let c = Color.Red
  let _ = c
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ufcs_stringer_on_specialized_impl_does_not_suppress_auto() {
    let input = r#"
struct Box<T> { v: T }

impl Box<int> {
  fn String(self) -> string {
    "int_box"
  }
}

fn main() {
  let _ = Box { v: 42 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn struct_user_pascal_string_and_go_string_methods() {
    let input = r#"
struct Point { x: int, y: int }

impl Point {
  fn String(self) -> string {
    "custom display"
  }

  fn GoString(self) -> string {
    "custom debug"
  }
}

fn main() {
  let p = Point { x: 1, y: 2 }
  let _ = p
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_methods_share_local_variable_name() {
    let input = r#"
pub struct Calc {}
impl Calc {
  pub fn wider(self) -> uint64 {
    let mut total: uint64 = 0
    total += 1
    total
  }

  pub fn narrower(self) -> uint32 {
    let mut total: uint32 = 0
    total += 1
    total
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unknown_return_in_struct_field_emits_any() {
    let input = r#"
struct Bag {
  pub callback: fn() -> Unknown,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unknown_return_in_callback_param_emits_any() {
    let input = r#"
fn run(callback: fn() -> Unknown) {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unknown_return_in_alias_emits_any() {
    let input = r#"
type Cb = fn() -> Unknown;
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_unknown_elements_in_argument_position() {
    let input = r#"
fn describe(pair: (int, Unknown)) -> string {
  match assert_type<string>(pair.1) {
    Some(text) => text,
    None => "",
  }
}

fn test() {
  if describe((1, "two")) != "two" {
    panic("tuple argument lost its Unknown element")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_unknown_elements_in_slice_literal() {
    let input = r#"
fn second(pair: (string, Unknown)) -> int {
  match assert_type<int>(pair.1) {
    Some(value) => value,
    None => 0,
  }
}

fn test() {
  let pairs: Slice<(string, Unknown)> = [("one", 2)]
  if second(pairs[0]) != 2 {
    panic("slice element lost its Unknown element")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_annotated_unknown_declares_any_for_concrete_value() {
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

fn test() {
  let mut value: Unknown = identity(1)
  value = "two"
  if describe(value) != "two" {
    panic("annotated Unknown binding was declared at the concrete type")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_shadowing_annotated_unknown_declares_any() {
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

fn test() {
  let value = 1
  let mut value: Unknown = identity(value)
  value = "two"
  if describe(value) != "two" {
    panic("shadowing Unknown binding was declared at the concrete type")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn let_annotated_unknown_declares_any_for_propagated_value() {
    let input = r#"
fn fallible() -> Result<int, error> {
  Ok(1)
}

fn describe(value: Unknown) -> string {
  match assert_type<string>(value) {
    Some(text) => text,
    None => "",
  }
}

fn run() -> Result<string, error> {
  let mut value: Unknown = fallible()?
  value = "two"
  Ok(describe(value))
}

fn test() {
  let text = match run() {
    Ok(text) => text,
    Err(_) => "",
  }
  if text != "two" {
    panic("propagated Unknown binding was declared at the concrete type")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_in_go_unknown_struct_field_stays_tagged() {
    let input = r#"
import "go:example.com/dyn"

fn main() {
  let none: Option<string> = None
  let _ = dyn.Bag {
    Decl: Some("decl"),
    Data: none,
  }
}
"#;
    let typedef = r#"
pub struct Bag {
  pub Decl: Unknown,
  pub Data: Unknown,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/dyn", typedef)]);
}

#[test]
fn option_assigned_to_go_unknown_field_stays_tagged() {
    let input = r#"
import "go:example.com/dyn"

fn main() {
  let none: Option<string> = None
  let mut obj = dyn.Bag { Decl: "", Data: none }
  obj.Decl = none
  let _ = obj
}
"#;
    let typedef = r#"
pub struct Bag {
  pub Decl: Unknown,
  pub Data: Unknown,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/dyn", typedef)]);
}

#[test]
fn option_in_go_unknown_call_arg_stays_tagged() {
    let input = r#"
import "go:example.com/dyn"

fn main() {
  let none: Option<int> = None
  let _ = dyn.Store("k", none)
  let _ = dyn.Store("k", Some(1))
}
"#;
    let typedef = r#"
pub fn Store(key: string, value: Unknown) -> int
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/dyn", typedef)]);
}

#[test]
fn option_in_go_generic_slots_stays_tagged() {
    let input = r#"
import "go:example.com/generic"

fn main() {
  let option = Some(1)
  let options: Slice<Option<int>> = [option]
  generic.Store(option)
  generic.StoreAll(options)
  generic.StoreMany(option, option)
  let loaded = generic.Load(option)
  let loaded_all = generic.LoadAll(options)
  let bag = generic.Bag { Value: option, Values: options }
  generic.Store(bag.Value)
  generic.Store(loaded)
  generic.StoreAll(loaded_all)
}
"#;
    let typedef = r#"
pub fn Store<T>(value: T)
pub fn StoreAll<T>(values: Slice<T>)
pub fn StoreMany<T>(values: VarArgs<T>)
pub fn Load<T>(value: T) -> T
pub fn LoadAll<T>(values: Slice<T>) -> Slice<T>

pub struct Bag<T> {
  pub Value: T,
  pub Values: Slice<T>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/generic", typedef)]);
}

#[test]
fn omitted_return_in_callback_param_stays_void() {
    let input = r#"
fn run(callback: fn(int)) {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_method_map_key_return_uses_declared_receiver_bound() {
    let input = r#"
struct Box<T: Comparable> {
  value: T,
}

impl<T: Comparable> Box<T> {
  fn make_map(self) -> Map<T, int> {
    Map.new<T, int>()
  }
}

fn main() {
  let b = Box { value: "a" }
  let _ = b.make_map()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_method_map_key_body_uses_declared_struct_bound() {
    let input = r#"
struct Box<T: Comparable> {
  value: T,
}

impl<T: Comparable> Box<T> {
  fn count(self) -> int {
    let m = Map.new<T, int>()
    m.length()
  }
}

fn main() {
  let b = Box { value: "a" }
  let _ = b.count()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn impl_method_map_key_body_uses_declared_enum_bound() {
    let input = r#"
enum Holder<T: Comparable> {
  Empty,
}

impl<T: Comparable> Holder<T> {
  fn count(self) -> int {
    let m = Map.new<T, int>()
    m.length()
  }
}

fn main() {
  let h: Holder<string> = Holder.Empty
  let _ = h.count()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn builtin_comparable_bound_lowers_to_go_comparable() {
    let input = r#"
fn id<T: Comparable>(x: T) -> T {
  x
}

fn main() {
  let _ = id(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn builtin_ordered_bound_lowers_to_cmp_ordered_with_import() {
    let input = r#"
fn id<T: Ordered>(x: T) -> T {
  x
}

fn main() {
  let _ = id(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_alias_with_comparable_bound_in_struct_field() {
    let input = r#"
type Table<T: Comparable> = Map<T, int>

struct Box<T: Comparable> {
  table: Table<T>,
}

fn main() {
  let b = Box { table: Map.new<string, int>() }
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_alias_with_comparable_bound_in_function_signature() {
    let input = r#"
type Table<T: Comparable> = Map<T, int>

fn id<T: Comparable>(table: Table<T>) -> Table<T> {
  table
}

fn main() {
  let t = Map.new<string, int>()
  let _ = id(t)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_alias_with_comparable_bound_in_enum_variant() {
    let input = r#"
type Table<T: Comparable> = Map<T, int>

enum Holder<T: Comparable> {
  Some(Table<T>),
}

fn main() {
  let h = Holder.Some(Map.new<string, int>())
  let _ = h
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_alias_with_comparable_bound_in_interface_method() {
    let input = r#"
type Table<T: Comparable> = Map<T, int>

interface Uses<T: Comparable> {
  fn id(table: Table<T>) -> Table<T>
}

fn main() {
  let _ = 1
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_key_use_in_let_initializer_uses_declared_bound() {
    let input = r#"
fn is_empty<T: Comparable>() -> bool {
  let empty = Map.new<T, int>().is_empty()
  empty
}

fn main() {
  let _ = is_empty<int>()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_key_use_in_tail_expression_uses_declared_bound() {
    let input = r#"
fn is_empty<T: Comparable>() -> bool {
  Map.new<T, int>().is_empty()
}

fn main() {
  let _ = is_empty<int>()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_key_use_in_if_condition_uses_declared_bound() {
    let input = r#"
fn score<T: Comparable>() -> int {
  if Map.new<T, int>().is_empty() {
    1
  } else {
    0
  }
}

fn main() {
  let _ = score<int>()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn explicit_named_and_comparable_bounds_on_function() {
    let input = r#"
interface Named {
  fn name() -> string
}

struct Person {
  value: string,
}

impl Person {
  fn name(self) -> string {
    self.value
  }
}

fn count<T: Named + Comparable>(x: T) -> int {
  let mut m: mut Map<T, int> = Map.new()
  m[x] = 1
  m.length()
}

fn main() {
  let _ = count(Person { value: "Ada" })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn explicit_named_and_comparable_bounds_on_struct() {
    let input = r#"
interface Named {
  fn name() -> string
}

struct Person {
  value: string,
}

impl Person {
  fn name(self) -> string {
    self.value
  }
}

struct Box<T: Named + Comparable> {
  table: Map<T, int>,
}

fn main() {
  let p = Person { value: "Ada" }
  let _ = p.name()
  let b: Box<Person> = Box { table: Map.new() }
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn ordered_bound_plus_map_key_use_stays_cmp_ordered() {
    let input = r#"
fn count<T: Ordered>(x: T) -> int {
  let mut m: mut Map<T, int> = Map.new()
  m[x] = 1
  m.length()
}

fn main() {
  let _ = count(1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn alias_chain_uses_declared_comparable_bounds() {
    let input = r#"
type B<T: Comparable> = Map<T, int>
type A<T: Comparable> = B<T>

struct Box<T: Comparable> {
  table: A<T>,
}

fn main() {
  let b = Box { table: Map.new<string, int>() }
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn imported_types_named_like_prelude_wrappers_are_not_confused() {
    let input = r#"
import "go:example.com/box"

fn use_ref(r: box.Ref<int>) -> int {
  r.inner
}

fn use_slice(s: box.Slice<int>) -> int {
  s.value
}

fn use_map(m: box.Map<string, int>) -> int {
  m.val
}

fn make_ref() -> box.Ref<int> {
  box.Ref { inner: 1 }
}

fn maybe_ref(r: box.Ref<int>) -> Option<box.Ref<int>> {
  Some(r)
}

struct Holder {
  r: box.Ref<int>,
  s: box.Slice<int>,
  m: box.Map<string, int>,
}
"#;
    let typedef = r#"
pub struct Ref<T> {
  pub inner: T,
}

pub struct Slice<T> {
  pub value: T,
}

pub struct Map<K, V> {
  pub key: K,
  pub val: V,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/box", typedef)]);
}

#[test]
fn prelude_wrappers_still_lower_to_native_go_forms() {
    let input = r#"
fn use_ref(r: Ref<int>) -> Ref<int> {
  r
}

struct Holder {
  r: Ref<int>,
  s: Slice<int>,
  m: Map<string, int>,
}
"#;
    assert_emit_snapshot!(input);
}

const ANON_STRUCT_TYPEDEF: &str = r#"
#[go(anon_struct)]
pub struct AnonX {
  pub X: int,
}

pub fn PlainReturn() -> AnonX
pub fn TakesAnon(p: AnonX)
"#;

#[test]
fn go_anon_struct_read_renders_structurally() {
    let input = r#"
import anon "go:example.com/anon"

fn read() -> int {
  let r = anon.PlainReturn()
  r.X
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/anon", ANON_STRUCT_TYPEDEF)]);
}

#[test]
fn go_anon_struct_construction_renders_structurally() {
    let input = r#"
import anon "go:example.com/anon"

fn build() {
  anon.TakesAnon(anon.AnonX { X: 1 })
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/anon", ANON_STRUCT_TYPEDEF)]);
}

#[test]
fn go_anon_struct_annotation_renders_structurally() {
    let input = r#"
import anon "go:example.com/anon"

fn annotated() -> int {
  let x: anon.AnonX = anon.PlainReturn()
  x.X
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/anon", ANON_STRUCT_TYPEDEF)]);
}

#[test]
fn go_anon_struct_zero_value_renders_structurally() {
    let input = r#"
import anon "go:example.com/anon"

fn fill() {
  anon.TakesAnon(anon.AnonX { .. })
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/anon", ANON_STRUCT_TYPEDEF)]);
}

#[test]
fn conditional_impl_renamed_param_keeps_receiver_bound() {
    let input = r#"
struct Box<T: Ordered> { value: T }

impl<U: Ordered> Box<U> {
  fn less(self, other: Box<U>) -> bool {
    self.value < other.value
  }
}

fn main() {
  let a = Box { value: 1 }
  let b = Box { value: 2 }
  let _ = a.less(b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn clone_nested_slice_deep() {
    let input = r#"
fn main() {
  let mut a = [[1, 2], [3, 4]]
  let mut b = a.clone()
  b[0][0] = 9
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn clone_map_slice_values_deep() {
    let input = r#"
fn main() {
  let m = Map.from([("k", [1, 2])])
  let mut m2 = m.clone()
  m2["k"] = [9]
  let _ = m
  let _ = m2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn clone_slice_of_tuples_deep() {
    let input = r#"
fn main() {
  let a = [(1, [2, 3])]
  let mut b = a.clone()
  b[0] = (4, [5])
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn clone_user_method_dispatched() {
    let input = r#"
struct Doc { tags: mut Slice<string> }

impl Doc {
  fn clone(self) -> mut Doc {
    Doc { tags: self.tags.clone() }
  }
}

fn main() {
  let d1 = Doc { tags: ["x"] }
  let mut d2 = d1.clone()
  d2.tags[0] = "y"
  let _ = d1
  let _ = d2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn clone_enumerated_slice() {
    let input = r#"
fn main() {
  let s = [1, 2, 3]
  let e = s.enumerate()
  let mut e2: EnumeratedSlice<int> = e.clone()
  e2 = s.enumerate()
  let _ = e
  let _ = e2
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn clone_container_of_user_clone_stays_shallow() {
    let input = r#"
struct Doc { tags: Slice<string> }

impl Doc {
  fn clone(self) -> Doc {
    Doc { tags: self.tags.clone() }
  }
}

fn main() {
  let docs = [Doc { tags: ["x"] }]
  let copy = docs.clone()
  let _ = docs
  let _ = copy
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_struct_param_shadows_package_type() {
    let input = r#"
struct T {
  v: int,
}

fn make_t() -> T {
  T { v: 7 }
}

struct Box<T> {
  item: T,
}

impl<T> Box<T> {
  fn probe(self) -> int {
    let mut opt = None
    opt = Some(make_t())
    match opt {
      Some(t) => t.v,
      None => 0,
    }
  }
}

fn test() -> int {
  let b = Box { item: 42 }
  b.probe()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_enum_param_shadows_package_type() {
    let input = r#"
struct T {
  v: int,
}

enum Wrap<T> {
  Empty,
  Full(T),
}

fn test() -> int {
  let w = Wrap.Full(99)
  match w {
    Wrap.Empty => 0,
    Wrap.Full(n) => n,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn receiver_var_freshens_against_colliding_type_param() {
    let input = r#"
struct Box<b> {
  item: b,
}

impl<b> Box<b> {
  fn value(self) -> b {
    self.item
  }
}

fn test() -> int {
  let boxed = Box { item: 7 }
  boxed.value()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn synthesized_struct_methods_freshen_receiver_against_type_param() {
    let input = r#"
#[display]
#[equality]
struct Box<b: Comparable> {
  pub item: b,
}

fn test() -> bool {
  let x = Box { item: 7 }
  let y = Box { item: 7 }
  x == y
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn synthesized_enum_methods_freshen_receiver_against_type_param() {
    let input = r#"
#[display]
#[json]
enum Box<b> {
  Empty,
  Full(b),
}

fn test() -> string {
  let x = Box.Full(7)
  x.to_string()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn synthesized_equals_freshens_param_against_type_param() {
    let input = r#"
#[equality]
struct Box<other: Comparable> {
  pub item: other,
}

fn test() -> bool {
  Box { item: 7 } == Box { item: 7 }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn synthesized_json_freshens_param_against_type_param() {
    let input = r#"
#[json]
enum Box<data> {
  Empty,
  Full(data),
}

fn test() -> int {
  match Box.Full(7) {
    Box.Full(n) => n,
    Box.Empty => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn synthesized_json_freshens_local_against_receiver() {
    let input = r#"
#[json]
enum Vault {
  Full { a: int, b: int },
}

fn test() -> int {
  match Vault.Full { a: 1, b: 2 } {
    Vault.Full { a, b } => a + b,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_error_interface_adapts_concrete_result_impl() {
    let input = r#"
import "go:errors"

interface Foo<E: error> {
  fn get() -> Result<int, E>
}

struct Bar {}

impl Bar {
  fn get(self) -> Result<int, error> {
    Err(errors.New("failure"))
  }
}

fn use_foo(_foo: Foo<error>) {}

fn main() {
  use_foo(Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_error_interface_generic_impl_needs_no_adapter() {
    let input = r#"
import "go:errors"

interface Foo<E: error> {
  fn get(fail: bool) -> Result<int, E>
}

struct Bar<E: error> {
  e: E,
}

impl<E: error> Bar<E> {
  fn get(self, fail: bool) -> Result<int, E> {
    if fail { Err(self.e) } else { Ok(42) }
  }
}

fn run<E: error>(foo: Foo<E>) {
  match foo.get(false) {
    Ok(v) => { let _ = v },
    Err(e) => { let _ = e },
  }
}

fn main() {
  run(Bar { e: errors.New("boom") })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_error_interface_consumed_generically() {
    let input = r#"
import "go:errors"

interface Foo<E: error> {
  fn get(fail: bool) -> Result<int, E>
}

struct Bar {}

impl Bar {
  fn get(self, fail: bool) -> Result<int, error> {
    if fail { Err(errors.New("boom")) } else { Ok(42) }
  }
}

fn run<E: error>(foo: Foo<E>) {
  match foo.get(false) {
    Ok(v) => { let _ = v },
    Err(e) => { let _ = e },
  }
}

fn main() {
  run(Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_param_interface_return_wraps_concrete_result_impl() {
    let input = r#"
interface Foo<T> {
  fn get() -> T
}

struct Bar {}

impl Bar {
  fn get(self) -> Result<int, error> {
    Ok(1)
  }
}

fn use_foo(foo: Foo<Result<int, error>>) {
  match foo.get() {
    Ok(v) => { let _ = v },
    Err(e) => { let _ = e },
  }
}

fn main() {
  use_foo(Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn aliased_result_return_adapts_to_generic_interface() {
    let input = r#"
import "go:errors"

type R = Result<int, error>

interface Foo<E: error> {
  fn get() -> Result<int, E>
}

struct Bar {}

impl Bar {
  fn get(self) -> R {
    Err(errors.New("x"))
  }
}

fn use_foo(_foo: Foo<error>) {}

fn main() {
  use_foo(Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_param_interface_matches_generic_result_impl_without_adapter() {
    let input = r#"
import "go:errors"

interface Box<T> {
  fn get() -> T
}

struct Bar<E: error> {
  e: E,
}

impl<E: error> Bar<E> {
  fn get(self) -> Result<int, E> {
    Err(self.e)
  }
}

fn consume<E: error>(box: Box<Result<int, E>>) {
  match box.get() {
    Ok(v) => { let _ = v },
    Err(e) => { let _ = e },
  }
}

fn pass<E: error>(b: Bar<E>) {
  consume(b)
}

fn main() {
  pass(Bar { e: errors.New("x") })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn never_returning_interface_method_needs_no_adapter() {
    let input = r#"
interface Stopper {
  fn stop() -> Never
}

struct S {}

impl S {
  fn stop(self) -> Never {
    panic("stop")
  }
}

fn halt(s: Stopper) {
  s.stop()
}

fn test() {
  let s: Stopper = S {}
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_alias_interface_method_has_no_go_result() {
    let input = r#"
type U = ()

interface Doer {
  fn run() -> U
}

struct A {}

impl A {
  fn run(self) {}
}

fn test() {
  let d: Doer = A {}
  let _ = d.run()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_alias_call_in_block_value_has_no_go_result() {
    let input = r#"
type U = ()

interface Doer {
  fn run() -> U
}

struct A {}

impl A {
  fn run(self) {}
}

fn test() {
  let d: Doer = A {}
  let _ = { d.run() }
  let x: U = { d.run() }
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_call_bound_to_unknown_keeps_binding_type() {
    let input = r#"
type U = ()

fn id<T>(v: T) -> T {
  v
}

fn test() {
  let mut a: Unknown = id<U>(())
  a = 1
  let mut b: Unknown = id<()>(())
  b = 2
  let _ = a
  let _ = b
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unit_alias_unwrap_or_on_map_get_keeps_call() {
    let input = r#"
type U = ()

fn test() {
  let m: Map<string, U> = Map.new()
  let x = m.get("x").unwrap_or(())
  let _ = x
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_param_interface_wraps_nullable_option_impl() {
    let input = r#"
struct Thing {
  v: int,
}

interface Box<T> {
  fn get() -> T
}

struct Bar {}

impl Bar {
  fn get(self) -> Option<Ref<Thing>> {
    None
  }
}

fn use_box(box: Box<Option<Ref<Thing>>>) {
  match box.get() {
    Some(t) => { let _ = t },
    None => {},
  }
}

fn main() {
  use_box(Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_param_interface_wraps_void_impl_as_unit_value() {
    let input = r#"
interface Box<T> {
  fn get() -> T
}

struct Bar {}

impl Bar {
  fn get(self) {}
}

fn consume(box: Box<()>) {
  let _ = box.get()
}

fn main() {
  consume(Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_option_return_interface_bounds_preserve_concrete_types() {
    let input = r#"
interface Box<U> { fn get() -> U }
struct Bar<S> { x: Option<S> }
impl<S> Bar<S> { fn get(self) -> Option<S> { self.x } }

fn read<T: Box<Option<int>>>(value: T) -> int {
  value.get().unwrap_or(0)
}
fn outer<T: Box<Option<int>>>(slot: Ref<T>) -> int {
  slot.get().unwrap_or(0)
}
fn main() {
  let some = Bar { x: Some(7) }
  let none: Bar<int> = Bar { x: None }
  if read(some) != 7 || read(none) != 0 { panic("value bound") }
  if outer(&some) != 7 || outer(&none) != 0 { panic("reference bound") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_struct_converts_to_bare_parameter_interface() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Bar<T> {
  x: Option<T>,
}

impl<T> Bar<T> {
  fn get(self) -> Option<T> {
    self.x
  }
}

fn consume<T>(box: Box<Option<T>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T>(b: Bar<T>) {
  consume(b)
}

fn main() {
  pass(Bar { x: Some(3) })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn variadic_arguments_convert_to_bare_parameter_interface() {
    let input = r#"
struct Thing { n: int }

interface Box<T> {
  fn get() -> T
}

struct Bar {}

impl Bar {
  fn get(self) -> Option<Ref<Thing>> {
    None
  }
}

fn use_box(b: Box<Option<Ref<Thing>>>) {
  let _ = b
}

fn use_boxes(bs: VarArgs<Box<Option<Ref<Thing>>>>) {
  let _ = bs
}

fn main() {
  use_box(Bar {})
  use_boxes(Bar {}, Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_method_argument_converts_to_bare_parameter_interface() {
    let input = r#"
struct Thing { n: int }

interface Box<T> {
  fn get() -> T
}

struct Bar {}

impl Bar {
  fn get(self) -> Option<Ref<Thing>> {
    None
  }
}

struct Holder {}

impl Holder {
  fn take<U>(self, b: Box<Option<Ref<Thing>>>, u: U) -> U {
    let _ = b
    u
  }
}

fn main() {
  let h = Holder {}
  let _ = h.take(Bar {}, 1)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn receiver_method_ufcs_argument_converts_to_bare_parameter_interface() {
    let input = r#"
struct Thing { n: int }

interface Box<T> {
  fn get() -> T
}

struct Bar {}

impl Bar {
  fn get(self) -> Option<Ref<Thing>> {
    None
  }
}

struct Holder {}

impl Holder {
  fn put(self, b: Box<Option<Ref<Thing>>>) {
    let _ = b
  }
}

fn main() {
  let h = Holder {}
  Holder.put(h, Bar {})
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_nested_type_parameter() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  xs: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.xs)
  }
}

fn consume<T>(box: Box<Option<Slice<T>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T>(b: Bar<Slice<T>>) {
  consume(b)
}

fn main() {
  pass(Bar { xs: [1, 2] })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_repeated_type_parameter() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Pair<A, B> {
  a: A,
  b: B,
}

impl<A, B> Pair<A, B> {
  fn get(self) -> Option<A> {
    Some(self.a)
  }
}

fn consume<T>(box: Box<Option<T>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T>(p: Pair<T, T>) {
  consume(p)
}

fn main() {
  pass(Pair { a: 1, b: 2 })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_nested_parameter_constraint() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

fn consume<K: Comparable, V>(box: Box<Option<Map<K, V>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<K: Comparable, V>(b: Bar<Map<K, V>>) {
  consume(b)
}

fn main() {
  pass(Bar { m: Map.from([("a", 1)]) })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_inside_bounded_receiver_method() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

fn consume<K: Comparable>(box: Box<Option<Map<K, int>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

struct Runner<K: Comparable> {
  k: K,
}

impl<K: Comparable> Runner<K> {
  fn run(self, b: Bar<Map<K, int>>) {
    consume(b)
  }
}

fn main() {
  let r = Runner { k: "x" }
  r.run(Bar { m: Map.from([("a", 1)]) })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_in_two_caller_contexts() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Bar<T> {
  x: Option<T>,
}

impl<T> Bar<T> {
  fn get(self) -> Option<T> {
    self.x
  }
}

fn consume<T>(box: Box<Option<T>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn strong<T: Comparable>(b: Bar<T>) {
  consume(b)
}

fn weak<T>(b: Bar<T>) {
  consume(b)
}

fn main() {
  strong(Bar { x: Some(1) })
  weak(Bar { x: Some(2) })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_in_caller_with_bounded_parameters() {
    let input = r#"
interface Holder<X> {
  fn h() -> X
}

interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  s: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.s)
  }
}

struct IntHolder {}

impl IntHolder {
  fn h(self) -> int {
    1
  }
}

fn consume<T>(box: Box<Option<T>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<U, T: Holder<U>>(b: Bar<T>) {
  consume(b)
}

fn main() {
  pass<int, IntHolder>(Bar { s: IntHolder {} })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_pointer_map_key() {
    let input = r#"
struct Thing { v: int }

interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

fn consume<T>(box: Box<Option<Map<Ref<T>, int>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T>(b: Bar<Map<Ref<T>, int>>) {
  consume(b)
}

fn main() {
  let m: Map<Ref<Thing>, int> = Map.new()
  pass(Bar { m: m })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_struct_map_key() {
    let input = r#"
interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

struct Pair<A, B> {
  a: A,
  b: B,
}

fn consume<A: Comparable, B: Comparable>(box: Box<Option<Map<Pair<A, B>, int>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<A: Comparable, B: Comparable>(b: Bar<Map<Pair<A, B>, int>>) {
  consume(b)
}

fn main() {
  let m: Map<Pair<int, int>, int> = Map.new()
  pass(Bar { m: m })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_interface_parameter_bound() {
    let input = r#"
interface Foo<T: Comparable> {
  fn f() -> T
}

struct IntFoo {}

impl IntFoo {
  fn f(self) -> int {
    1
  }
}

interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

fn consume<T: Comparable>(box: Box<Option<Foo<T>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T: Comparable>(b: Bar<Foo<T>>) {
  consume(b)
}

fn main() {
  let f: Foo<int> = IntFoo {}
  pass(Bar { m: f })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_alias_parameter_bound() {
    let input = r#"
type Wrapped<T: Comparable> = Slice<T>

interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

fn consume<T: Comparable>(box: Box<Option<Wrapped<T>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T: Comparable>(b: Bar<Wrapped<T>>) {
  consume(b)
}

fn main() {
  let w: Wrapped<int> = [1, 2]
  pass(Bar { m: w })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_bounded_composite_argument() {
    let input = r#"
struct Keyed<K: Comparable> {
  k: K,
}

impl<K: Comparable> Keyed<K> {
  fn get(self) -> Option<K> {
    Some(self.k)
  }
}

interface Box<U> {
  fn get() -> U
}

fn consume<T: Comparable>(box: Box<Option<Array<T, 2>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T: Comparable>(k: Keyed<Array<T, 2>>) {
  consume(k)
}

fn main() {
  let a: Array<int, 2> = [1, 2]
  pass(Keyed { k: a })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_enum_map_key() {
    let input = r#"
enum Maybe<T> {
  Just(T),
  Nothing,
}

interface Box<U> {
  fn get() -> U
}

struct Bar<S> {
  m: S,
}

impl<S> Bar<S> {
  fn get(self) -> Option<S> {
    Some(self.m)
  }
}

fn consume<T: Comparable>(box: Box<Option<Map<Maybe<T>, int>>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn pass<T: Comparable>(b: Bar<Map<Maybe<T>, int>>) {
  consume(b)
}

fn main() {
  let m: Map<Maybe<int>, int> = Map.new()
  pass(Bar { m: m })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bare_parameter_interface_conversion_with_sibling_referencing_bound() {
    let input = r#"
interface Holder<T> {
  fn item() -> T
}

interface Box<U> {
  fn get() -> U
}

struct IntHolder {}

impl IntHolder {
  fn item(self) -> int {
    5
  }
}

struct Wrap<A, B: Holder<A>> {
  a: A,
  b: B,
}

impl<A, B: Holder<A>> Wrap<A, B> {
  fn get(self) -> Option<A> {
    Some(self.a)
  }
}

fn consume<A>(box: Box<Option<A>>) {
  if let Some(v) = box.get() {
    let _ = v
  }
}

fn use_wrap<A, B: Holder<A>>(w: Wrap<A, B>) {
  consume(w)
}

fn main() {
  use_wrap(Wrap { a: 3, b: IntHolder {} })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn underscore_type_name_gets_a_receiver_letter() {
    let input = r#"
struct _foo { x: int }

impl _foo {
  fn get(self) -> int { self.x }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn builtin_named_struct_spells_its_promoted_stringer_receiver_alike() {
    let input = r#"
#[display]
struct Inner { v: int }

struct cap { embed Inner }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tagged_method_value_fills_prelude_callback_without_wrapper() {
    let input = r#"
pub interface Getter<T> {
  fn get() -> T
}

struct Box {
  n: int,
}

impl Box {
  pub fn get(self) -> Option<int> { Some(self.n) }
}

fn use_getter<G: Getter<Option<int>>>(g: G) -> Option<int> { g.get() }

fn main() {
  let b = Box { n: 1 }
  let _ = use_getter(b)
  let o: Option<int> = None
  let _ = o.or_else(b.get)
  let _ = Option.and_then(Some(b), Box.get)
  let f = Box.get
  let x = f(b)
  let g = b.get
  let y = g()
  let _ = (x, y)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_user_local_named_copy_is_not_a_struct_update_copy() {
    let input = r#"
struct P { a: int, b: int }

fn bump(copy: int, o: P) -> P {
  let step = copy
  let mut copy = o
  copy.a = step
  copy
}

fn own_field(p: P) -> P { P { a: p.a + 1, ..p } }

fn swap(p: P) -> P { P { a: p.b, b: p.a, ..p } }

fn test() {
  let o = P { a: 1, b: 2 }
  let bumped = bump(2, o)
  if bumped.a != 2 || o.a != 1 { panic("the copy should change, not the original") }
  let own = own_field(o)
  if own.a != 2 || own.b != 2 { panic("the update should read the old field") }
  let swapped = swap(o)
  if swapped.a != 2 || swapped.b != 1 { panic("the swap should read both old fields") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn a_method_value_through_a_path_keeps_the_copy() {
    let input = r#"
struct Cell { a: int }

impl Cell {
  fn get(self: Ref<Cell>) -> int { self.a }
}

struct P { cell: Cell, b: int }

struct Q { cell: Cell, get: fn() -> int }

fn saved(p: P) -> (fn() -> int, P) {
  let get = p.cell.get
  (get, P { cell: Cell { a: 9 }, ..p })
}

fn in_update(q: Q) -> Q {
  Q { get: q.cell.get, cell: Cell { a: 9 }, ..q }
}

fn through_index(xs: Array<Cell, 1>) -> int {
  let get = xs[0].get
  let mut xs = xs
  xs[0] = Cell { a: 9 }
  get() + xs[0].a
}

fn test() {
  let (get, p) = saved(P { cell: Cell { a: 1 }, b: 0 })
  if get() != 1 || p.cell.a != 9 { panic("the saved method value should read the old cell") }
  let q = in_update(Q { cell: Cell { a: 1 }, get: || 0 })
  if q.get() != 1 { panic("the method value in the update should read the old cell") }
  if through_index([Cell { a: 1 }]) != 10 { panic("the method value should read the old element") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn option_alias_and_newtype_over_interface_use_interface_nil_check() {
    let input = r#"
import "go:fmt"
import "go:io"
import "go:strings"

type MaybeReader = Option<io.Reader>

fn plain(r: io.Reader) -> Option<io.Reader> {
  Some(r)
}

fn aliased(r: io.Reader) -> MaybeReader {
  Some(r)
}

struct W(io.Reader)

fn wrapped(r: io.Reader) -> Option<W> {
  Some(W(r))
}

fn main() {
  let r: io.Reader = strings.NewReader("x")
  let a = plain(r)
  let b = aliased(r)
  let c = wrapped(r)
  fmt.Println(a.is_some(), b.is_some(), c.is_some())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_parameter_alias_reserves_no_go_name() {
    let input = r#"
type Id<T> = T

const ID = 5

fn test() -> Id<int> {
  ID
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_literal_with_aliased_int_keys_matches_int_keys() {
    let input = r#"
type K = int

fn test() -> (Map<int, string>, Map<K, string>) {
  let a: Map<int, string> = Map.from([(1, "a"), (2, "b")])
  let b: Map<K, string> = Map.from([(1, "a"), (2, "b")])
  (a, b)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_struct_call_through_generic_alias() {
    let input = r#"
struct Pair<T>(T, T)

type Same<A> = Pair<A>

fn make() -> Same<int> {
  Same(3, 4)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn stored_ranges_through_aliases_slice_and_substring() {
    let input = r#"
import "go:fmt"

type Span = RangeInclusive<int>
type Tail = RangeFrom<int>

fn main() {
  let items = [1, 2, 3, 4, 5]
  let s: Span = 1..=3
  let t: Tail = 2..
  let word = "hello"
  fmt.Println(items[s], items[t], word.substring(s), word.substring(t))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn inclusive_range_ends_use_their_own_go_field() {
    let input = r#"
import "go:encoding/json"
import "go:fmt"

pub struct Window {
  pub span: Range<int>,
  pub last: RangeInclusive<int>,
  pub from: RangeFrom<int>,
  pub upto: RangeTo<int>,
  pub through: RangeToInclusive<int>,
}

struct Labeled {
  embed RangeInclusive<int>,
  pub label: string,
}

fn same<T>(r: RangeInclusive<T>) -> RangeInclusive<T> {
  r
}

fn end_of(r: Ref<RangeInclusive<int>>) -> int {
  r.end
}

fn test() {
  let w = Window { span: 1..3, last: 1..=3, from: 2.., upto: ..4, through: ..=4 }
  if w.last.end + w.through.end + w.span.end + w.upto.end != 14 {
    panic("ends")
  }
  let xs = [10, 20, 30, 40, 50]
  let last = w.last
  let got = fmt.Sprint(xs[last], xs[w.through], xs[w.span], xs[w.upto], xs[w.from])
  if got != "[20 30 40] [10 20 30 40 50] [20 30] [10 20 30 40] [30 40 50]" {
    panic(got)
  }
  let mut total = 0
  for i in last {
    total += i
  }
  if total != 6 {
    panic("loop")
  }
  let r = same(5..=9)
  if end_of(&r) != 9 {
    panic("generic")
  }
  let list = [1..=2, 3..=4]
  if list[1].end != 4 {
    panic("slice")
  }
  let RangeInclusive { start, end } = r
  if start + end != 14 {
    panic("pattern")
  }
  let mut m = 1..=2
  m.end = 6
  if m.end != 6 {
    panic("write")
  }
  let labeled = Labeled { RangeInclusive: 2..=5, label: "x" }
  if labeled.end != 5 {
    panic("embed")
  }
  let Ok(bytes) = json.Marshal(w) else {
    panic("json")
  }
  let text = bytes as string
  if text != "{\"Span\":{\"Start\":1,\"End\":3},\"Last\":{\"Start\":1,\"EndInclusive\":3},\"From\":{\"Start\":2},\"Upto\":{\"End\":4},\"Through\":{\"EndInclusive\":4}}" {
    panic(text)
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_uses_nearest_declaration_go_name() {
    let input = r#"
struct Near { pub end: int }
struct Deep { embed RangeInclusive<int> }
struct Outer { embed Near, embed Deep }

fn test() {
  let x = Outer {
    Near: Near { end: 9 },
    Deep: Deep { RangeInclusive: 1..=2 },
  }
  if x.end != 9 {
    panic(f"wrong end: {x.end}")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_inclusive_range_end_shadowed_in_go_uses_explicit_embed_path() {
    let input = r#"
pub interface Bounds {
  fn end_inclusive() -> int
}

struct Outer {
  embed RangeInclusive<int>,
  pub end_inclusive: int,
}

struct Methods { embed RangeInclusive<int> }

impl Methods {
  fn end_inclusive(self) -> int {
    9
  }
}

fn consume(b: Bounds) -> int {
  b.end_inclusive()
}

fn test() {
  let mut x = Outer { RangeInclusive: 1..=2, end_inclusive: 9 }
  if x.end != 2 {
    panic(f"outer: {x.end}")
  }
  x.end = 3
  if x.end_inclusive != 9 || x.end != 3 {
    panic("outer write")
  }
  let m = Methods { RangeInclusive: 1..=2 }
  if consume(m) != 9 || m.end != 2 {
    panic("methods")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_shadowed_in_go_uses_explicit_embed_path() {
    let input = r#"
struct Inner { pub inner: int }
struct Named { embed Inner }

struct DigitInner { pub x1: int }
struct Digits { embed DigitInner, pub _1: int }

struct SharpInner { pub s_seta: int }
struct Sharp { embed SharpInner, pub ßeta: int }

struct PrivateInner { _1_foo: int }
struct Private { embed PrivateInner }

impl Private {
  fn _1__foo(self) -> int {
    9
  }
}

fn test() {
  let mut named = Named { Inner: Inner { inner: 4 } }
  if named.inner != 4 {
    panic(f"named: {named.inner}")
  }
  named.inner = 5
  if named.Inner.inner != 5 {
    panic("named write")
  }
  let d = Digits { DigitInner: DigitInner { x1: 4 }, _1: 9 }
  if d.x1 != 4 {
    panic(f"digits: {d.x1}")
  }
  let s = Sharp { SharpInner: SharpInner { s_seta: 4 }, ßeta: 9 }
  if s.s_seta != 4 {
    panic(f"sharp: {s.s_seta}")
  }
  let p = Private { PrivateInner: PrivateInner { _1_foo: 4 } }
  if p._1_foo != 4 || p._1__foo() != 9 {
    panic("private")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn promoted_field_through_recursive_embedding() {
    let input = r#"
struct Leaf { pub value: int }
struct Node { embed Ref<Node>, embed Leaf }

fn read(n: Node) -> int {
  n.value
}

fn test() {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_to_slice_through_alias_of_reference_views_the_array() {
    let input = r#"
import "go:fmt"

type Grid = Array<int, 3>
type GridRef = Ref<Grid>

fn main() {
  let g: Grid = [1, 2, 3]
  let r: GridRef = &g
  let s = r.to_slice()
  fmt.Println(g.to_slice().contains(2), r.to_slice().length(), r.to_slice().contains(5), s)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn field_write_through_call_returning_alias_of_reference() {
    let input = r#"
import "go:fmt"

struct Counter {
  n: int,
}

type CounterRef = mut Ref<Counter>

fn pick(c: CounterRef) -> CounterRef {
  c
}

fn main() {
  let mut c = Counter { n: 1 }
  pick(&c).n = 5
  fmt.Println(c.n)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn newtype_of_tuple_converts_into_its_underlying_tuple() {
    let input = r#"
import "go:fmt"

struct P((int, int))

fn un(p: P) -> (int, int) { p }

fn main() {
  let p = P((1, 2))
  let mut ts: Slice<(int, int)> = []
  ts = ts.append(p)
  let t: (int, int) = p
  fmt.Println(ts, t, un(p))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_type_satisfies_interface_when_go_forms_match() {
    let input = r#"
import "go:fmt"

interface MaybeInt { fn get() -> Option<int> }
interface CheckedInt { fn checked() -> Result<int, error> }
interface Pair { fn pair() -> (int, string) }
interface Plain { fn plain() -> int }

struct Box<T> { item: T }

impl<T> Box<T> {
  fn get(self) -> Option<T> { Some(self.item) }
  fn checked(self) -> Result<T, error> { Ok(self.item) }
  fn pair(self) -> (T, string) { (self.item, "x") }
  fn plain(self) -> T { self.item }
}

fn via_bound<B: MaybeInt + CheckedInt + Pair + Plain>(b: B) -> int {
  b.get().unwrap_or(0) + b.checked().unwrap_or(0) + b.pair().0 + b.plain()
}

fn main() {
  let b = Box { item: 1 }
  let m: MaybeInt = b
  let c: CheckedInt = b
  let p: Pair = b
  let q: Plain = b
  let u: Unknown = m
  fmt.Println(via_bound(b), m.get().unwrap_or(0) + c.checked().unwrap_or(0) + p.pair().0 + q.plain())
  fmt.Println(assert_type<Box<int>>(u).is_some())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn embedded_tagged_interface_keeps_tagged_method_on_struct() {
    let input = r#"
import "go:fmt"

pub interface Getter<T> { fn get() -> Option<T> }
pub interface Plain { fn get() -> int }

struct Wrapped { embed Getter<int> }
struct WrappedPlain { embed Plain }

struct S {}

impl S {
  pub fn get(self) -> Option<int> { Some(7) }
}

struct P {}

impl P {
  pub fn get(self) -> int { 8 }
}

fn main() {
  let g: Getter<int> = S {}
  let w = Wrapped { Getter: g }
  let f = w.get
  let back: Getter<int> = w
  let u: Unknown = back
  fmt.Println(w.get().unwrap_or(0), f().unwrap_or(0), back.get().unwrap_or(0), Wrapped.get(w).unwrap_or(0))
  fmt.Println(assert_type<Wrapped>(u).is_some())
  let wp = WrappedPlain { Plain: P {} }
  let h = wp.get
  let k = WrappedPlain.get
  fmt.Println(wp.get(), h(), k(wp))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn type_parameter_with_tagged_and_plain_bounds_converts_to_plain() {
    let input = r#"
import "go:fmt"

interface Tagged<T> { fn get() -> T }
interface Plain { fn get() -> int }

interface Combined {
  embed Tagged<int>
  embed Plain
}

fn convert<T: Combined>(t: T) -> Plain { t as Plain }
fn two<T: Plain + Tagged<int>>(t: T) -> Plain { t as Plain }
fn two_reversed<T: Tagged<int> + Plain>(t: T) -> Plain { t as Plain }
fn plain<P: Plain>(p: P) -> int { p.get() }
fn forward<T: Tagged<int> + Plain>(t: T) -> int { plain(t) }

struct S {}

impl S {
  fn get(self) -> int { 7 }
}

fn main() {
  fmt.Println(convert(S {}).get(), two(S {}).get(), two_reversed(S {}).get(), forward(S {}))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn interface_with_tagged_and_plain_method_converts_to_either_parent() {
    let input = r#"
import "go:fmt"

interface Tagged<T> { fn get() -> T }
interface Plain { fn get() -> int }

interface TaggedFirst {
  embed Tagged<int>
  embed Plain
}

interface PlainFirst {
  embed Plain
  embed Tagged<int>
}

fn to_plain(b: TaggedFirst) -> Plain { b }
fn to_tagged(b: PlainFirst) -> Tagged<int> { b }

struct S {}

impl S {
  fn get(self) -> int { 7 }
}

fn main() {
  let first: TaggedFirst = S {}
  let second: PlainFirst = S {}
  fmt.Println(to_plain(first).get(), to_tagged(second).get(), first.get(), second.get())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_option_interface_accepts_nullable_option_impl() {
    let input = r#"
pub struct X { pub v: int }

interface Get<T> {
  fn get() -> Option<T>
}

pub struct S { pub x: Ref<X> }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(self.x) }
}

fn read<T, G: Get<T>>(g: G) -> Option<T> { g.get() }

fn main() {
  let s = S { x: &X { v: 1 } }
  if read(s).is_none() { panic("bound lost the value") }
  let g: Get<Ref<X>> = s
  if g.get().is_none() { panic("interface value lost the value") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unrelated_bare_parameter_bound_keeps_generic_option_interface_forms() {
    let input = r#"
pub struct X { pub v: int }

interface Get<T> {
  fn get() -> Option<T>
}

pub struct S { pub x: Ref<X> }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(self.x) }
}

fn read<T, G: Get<T>>(g: G) -> Option<T> { g.get() }

fn main() {
  let s = S { x: &X { v: 1 } }
  if read(s).is_none() { panic("bound lost the value") }
  let g: Get<Ref<X>> = s
  if g.get().is_none() { panic("interface value lost the value") }
}

interface Bare<T> {
  fn get() -> T
}

fn unrelated<T, B: Bare<T>>(b: B) -> T { b.get() }
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_interface_value_keeps_the_dynamic_type() {
    let input = r#"
pub struct X { pub v: int }

interface Get<T> {
  fn get() -> Option<T>
}

pub struct S { pub x: Ref<X> }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(self.x) }
}

fn main() {
  let s = S { x: &X { v: 1 } }
  let g: Get<Ref<X>> = s
  let u: Unknown = g
  match assert_type<S>(u) {
    Some(back) => {
      if back.x.v != 1 { panic("wrong value") }
    },
    None => panic("interface value hides S"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_error_slot_interface_accepts_concrete_result_impl() {
    let input = r#"
import "go:errors"

interface Res<E> {
  fn res() -> Result<int, E>
}

pub struct S {}

impl S {
  fn res(self) -> Result<int, error> { Err(errors.New("bad")) }
}

fn read<E, R: Res<E>>(r: R) -> Result<int, E> { r.res() }

fn main() {
  if !read(S {}).is_err() { panic("bound lost the error") }
  let r: Res<error> = S {}
  if !r.res().is_err() { panic("interface value lost the error") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_result_interface_accepts_bare_error_impl() {
    let input = r#"
import "go:errors"

interface Act<T> {
  fn act() -> Result<T, error>
}

pub struct S {}

impl S {
  fn act(self) -> Result<(), error> { Err(errors.New("bad")) }
}

fn run<T, A: Act<T>>(a: A) -> Result<T, error> { a.act() }

fn main() {
  if !run(S {}).is_err() { panic("bound lost the error") }
  let a: Act<()> = S {}
  if !a.act().is_err() { panic("interface value lost the error") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_type_satisfies_lisette_interface_with_fixed_return() {
    let input = r#"
import "go:bytes"

interface Lener {
  fn Len() -> int
}

fn size<L: Lener>(l: L) -> int { l.Len() }

fn main() {
  let b = bytes.NewBufferString("abc")
  if size(b) != 3 { panic("wrong bound length") }
  let l: Lener = b
  let u: Unknown = l
  if assert_type<Ref<bytes.Buffer>>(u).is_none() { panic("interface value hides Buffer") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_type_satisfies_generic_lisette_interface_with_slice_return() {
    let input = r#"
import "go:bytes"

interface Byteser<T> {
  fn Bytes() -> Slice<T>
}

fn count<B: Byteser<byte>>(b: B) -> int { b.Bytes().length() }

fn main() {
  let b = bytes.NewBufferString("abc")
  if count(b) != 3 { panic("wrong bound length") }
  let v: Byteser<byte> = b
  let u: Unknown = v
  if assert_type<Ref<bytes.Buffer>>(u).is_none() { panic("interface value hides Buffer") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn structured_tag_keeps_string_option() {
    let input = r#"
#[tag("yaml")]
struct Config {
  #[tag("yaml", "count", string)]
  count: int,
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn json_camel_case_field_names() {
    let input = r#"
#[json(camel_case)]
struct Record {
  _id: string,
  user_name: string,
  UserId: string,
}
"#;
    assert_emit_snapshot!(input);
}
