use crate::_harness::emit::{emit_diagnostics_with_go_typedefs, emit_with_go_typedefs};
use crate::assert_emit_snapshot;
use crate::assert_emit_snapshot_with_go_typedefs;

#[test]
fn partial_return_lowers_to_satisfy_go_interface() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn consume(r: io.Reader) {
  let _ = r
}

fn main() {
  let d = Doubler {}
  consume(d as io.Reader)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// A Lisette struct satisfying a Go interface whose methods use bare Go
// shapes (no Result/Partial/Option/tuple) must NOT trigger the adapter
// pass. Regression guard for the pass-through path.
#[test]
fn pure_signature_interface_skips_adapter() {
    let input = r#"
import "go:example.com/simple"

struct Greeter {}

impl Greeter {
  fn Greet(self, name: string) -> string {
    name
  }
}

fn call(g: simple.Greeter) -> string {
  g.Greet("world")
}

fn main() {
  let g = Greeter {}
  let _ = call(g as simple.Greeter)
}
"#;
    let typedef = r#"
pub interface Greeter {
  fn Greet(name: string) -> string
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/simple", typedef)]);
}

#[test]
fn mixed_lowering_and_bare_methods_satisfy_go_interface() {
    let input = r#"
import "go:example.com/mixed"

struct Svc {}

impl Svc {
  fn Load(self, key: string) -> Result<int, error> {
    Ok(1)
  }
  fn Name(self) -> string {
    "svc"
  }
}

fn run(s: mixed.Service) -> string {
  s.Name()
}

fn main() {
  let s = Svc {}
  let _ = run(s as mixed.Service)
}
"#;
    let typedef = r#"
pub interface Service {
  fn Load(key: string) -> Result<int, error>
  fn Name() -> string
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/mixed", typedef)]);
}

#[test]
fn go_interface_adapter_keeps_variadic_parameter() {
    let input = r#"
import "go:example.com/sink"

struct Collector {}

impl Collector {
  fn Run(self, steps: VarArgs<fn(int) -> Result<int, error>>) -> int {
    steps.length()
  }
}

fn use_sink(s: sink.Sink) {
  let _ = s.Run(Ok, Ok)
}

fn main() {
  use_sink(Collector {} as sink.Sink)
}
"#;
    let typedef = r#"
pub interface Sink {
  fn Run(steps: VarArgs<fn(int) -> Result<int, error>>) -> int
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/sink", typedef)]);
}

#[test]
fn repeated_cast_to_go_interface_uses_lowered_struct_directly() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn consume_a(r: io.Reader) {
  let _ = r
}

fn consume_b(r: io.Reader) {
  let _ = r
}

fn main() {
  let d = Doubler {}
  consume_a(d as io.Reader)
  consume_b(d as io.Reader)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// Coverage for scenario 3: function argument. The concrete flows
// through a call arg position without an explicit `as` cast.
#[test]
fn implicit_coercion_in_function_argument() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn consume(r: io.Reader) {
  let _ = r
}

fn main() {
  let d = Doubler {}
  consume(d)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// Coverage for scenario 4: return value. The function returns a
// concrete in a slot typed as the Go interface.
#[test]
fn coercion_in_tail_return_position() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn make() -> io.Reader {
  let d = Doubler {}
  d
}

fn main() {
  let _ = make()
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// Coverage for scenario 2: typed let binding. A concrete is assigned
// to a local declared as the Go interface type.
#[test]
fn coercion_in_typed_let_binding() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn main() {
  let d = Doubler {}
  let r: io.Reader = d
  let _ = r
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// Coverage for scenario 6: struct literal field.
#[test]
fn coercion_in_struct_literal_field() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

struct Wrapper {
  reader: io.Reader,
}

fn main() {
  let d = Doubler {}
  let w = Wrapper { reader: d }
  let _ = w
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// Coverage for scenario 8: map value. Lisette has no map literal; maps are
// built via `Map.new()` + indexed assignment, which routes through the
// assignment hook already covered by `assignments.rs`.
#[test]
fn coercion_in_map_value_via_indexed_assignment() {
    let input = r#"
import "go:io"

struct Doubler {}

impl Doubler {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn main() {
  let mut m = Map.new<string, io.Reader>()
  let d = Doubler {}
  m["src"] = d
  let _ = m
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

// Coverage for scenario 9, Position::Assign variant: match is stored in
// a typed let binding. Arm values must be wrapped as the match flows
// through `emit_block_to_var_with_braces`.
#[test]
fn coercion_in_match_arm_via_typed_let() {
    let input = r#"
import "go:io"

struct A {}
struct B {}

impl A {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

impl B {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn main() {
  let flag = true
  let r: io.Reader = match flag {
    true => A {},
    false => B {},
  }
  let _ = r
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn nullable_match_destination_preserves_interface_adapter() {
    let input = r#"
struct Thing {}

interface Opt {
  #[go(comma_ok)]
  fn find() -> Option<Ref<Thing>>
}

struct Bar {
  x: Option<Ref<Thing>>,
}

impl Bar {
  fn find(self) -> Option<Ref<Thing>> { self.x }
}

fn maybe_bar(bar: mut Ref<Bar>) -> Option<mut Ref<Bar>> {
  Some(bar)
}

fn main() {
  let mut bar = Bar { x: Some(&Thing {}) }
  let opt: Opt = match maybe_bar(&bar) {
    Some(found) => found,
    None => { return },
  }
  if let Some(thing) = opt.find() {
    let _ = thing
  }
}
"#;
    assert_emit_snapshot!(input);
}

// Coverage for scenario 9: match arm value. Each arm produces a
// concrete and the match's result type is a Go interface.
#[test]
fn coercion_in_match_arm_value() {
    let input = r#"
import "go:io"

struct A {}
struct B {}

impl A {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

impl B {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn pick(flag: bool) -> io.Reader {
  match flag {
    true => A {},
    false => B {},
  }
}

fn main() {
  let _ = pick(true)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn struct_satisfies_go_interface_with_inherited_methods() {
    let input = r#"
import "go:example.com/rw"

struct Dev {}

impl Dev {
  fn Read(self, p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
  fn Write(self, p: Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn use_rw(target: rw.ReadWriter) {
  let _ = target
}

fn main() {
  let d = Dev {}
  use_rw(d as rw.ReadWriter)
}
"#;
    let typedef = r#"
pub interface Reader {
  fn Read(p: mut Slice<uint8>) -> Partial<int, error>
}

pub interface Writer {
  fn Write(p: Slice<uint8>) -> Partial<int, error>
}

pub interface ReadWriter {
  embed Reader
  embed Writer
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/rw", typedef)]);
}

#[test]
fn option_ref_lowers_to_bare_nilable_pointer_in_interface_impl() {
    let input = r#"
import "go:example.com/store"

struct Store {}

impl Store {
  fn Find(self, key: string) -> Option<Ref<store.Entry>> {
    None
  }
}

fn use_store(s: store.Storage) {
  let _ = s
}

fn main() {
  let s = Store {}
  use_store(s as store.Storage)
}
"#;
    let typedef = r#"
pub struct Entry { pub Name: string }

pub interface Storage {
  fn Find(key: string) -> Option<Ref<Entry>>
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/store", typedef)]);
}

#[test]
fn ref_impl_satisfies_option_ref_go_interface_without_adapter() {
    let input = r#"
import "go:example.com/store"

struct Store {}

impl Store {
  fn Find(self, key: string) -> Ref<store.Entry> {
    store.NewEntry()
  }
}

fn use_store(s: store.Storage) {
  let _ = s
}

fn main() {
  let s = Store {}
  use_store(s as store.Storage)
}
"#;
    let typedef = r#"
pub struct Entry { pub Name: string }

pub fn NewEntry() -> Ref<Entry>

pub interface Storage {
  fn Find(key: string) -> Option<Ref<Entry>>
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/store", typedef)]);
}

#[test]
fn go_named_function_alias_preserved_through_option_tuple_return() {
    let input = r#"
import "go:example.com/tea"

struct Model {}

impl Model {
  fn Init(self) -> Option<tea.Cmd> {
    None
  }
  fn Update(self, msg: tea.Msg) -> (tea.Model, Option<tea.Cmd>) {
    (self as tea.Model, Some(tea.Quit))
  }
  fn View(self) -> string {
    ""
  }
}

fn main() {
  let _ = tea.NewProgram(Model {} as tea.Model)
}
"#;
    let typedef = r#"// Package: tea

pub interface Msg {}

pub type Cmd = fn() -> Msg

pub interface Model {
  fn Init() -> Option<Cmd>
  fn Update(arg0: Msg) -> (Model, Option<Cmd>)
  fn View() -> string
}

pub type Program

pub fn NewProgram(model: Model) -> Ref<Program>

pub fn Quit() -> Msg
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/tea", typedef)]);
}

#[test]
fn tuple_interface_slot_implicit_coercion_tail_position() {
    let input = r#"
import "go:example.com/tea"

struct Model {}

impl Model {
  fn Init(self) -> Option<tea.Cmd> {
    None
  }
  fn Update(self, msg: tea.Msg) -> (tea.Model, Option<tea.Cmd>) {
    (self, Some(tea.Quit))
  }
  fn View(self) -> string {
    ""
  }
}

fn main() {
  let _ = tea.NewProgram(Model {} as tea.Model)
}
"#;
    let typedef = r#"// Package: tea

pub interface Msg {}

pub type Cmd = fn() -> Msg

pub interface Model {
  fn Init() -> Option<Cmd>
  fn Update(arg0: Msg) -> (Model, Option<Cmd>)
  fn View() -> string
}

pub type Program

pub fn NewProgram(model: Model) -> Ref<Program>

pub fn Quit() -> Msg
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/tea", typedef)]);
}

#[test]
fn tuple_interface_slot_implicit_coercion_assign_position() {
    let input = r#"
import "go:example.com/tea"

struct Model {}

impl Model {
  fn Init(self) -> Option<tea.Cmd> {
    None
  }
  fn Update(self, msg: tea.Msg) -> (tea.Model, Option<tea.Cmd>) {
    let result = match msg {
      _ => (self, Some(tea.Quit)),
    }
    result
  }
  fn View(self) -> string {
    ""
  }
}

fn main() {
  let _ = tea.NewProgram(Model {} as tea.Model)
}
"#;
    let typedef = r#"// Package: tea

pub interface Msg {}

pub type Cmd = fn() -> Msg

pub interface Model {
  fn Init() -> Option<Cmd>
  fn Update(arg0: Msg) -> (Model, Option<Cmd>)
  fn View() -> string
}

pub type Program

pub fn NewProgram(model: Model) -> Ref<Program>

pub fn Quit() -> Msg
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/tea", typedef)]);
}

// Coverage for scenario 11: interface-to-interface. A Go interface value
// assigned to another Go interface uses Go's structural conversion; no
// adapter is synthesized (the `needs_adapter` source-side guard early-
// returns when source is already Go-imported).
#[test]
fn interface_to_interface_does_not_synthesize_adapter() {
    let input = r#"
import "go:io"

fn narrow(rwc: io.ReadWriteCloser) -> io.Reader {
  rwc
}

fn main() {
  let _ = narrow
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn cast_to_aliased_go_interface_resolves_through_alias() {
    let input = r#"
import "go:example.com/svc"

struct Loader {}

impl Loader {
  fn Load(self, key: string) -> Result<int, error> {
    Ok(1)
  }
}

fn run(s: svc.Alias) -> int {
  match s.Load("k") {
    Ok(n) => n,
    Err(_) => 0,
  }
}

fn main() {
  let l = Loader {}
  let _ = run(l as svc.Alias)
}
"#;
    let typedef = r#"
pub interface Service {
  fn Load(key: string) -> Result<int, error>
}
pub type Alias = Service
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/svc", typedef)]);
}

#[test]
fn struct_satisfies_go_interface_with_aliased_parent() {
    let input = r#"
import "go:example.com/shapes"

struct Square {}

impl Square {
  fn Area(self) -> Result<int, error> {
    Ok(4)
  }
  fn Name(self) -> string {
    "sq"
  }
}

fn describe(s: shapes.Shape) -> string {
  s.Name()
}

fn main() {
  let s = Square {}
  let _ = describe(s as shapes.Shape)
}
"#;
    let typedef = r#"
pub interface Sized {
  fn Area() -> Result<int, error>
}
pub type SizedAlias = Sized
pub interface Shape {
  embed SizedAlias
  fn Name() -> string
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/shapes", typedef)]);
}

#[test]
fn nilable_option_in_tuple_slot_lowers_directly_satisfying_go_interface() {
    let input = r#"
import "go:example.com/tea"

struct Model {}

impl Model {
  fn Update(self, msg: tea.Msg) -> (tea.Model, Option<tea.Cmd>) {
    (self as tea.Model, Some(tea.Quit))
  }
  fn View(self) -> string { "" }
}

fn main() {
  let _ = tea.NewProgram(Model {} as tea.Model)
}
"#;
    let typedef = r#"// Package: tea

pub interface Msg {}

pub type Cmd = fn() -> Msg

pub interface Model {
  fn Update(arg0: Msg) -> (Model, Option<Cmd>)
  fn View() -> string
}

pub type Program

pub fn NewProgram(model: Model) -> Ref<Program>

pub fn Quit() -> Msg
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/tea", typedef)]);
}

#[test]
fn sentinel_int_hint_wraps_to_option_at_call_site() {
    let input = r#"
import "go:example.com/idx"

fn main() {
  let pos = idx.Find("hello", "lo")
  let _ = match pos {
    Some(i) => i,
    None => -2,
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
fn sentinel_hinted_tail_call_wraps_in_wrapper_fn() {
    let input = r#"
import "go:example.com/idx"

fn find(haystack: string, needle: string) -> Option<int> {
  idx.Find(haystack, needle)
}

fn main() {
  let _ = find("hello", "z")
}
"#;
    let typedef = r#"
#[go(sentinel_minus_one)]
pub fn Find(s: string, substr: string) -> Option<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn comma_ok_hinted_nullable_tail_call_wraps_in_wrapper_fn() {
    let input = r#"
import "go:example.com/info"

fn build_info() -> Option<Ref<info.BuildInfo>> {
  info.Read()
}

fn main() {
  let _ = build_info()
}
"#;
    let typedef = r#"
#[go(comma_ok)]
pub fn Read() -> Option<Ref<BuildInfo>>

pub struct BuildInfo {}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/info", typedef)]);
}

#[test]
fn generic_named_field_struct_constructor_inserts_adapter() {
    let input = r#"
struct Entry { name: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Entry>>
}

struct MyCache {}

impl MyCache {
  fn Get(self, _key: string) -> Option<Ref<Entry>> {
    None
  }
}

struct Wrapper<T> {
  cache: T,
}

fn main() {
  let c = MyCache {}
  let _: Wrapper<Cache> = Wrapper { cache: c }
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn generic_tuple_struct_constructor_inserts_adapter() {
    let input = r#"
struct Entry { name: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Entry>>
}

struct MyCache {}

impl MyCache {
  fn Get(self, _key: string) -> Option<Ref<Entry>> {
    None
  }
}

struct Wrapper<T>(T)

fn main() {
  let c = MyCache {}
  let _: Wrapper<Cache> = Wrapper<Cache>(c)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn comma_ok_hinted_interface_method_call_reads_both_results() {
    let input = r#"
pub struct Entry { pub v: int }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Entry>>
}

fn bound(c: Cache) -> Option<Ref<Entry>> {
  let e = c.Get("a")
  e
}

fn tail(c: Cache) -> Option<Ref<Entry>> {
  c.Get("a")
}

fn matched(c: Cache) -> int {
  match c.Get("a") {
    Some(e) => e.v,
    None => 0,
  }
}

fn main() {
  let _ = bound
  let _ = tail
  let _ = matched
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn call_returning_go_interface_widens_into_option_field() {
    let input = r#"
import "go:example.com/srv"

fn setup_handler() -> srv.Handler {
  srv.NewHandler()
}

fn main() {
  let _ = &srv.Server { Addr: ":8000", Handler: setup_handler(), .. }
}
"#;
    let typedef = r#"
pub interface Handler {
  fn Serve()
}

pub struct Server {
  pub Addr: string,
  pub Handler: Option<Handler>,
}

pub fn NewHandler() -> Handler
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/srv", typedef)]);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_in_argument_position() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn first(errs: Array<error, 2>) -> string {
  errs[0].Error()
}

fn test() {
  let concrete: Array<Boom, 2> = [Boom {}, Boom {}]
  if first(concrete) != "boom" {
    panic("array argument lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_in_let_annotation() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn first(errs: Array<error, 2>) -> string {
  errs[0].Error()
}

fn test() {
  let concrete: Array<Boom, 2> = [Boom {}, Boom {}]
  let widened: Array<error, 2> = concrete
  if first(widened) != "boom" {
    panic("annotated array binding lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_in_let_block_value() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn first(errs: Array<error, 2>) -> string {
  errs[0].Error()
}

fn test() {
  let concrete: Array<Boom, 2> = [Boom {}, Boom {}]
  let widened: Array<error, 2> = { concrete }
  if first(widened) != "boom" {
    panic("annotated array binding lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_in_return_position() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn widen() -> Array<error, 2> {
  let concrete: Array<Boom, 2> = [Boom {}, Boom {}]
  concrete
}

fn test() {
  if widen()[1].Error() != "boom" {
    panic("returned array lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_in_struct_field() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

struct Holder {
  errs: Array<error, 2>,
}

fn test() {
  let concrete: Array<Boom, 2> = [Boom {}, Boom {}]
  let holder = Holder { errs: concrete }
  if holder.errs[0].Error() != "boom" {
    panic("struct field lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_in_assignment() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

struct Quiet {}

impl Quiet {
  fn Error(self) -> string {
    "quiet"
  }
}

fn test() {
  let mut errs: Array<error, 2> = [Quiet {}, Quiet {}]
  let concrete: Array<Boom, 2> = [Boom {}, Boom {}]
  errs = concrete
  if errs[0].Error() != "boom" {
    panic("assignment lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_built_at_interface_element_type_needs_no_rebuild() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn first(errs: Array<error, 2>) -> string {
  errs[0].Error()
}

fn test() {
  let errs: Array<error, 2> = [Boom {}, Boom {}]
  if first(errs) != "boom" {
    panic("array built at the interface element type was rebuilt wrongly")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_interface_elements_in_argument_position() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn describe(pair: (error, int)) -> string {
  pair.0.Error()
}

fn test() {
  let concrete = (Boom {}, 1)
  if describe(concrete) != "boom" {
    panic("tuple argument lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_interface_elements_in_let_annotation() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn describe(pair: (error, int)) -> string {
  pair.0.Error()
}

fn test() {
  let widened: (error, int) = (Boom {}, 1)
  if describe(widened) != "boom" {
    panic("annotated tuple binding lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_value_widens_to_annotated_loop_binding() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn describe(pair: (error, int)) -> string {
  pair.0.Error()
}

fn test() {
  let concrete = (Boom {}, 1)
  let widened: (error, int) = loop {
    break concrete
  }
  let booms: Array<Boom, 1> = [Boom {}]
  let errs: Array<error, 1> = loop {
    break booms
  }
  let e: error = loop {
    break Boom {}
  }
  if describe(widened) != "boom" || errs[0].Error() != "boom" || e.Error() != "boom" {
    panic("loop binding lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_value_widens_to_loop_slot() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn unit() {}

fn returned() -> Array<error, 1> {
  let booms: Array<Boom, 1> = [Boom {}]
  loop {
    break booms
  }
}

fn test() -> (Unknown, Option<int>) {
  let concrete = (Boom {}, 1)
  let booms: Array<Boom, 1> = [Boom {}]
  let in_block: (error, int) = {
    loop {
      break concrete
    }
  }
  let mut reassigned: Array<error, 1> = [Boom {}]
  reassigned = loop {
    break booms
  }
  let element: ((error, int), int) = ({ loop { break concrete } }, 2)
  let from_block: (error, int) = loop {
    break { concrete }
  }
  let from_paren: Array<error, 1> = loop {
    break ({ booms })
  }
  let payload: Option<Array<error, 1>> = loop {
    break Some(booms)
  }
  let callback: Unknown = loop {
    break { unit }
  }
  let fallible = loop {
    break Some(1)
  }
  let _ = in_block
  let _ = reassigned
  let _ = element
  let _ = from_block
  let _ = from_paren
  let _ = payload
  let _ = returned()
  (callback, fallible)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn break_stores_unit_in_unknown_slot() {
    let input = r#"
fn unit() {}

fn test(c: bool) -> (Unknown, Unknown, Unknown, Unknown, Unknown) {
  let bare: Unknown = loop {
    break
  }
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
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_interface_elements_in_let_block_value() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn describe(pair: (error, int)) -> string {
  pair.0.Error()
}

fn test() {
  let concrete = (Boom {}, 1)
  let widened: (error, int) = { concrete }
  if describe(widened) != "boom" {
    panic("annotated tuple binding lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_interface_elements_in_struct_field() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

struct Holder {
  pair: (error, int),
}

fn test() {
  let concrete = (Boom {}, 1)
  let holder = Holder { pair: concrete }
  if holder.pair.0.Error() != "boom" {
    panic("struct field lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_interface_elements_in_match_arm() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn describe(pair: (error, int)) -> string {
  pair.0.Error()
}

fn test() {
  let pair: (error, int) = match 1 {
    1 => (Boom {}, 1),
    _ => (Boom {}, 2),
  }
  if describe(pair) != "boom" {
    panic("match arm lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn nested_array_of_tuples_widens_to_interface_elements() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

fn first(rows: Array<(error, int), 2>) -> string {
  rows[0].0.Error()
}

fn test() {
  let concrete: Array<(Boom, int), 2> = [(Boom {}, 1), (Boom {}, 2)]
  if first(concrete) != "boom" {
    panic("nested container lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn array_of_concrete_widens_to_interface_elements_through_alias() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

type Errs = Array<error, 2>
type Booms = Array<Boom, 2>

struct Holder {
  errs: Errs,
}

fn first(errs: Errs) -> string {
  errs[0].Error()
}

fn give(concrete: Booms) -> Errs {
  concrete
}

fn test() {
  let concrete: Booms = [Boom {}, Boom {}]
  let mut assigned: Errs = give(concrete)
  assigned = concrete
  let held = Holder { errs: concrete }
  if first(concrete) != "boom" || first(assigned) != "boom" || first(held.errs) != "boom" {
    panic("aliased array lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_of_concrete_widens_to_interface_elements_through_alias() {
    let input = r#"
struct Boom {}

impl Boom {
  fn Error(self) -> string {
    "boom"
  }
}

type Pair = (error, int)
type Rows = Array<(error, int), 2>

fn first(rows: Rows) -> string {
  rows[0].0.Error()
}

fn test() {
  let pair: Pair = (Boom {}, 1)
  let concrete: Array<(Boom, int), 2> = [(Boom {}, 1), (Boom {}, 2)]
  if pair.0.Error() != "boom" || first(concrete) != "boom" {
    panic("aliased tuple lost its interface elements")
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_tail_return_converts_to_bare_parameter_interface() {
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

fn make() -> (Box<Option<Ref<Thing>>>, int) {
  (Bar {}, 2)
}

fn test() {
  let pair = make()
  match pair.0.get() {
    Some(_) => panic("expected None"),
    None => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn propagate_widens_error_slot_to_bare_parameter_interface() {
    let input = r#"
interface Failing<T> {
  fn get() -> T
}

struct Boom {}

impl Boom {
  fn get(self) -> Result<int, error> {
    Ok(1)
  }
}

fn source() -> Result<int, Boom> {
  Err(Boom {})
}

fn widen() -> Result<int, Failing<Result<int, error>>> {
  let n = source()?
  Ok(n)
}

fn main() {
  match widen() {
    Ok(_) => panic("expected error"),
    Err(f) => {
      match f.get() {
        Ok(v) => {
          if v != 1 {
            panic("wrong adapted value")
          }
        },
        Err(_) => panic("expected ok from get"),
      }
    },
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn return_err_widens_error_slot_to_bare_parameter_interface() {
    let input = r#"
interface Failing<T> {
  fn get() -> T
}

struct Boom {}

impl Boom {
  fn get(self) -> Result<int, error> {
    Ok(1)
  }
}

fn bail() -> Result<int, Failing<Result<int, error>>> {
  return Err(Boom {})
}

fn main() {
  match bail() {
    Ok(_) => panic("expected error"),
    Err(_) => {},
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_interface_tuple_payload_flattens_in_adapter() {
    let input = r#"
import "go:bufio"
import "go:errors"
import "go:net"
import "go:net/http"

struct Conn {}

impl Conn {
  fn Hijack(self) -> Result<(net.Conn, mut Ref<mut bufio.ReadWriter>), error> {
    Err(errors.New("no"))
  }
}

fn take(h: http.Hijacker) {
  let _ = h.Hijack()
}

fn main() {
  take(Conn {})
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[]);
}

#[test]
fn go_interface_sentinel_hint_returns_sentinel_in_adapter() {
    let input = r#"
import "go:example.com/idx"

struct Finder {}

impl Finder {
  fn Find(self, s: string) -> Option<int> {
    if s == "" { None } else { Some(0) }
  }
}

fn main() {
  idx.Use(Finder {})
}
"#;
    let typedef = r#"
pub interface Indexer {
  #[go(sentinel_minus_one)]
  fn Find(s: string) -> Option<int>
}

pub fn Use(i: Indexer)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/idx", typedef)]);
}

#[test]
fn go_interface_pointer_option_slots_bridge_in_adapter() {
    let input = r#"
import "go:example.com/box"

struct Holder {}

impl Holder {
  fn Value(self) -> Option<int> {
    Some(1)
  }
  fn Load(self) -> Result<Option<int>, error> {
    Ok(None)
  }
  fn Set(self, v: Option<int>) {
    let _ = v
  }
}

fn use_box(b: box.Box) {
  let _ = b.Value()
  match b.Load() {
    Ok(Some(v)) => { let _ = v },
    _ => {},
  }
  b.Set(Some(3))
}

fn main() {
  use_box(Holder {} as box.Box)
}
"#;
    let typedef = r#"
pub interface Box {
  fn Value() -> Option<int>
  fn Load() -> Result<Option<int>, error>
  fn Set(v: Option<int>)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/box", typedef)]);
}

#[test]
fn go_interface_bound_reaches_go_generic_constraint() {
    let input = r#"
import "go:crypto/hkdf"
import "go:crypto/sha256"
import "go:hash"

fn derive<H: hash.Hash>(h: fn() -> H, secret: Slice<byte>) -> Result<Slice<byte>, error> {
  hkdf.Key(h, secret, Slice.new<byte>(), "info", 16)
}

fn main() {
  let Ok(key) = derive(sha256.New, "secret" as Slice<byte>) else { panic("derive failed") }
  if key.length() != 16 { panic("wrong key length") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_interface_bound_method_call_converts_go_results() {
    let input = r#"
import "go:encoding/json"
import "go:io"

interface Sized {
  embed io.Writer
  fn size() -> int
}

struct Temp { c: int }

impl Temp {
  pub fn MarshalJSON(self) -> Result<Slice<byte>, error> {
    Ok(f"{self.c}" as Slice<byte>)
  }
  pub fn Write(self, p: Slice<byte>) -> Partial<int, error> {
    Partial.Ok(p.length())
  }
  fn size(self) -> int { self.c }
}

fn encode<M: json.Marshaler>(m: M) -> Result<Slice<byte>, error> {
  m.MarshalJSON()
}

fn push<W: Sized>(w: W) -> int {
  match w.Write("hello" as Slice<byte>) {
    Partial.Ok(n) => n + w.size(),
    _ => -1,
  }
}

fn main() {
  let Ok(b) = encode(Temp { c: 3 }) else { panic("encode failed") }
  if b as string != "3" { panic("wrong encoding") }
  if push(Temp { c: 100 }) != 105 { panic("wrong write count") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_interface_method_keeps_go_method_of_same_name() {
    let input = r#"
import "go:encoding/json"

pub interface Encoder<T> {
  fn MarshalJSON() -> T
}

fn encode<T, E: Encoder<T>>(e: E, _hint: T) -> T {
  e.MarshalJSON()
}

struct Other {}

impl Other {
  pub fn MarshalJSON(self) -> Result<Slice<byte>, error> { Ok("7" as Slice<byte>) }
}

struct Temp { pub c: int }

impl Temp {
  pub fn MarshalJSON(self) -> Result<Slice<byte>, error> {
    Ok(f"\"{self.c}C\"" as Slice<byte>)
  }
}

fn main() {
  let Ok(b) = json.Marshal(Temp { c: 21 }) else { panic("marshal failed") }
  if b as string != "\"21C\"" { panic("json.Marshal skipped MarshalJSON") }
  let hint: Result<Slice<byte>, error> = Ok([])
  let Ok(other) = encode(Other {}, hint) else { panic("encode failed") }
  if other as string != "7" { panic("wrong generic result") }
  let Ok(raw) = encode(Temp { c: 3 }, hint) else { panic("encode failed") }
  if raw as string != "\"3C\"" { panic("wrong generic encoding") }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn result_and_option_methods_through_embedding_interface() {
    let input = r#"
import "go:io"

interface Base {
  fn load() -> Result<int, error>
  fn find() -> Option<int>
}
interface Child { embed Base }
struct Source {}
impl Source {
  fn load(self) -> Result<int, error> { Err(io.EOF) }
  fn find(self) -> Option<int> { Some(1) }
}
fn main() {
  let c: Child = Source {}
  if c.load().is_ok() { panic("lost") }
  if c.find().is_none() { panic("lost") }
  let f = c.load
  let _ = f()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_tail_of_generic_closure_converts_to_bare_parameter_interface() {
    let input = r#"
struct Thing { v: int }
interface Box<T> { fn get() -> T }
struct Bar {}
impl Bar {
  fn get(self) -> Option<Ref<Thing>> { None }
}
fn apply<T>(f: fn() -> T) -> T { f() }
fn main() {
  let pair = apply(|| -> (Box<Option<Ref<Thing>>>, int) { (Bar {}, 2) })
  if pair.0.get().is_some() { panic("expected None") }
  let s: Slice<(Box<Option<Ref<Thing>>>, int)> = [(Bar {}, 3)]
  let _ = s
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn bound_value_cast_to_another_interface_dispatches_through_the_bound_requirement() {
    let input = r#"
import "go:fmt"

pub interface Named {
  fn name() -> Partial<int, error>
}

pub interface Labeled {
  fn name() -> Partial<int, error>
}

type Tag = Named

struct Dog {}

impl Dog {
  pub fn name(self) -> Partial<int, error> {
    Partial.Both(4, fmt.Errorf("eof"))
  }
}

fn show(n: Labeled) -> Partial<int, error> {
  n.name()
}

fn label<T: Tag>(t: T) -> Partial<int, error> {
  show(t as Labeled)
}

fn main() {
  fmt.Println(label(Dog {}))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn partial_bound_with_tagged_counterpart_name_calls_the_counterpart() {
    let input = r#"
import "go:fmt"
import "go:errors"

interface Getter<T> {
  fn get() -> T
}

interface Loader {
  fn get() -> Partial<int, error>
}

struct Cell { v: int }

impl Cell {
  fn get(self) -> int { self.v }
}

struct Src { n: int }

impl Src {
  fn get(self) -> Partial<int, error> {
    if self.n > 0 { Partial.Ok(self.n) } else { Partial.Both(1, errors.New("low")) }
  }
}

fn read<G: Getter<int>>(g: G) -> int { g.get() }

fn load<L: Loader>(l: L) -> string {
  match l.get() {
    Partial.Ok(n) => f"ok {n}",
    Partial.Err(e) => f"err {e}",
    Partial.Both(n, e) => f"both {n} {e}",
  }
}

fn main() {
  fmt.Println(read(Cell { v: 4 }))
  fmt.Println(load(Src { n: 2 }))
  fmt.Println(load(Src { n: 0 }))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_index_read_converts_key_into_adapted_interface() {
    let input = r#"
import "go:fmt"

interface Get<T> {
  fn get() -> Option<T>
}

pub struct X { pub v: int }

pub struct S { pub n: int }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(&X { v: self.n }) }
}

fn main() {
  let m: Map<Get<Ref<X>>, string> = Map.new()
  fmt.Println(m[S { n: 3 }])
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_index_write_converts_key_into_adapted_interface() {
    let input = r#"
import "go:fmt"

interface Get<T> {
  fn get() -> Option<T>
}

pub struct X { pub v: int }

pub struct S { pub n: int }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(&X { v: self.n }) }
}

fn main() {
  let m: mut Map<Get<Ref<X>>, string> = Map.new()
  m[S { n: 3 }] = "a"
  fmt.Println(m.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn map_index_compound_write_converts_key_into_adapted_interface() {
    let input = r#"
import "go:fmt"

interface Get<T> {
  fn get() -> Option<T>
}

pub struct X { pub v: int }

pub struct S { pub n: int }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(&X { v: self.n }) }
}

fn main() {
  let m: mut Map<Get<Ref<X>>, int> = Map.new()
  m[S { n: 3 }] += 2
  fmt.Println(m.length())
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn select_send_converts_value_into_adapted_interface() {
    let input = r#"
import "go:fmt"

interface Get<T> {
  fn get() -> Option<T>
}

pub struct X { pub v: int }

pub struct S { pub n: int }

impl S {
  fn get(self) -> Option<Ref<X>> { Some(&X { v: self.n }) }
}

fn main() {
  let c = Channel.buffered<Get<Ref<X>>>(1)
  select {
    c.send(S { n: 3 }) => fmt.Println("sent"),
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn tuple_destructuring_adapts_element_once() {
    let input = r#"
interface I<T> { fn get() -> T }
struct S {}
impl S { fn get(self) -> Option<int> { None } }
fn main() {
  let (i, n): (I<Option<int>>, int) = (S {}, 1)
  let _ = i.get()
  let _ = n
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn generic_type_behind_comma_ok_interface_gets_generic_adapter() {
    let input = r#"
struct Entry { name: string }

pub interface Cache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Entry>>
}

struct MyCache<T> { item: T }

impl<T> MyCache<T> {
  fn Get(self, _key: string) -> Option<Ref<Entry>> {
    None
  }
}

fn wrap<T>(c: MyCache<T>) -> Cache {
  c
}

fn main() {
  let _ = wrap(MyCache { item: 1 })
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn adapter_rejects_inherited_reserved_go_method() {
    let input = r#"
import "go:example.com/foreign"

struct Service { embed foreign.Base }

impl Service {
  pub fn fetch(self) -> Option<Ref<int>> { None }
}

fn main() {
  let value: foreign.API = Service { Base: foreign.Base {} }
  let _ = value.LisetteAdapterInner()
}
"#;
    let typedef = r#"
pub struct Base {}
impl Base { pub fn LisetteAdapterInner(self) -> int }
pub interface API {
  fn LisetteAdapterInner() -> int
  #[go(comma_ok)]
  fn Fetch() -> Option<Ref<int>>
}
"#;
    let diagnostics =
        emit_diagnostics_with_go_typedefs(input, &[("go:example.com/foreign", typedef)]);
    let codes: Vec<_> = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic.code_str())
        .collect();
    assert_eq!(codes, ["emit.reserved_go_method"], "got: {diagnostics:?}");
}

#[test]
fn cast_to_go_imported_struct_looks_through_adapters() {
    let input = r#"
import "go:example.com/producer"

fn main() {
  let x = producer.Make()
  let n = if let Some(local) = assert_type<producer.Local>(x) { local.N } else { -1 }
  let _ = n
}
"#;
    let typedef = r#"
pub struct Local { pub N: int }
pub fn Make() -> Unknown
"#;
    let go = emit_with_go_typedefs(input, &[("go:example.com/producer", typedef)]).go_code();
    assert!(
        go.contains("lisette.Cast[producer.Local](x)"),
        "a Go-imported struct can arrive inside a compiler-generated adapter, got:\n{go}"
    );
}
