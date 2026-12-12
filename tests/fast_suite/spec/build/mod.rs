use crate::_harness::go::formatted_go;
mod deps_layers;
mod diagnostics_layers;
mod emit_layers;
mod format_layers;
mod lsp_layers;
mod package_namespace;
mod semantics_layers;
mod syntax_layers;
mod use_paths;

use crate::_harness::build::{
    compile_check, compile_check_project, compile_check_script, compile_check_with_locator,
    compile_project_files, compile_project_files_with_tests, compile_script_entry,
    locator_with_go_dep, try_compile_project_files, try_compile_project_files_with_tests,
};
use crate::_harness::filesystem::MockFileSystem;
use crate::_harness::infer::{has_code, infer};
use crate::assert_build_snapshot;
use semantics::CompilePhase;
use syntax::ENTRY_PACKAGE_ID;

#[test]
fn enum_layout_import_aliases_belong_to_each_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "types.lis",
        r#"
import clock "go:time"

enum Event { At(clock.Time), Empty }

fn first(event: Event) -> Option<clock.Time> {
  match event {
    Event.At(value) => Some(value),
    Event.Empty => None,
  }
}
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import timer "go:time"
import "go:fmt"

fn second(event: Event) -> Option<timer.Time> {
  match event {
    Event.At(value) => Some(value),
    Event.Empty => None,
  }
}

fn main() {
  let event = Event.At(timer.Now())
  fmt.Println(first(event), second(event))
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn unnecessary_mut_holds_while_permission_errors_stand() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn clear_first(items: Slice<int>) {
    items[0] = 0
}

fn main() {
    let mut xs = [1, 2]
    clear_first(xs)
    fmt.Println(xs)
}
"#,
    );
    let analysis = compile_check(fs);
    assert!(
        analysis
            .diagnostics()
            .iter()
            .any(|d| d.code_str() == Some("infer.write_through_read_only")),
        "the permission error must stand"
    );
    assert!(
        analysis
            .diagnostics()
            .iter()
            .all(|d| d.code_str() != Some("lint.unnecessary_mut")),
        "unnecessary_mut must hold while permission errors stand"
    );
}

#[test]
fn unnecessary_mut_silent_on_indirect_writable_consumption() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

type Items = mut Slice<int>
type Factory = fn() -> mut Slice<int>

struct Buf {
    xs: Items,
}

impl Buf {
    fn set_first(self: mut Buf) {
        self.xs[0] = 9
    }
}

struct FactoryBox {
    get: Factory,
}

enum Load {
    Data(Items),
    Empty,
}

struct W(Items)

fn make() -> mut Slice<int> {
    [1, 2]
}

fn main() {
    let mut b = Buf { xs: [1, 2] }
    b.set_first()
    fmt.Println(b.xs)

    let mut fb = FactoryBox { get: make }
    let mut fresh = fb.get()
    fresh[0] = 9
    fmt.Println(fresh)

    let mut load = Load.Data([1, 2])
    if let Load.Data(xs) = load {
        xs[0] = 9
    }

    let mut w = W([1, 2])
    let W(inner) = w
    inner[0] = 9
    fmt.Println(inner)
}
"#,
    );
    let analysis = compile_check(fs);
    assert!(
        analysis
            .diagnostics()
            .iter()
            .all(|d| !d.code_str().is_some_and(|c| c.starts_with("infer."))),
        "every binding's mut is load-bearing, the program must check clean"
    );
    assert!(
        analysis
            .diagnostics()
            .iter()
            .all(|d| d.code_str() != Some("lint.unnecessary_mut")),
        "receiver, field, scrutinee, and destructure consumption must count as mutable use"
    );
}

#[test]
fn unnecessary_mut_silent_on_writing_interface_argument() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:io"
import "go:strings"
import "go:fmt"

fn main() {
    let mut reader = strings.NewReader("hello")
    match io.ReadAll(reader) {
        Partial.Ok(_) => fmt.Print("ok"),
        Partial.Both(_, _) => fmt.Print("both"),
        Partial.Err(_) => fmt.Print("err"),
    }
}
"#,
    );
    let analysis = compile_check(fs);
    assert!(
        analysis
            .diagnostics()
            .iter()
            .all(|d| !d.code_str().is_some_and(|c| c.starts_with("infer."))),
        "a writable reference satisfies `io.Reader`, the program must check clean"
    );
    assert!(
        analysis
            .diagnostics()
            .iter()
            .all(|d| d.code_str() != Some("lint.unnecessary_mut")),
        "`Reader.Read` writes through the receiver, so the interface argument uses the `mut`"
    );
}

#[test]
fn unnecessary_mut_silent_on_for_mut_element_write() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
    let mut rows = [[1, 2], [3, 4]]
    for mut r in rows {
        r[0] = 9
    }
    fmt.Println(rows)
}
"#,
    );
    let analysis = compile_check(fs);
    assert!(
        analysis
            .diagnostics()
            .iter()
            .all(|d| d.code_str() != Some("lint.unnecessary_mut")),
        "a `for mut` element write must count as mutable use of the collection"
    );
}

#[test]
fn unnecessary_mut_still_fires_on_read_only_use() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

struct Point {
    x: int,
}

fn main() {
    let mut a = [1, 2]
    fmt.Println(a)

    let mut p = Point { x: 1 }
    fmt.Println(p.x)
}
"#,
    );
    let analysis = compile_check(fs);
    let warnings = analysis
        .diagnostics()
        .iter()
        .filter(|d| d.code_str() == Some("lint.unnecessary_mut"))
        .count();
    assert_eq!(warnings, 2, "read-only bindings must still warn");
}

#[test]
fn private_types_exposed_to_another_package_keep_exported_names() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
struct Hidden { n: int }

struct Leaf { pub n: int }

struct Holder { pub leaf: Leaf }

struct InTuple { pub t: int }

struct InFn { pub f: int }

enum Kind { Small, Large }

struct Internal { n: int }

enum Shape { Dot, Line(int) }

pub struct Api { pub pair: (InTuple, int) }

pub fn make_hidden() -> Hidden { Hidden { n: 1 } }

pub fn make_holder() -> Holder { Holder { leaf: Leaf { n: 7 } } }

pub fn make_api() -> Api { Api { pair: (InTuple { t: 2 }, 3) } }

pub fn callback() -> fn(InFn) -> int { |x: InFn| x.f * 2 }

pub fn kinds() -> Slice<Kind> { [Kind.Small, Kind.Large] }

pub fn internal() -> int {
  let i = Internal { n: 8 }
  match Shape.Line(i.n) {
    Shape.Dot => 0,
    Shape.Line(n) => n,
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

fn main() {
  let hiddens = [lib.make_hidden(), lib.make_hidden()]
  let leaves = [lib.make_holder().leaf]
  let pairs = [lib.make_api().pair]
  let callbacks = [lib.callback()]
  let kinds = [lib.kinds()[0]]
  fmt.Println(hiddens.length(), leaves[0].n, pairs[0].0.t, callbacks.length(), kinds.length(), lib.internal())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_constructor_type_args() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "util",
        "box.lis",
        r#"
pub struct Box<T> {
  pub items: Slice<T>,
}

impl<T> Box<T> {
  pub fn new() -> Box<T> {
    Box { items: [] }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "util"

fn main() {
  let b: util.Box<string> = util.Box.new()
  fmt.Println(b.items)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn aliased_local_package_survives_go_import_name_clash() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "http",
        "foo.lis",
        r#"
pub struct Foo {}

impl Foo {
  pub fn new() -> Foo {
    Foo {}
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:net/http"
import "go:fmt"

import foo "http"

fn main() {
  let made = foo.Foo.new()
  let built = foo.Foo {}
  let n = 1
  let pinned = (http.StatusOK << n) as float64
  fmt.Println(made)
  fmt.Println(built)
  fmt.Println(http.MethodGet)
  fmt.Println(pinned)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cast_shift_imported_package_const_count_needs_no_pin() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "config",
        "config.lis",
        r#"
pub const SHIFT = 60 + 8
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "config"

fn main() {
  fmt.Println((1 << config.SHIFT) as float64)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_constant_above_max_int_converts_to_its_type() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:math"

const BELOW_MAX: uint64 = math.MaxUint64 - 1

fn main() {
  let big = math.MaxUint64
  let max: uint = math.MaxUint
  let complement = ^math.MaxUint64
  let negative = (math.MinInt64 - 1) + 1
  fmt.Println(big, max, complement, complement == 0, negative, BELOW_MAX)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn display_cross_package_to_string_exported() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "util",
        "point.lis",
        r#"
#[display]
pub struct Point {
  pub x: int,
  pub y: int,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "util"

fn main() {
  let p = util.Point { x: 1, y: 2 }
  fmt.Print(p.to_string())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn embedded_cross_package_json_string_field_blocks_shadow() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "dep",
        "inner.lis",
        r#"
#[display]
pub struct Logger { pub prefix: string }

#[json]
pub struct Inner {
  embed Logger,
  string: int,
}

pub fn make(p: string, n: int) -> Inner {
  Inner { Logger: Logger { prefix: p }, string: n }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "dep"

struct Outer {
  embed dep.Inner,
  pub name: string,
}

fn main() {
  let o = Outer { Inner: dep.make("srv:", 5), name: "n" }
  fmt.Println(o)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn promoted_field_through_private_embed_of_another_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "support",
        "lib.lis",
        r#"
struct inner { pub value: int }
pub struct Outer { embed inner }

pub fn make() -> Outer {
  Outer { inner: inner { value: 4 } }
}

pub fn read(x: Outer) -> int {
  x.value
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "support"

struct Wrapper { embed support.Outer }

fn main() {
  let w = Wrapper { Outer: support.make() }
  let _ = w.value + support.read(w.Outer)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn display_cross_package_satisfies_local_interface() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "util",
        "point.lis",
        r#"
#[display]
pub struct Point {
  pub x: int,
  pub y: int,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "util"

interface Display {
  fn to_string() -> string
}

fn render(value: Display) -> string {
  value.to_string()
}

fn main() {
  let p = util.Point { x: 1, y: 2 }
  fmt.Print(render(p))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_name_collision_user_to_string_wrong_signature() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[display]
struct A {
  x: int,
}

impl A {
  fn to_string(self) -> int {
    0
  }
}

fn main() {
  let a = A { x: 1 }
  let _ = a.to_string()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "a wrong-signature user to_string does not suppress synthesis, so the synthesized to_string collides with it; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_function_named_like_reserved_package_alias() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import documentation "go:strings"

fn documentation_() -> string {
  documentation.ToUpper("a")
}

fn main() {
  let _ = documentation_()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.is_empty(),
        "the import binds `documentation` in Go, so the escape remap numbers `documentation_` past it; got: {codes:?}"
    );
}

#[test]
fn associated_function_go_names() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "env",
        "mod.lis",
        r#"
pub struct Release {
  pub version: int,
}

impl Release {
  pub fn minimum() -> Release {
    Release { version: 1 }
  }

  pub fn new(version: int) -> Release {
    Release { version }
  }

  pub fn map_version<U>(self, f: fn(int) -> U) -> U {
    f(self.version)
  }
}

struct Host {
  name: string,
}

impl Host {
  fn detect() -> Host {
    Host.new("local")
  }

  fn new(name: string) -> Host {
    Host { name }
  }
}

struct URLParser {
  base: string,
}

impl URLParser {
  fn from_base(base: string) -> URLParser {
    URLParser { base }
  }
}

struct G {}

impl G {
  fn o() -> int { 1 }
}

struct URL {}

impl URL {
  fn x() -> int { 2 }
}

struct İtem {}

impl İtem {
  fn detect() -> int { 3 }
}

pub fn host_name() -> string {
  Host.detect().name + URLParser.from_base("b").base
}

struct Len {}

impl Len {
  fn __() -> int { 4 }
}

pub struct Pub {}

impl Pub {
  pub fn __() -> int { 5 }
}

struct Foo {}

impl Foo {
  fn __() -> int { 6 }
}

fn foo__() -> int { 7 }

pub fn sum() -> int {
  G.o() + URL.x() + İtem.detect() + Len.__() + Pub.__() + Foo.__() + foo__()
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "env"

fn main() {
  let release = env.Release.new(2)
  let _ = env.Release.minimum()
  let _ = release.map_version(|v| v + 1)
  let _ = env.host_name()
  let _ = env.sum()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_name_collision_constructor_and_new_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Host {
  pub name: string,
}

impl Host {
  pub fn new(name: string) -> Host {
    Host { name }
  }
}

pub fn new_host() -> Host {
  Host.new("local")
}

fn main() {
  let _ = new_host()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "`Host.new` and `new_host` both become `NewHost` in Go; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_associated_functions_of_two_types() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Host {}

impl Host {
  pub fn name_x() -> int {
    1
  }
}

pub struct HostName {}

impl HostName {
  pub fn x() -> int {
    2
  }
}

fn main() {
  let _ = Host.name_x() + HostName.x()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "`Host.name_x` and `HostName.x` both become `HostNameX` in Go; got: {codes:?}"
    );
}

#[test]
fn embedded_display_beside_string_field_needs_no_shadow() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[display]
struct Logger {
  pub prefix: string,
}

struct Server {
  embed Logger,
  pub string: int,
}

fn main() {
  let s = Server { Logger: Logger { prefix: "srv:" }, string: 5 }
  let _ = s.string
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "the `String` field occupies the selector, so no shadow is synthesized and nothing collides; got: {codes:?}"
    );
}

#[test]
fn user_function_returning_result_no_type_args() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:strconv"

fn parse_int(s: string) -> Result<int, error> {
  strconv.Atoi(s)
}

fn main() {
  match parse_int("42") {
    Ok(n) => fmt.Println(n),
    Err(e) => fmt.Println(e),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_option_call_wrapped() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:go/doc/comment"
import "go:fmt"

fn main() {
  let result = comment.DefaultLookupPackage("math");
  fmt.Print(result.is_some())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_result_ref_nil_guard() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:os"
import "go:fmt"

fn main() {
  let result = os.Open("/tmp/test.txt");
  fmt.Print(result.is_ok())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_single_pointer_option_wrapped() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:flag"
import "go:fmt"

fn main() {
  let result = flag.Lookup("verbose");
  fmt.Print(result.is_some())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_method_single_pointer_option_wrapped() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:container/list"
import "go:fmt"

fn main() {
  let mut l = list.New()
  let _ = l.PushBack(42)
  let front = l.Front()
  fmt.Print(front.is_some())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_method_result_wrapped() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:bufio"
import "go:strings"
import "go:fmt"

fn main() {
  let mut reader = bufio.NewReader(strings.NewReader("hello\nworld"))
  let b = reader.ReadByte()
  match b {
    Ok(c) => fmt.Print(c),
    Err(_) => fmt.Print("error"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_partial_wrap_nil_guards_nilable_ok() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:go/parser"
import "go:fmt"

fn main() {
  match parser.ParseExpr("1 + 2") {
    Partial.Ok(_) => fmt.Print("ok"),
    Partial.Both(_, _) => fmt.Print("both"),
    Partial.Err(_) => fmt.Print("err"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_partial_wrap_nil_guards_nilable_collection() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:io"
import "go:strings"
import "go:fmt"

fn main() {
  let mut reader = strings.NewReader("hello")
  match io.ReadAll(reader) {
    Partial.Ok(_) => fmt.Print("ok"),
    Partial.Both(_, _) => fmt.Print("both"),
    Partial.Err(_) => fmt.Print("err"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_method_option_comma_ok_wrapped() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:context"
import "go:fmt"

fn main() {
  let ctx = context.Background()
  let deadline = ctx.Deadline()
  fmt.Print(deadline.is_some())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_nullable_comma_ok_nil_check() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:runtime/debug"
import "go:fmt"

fn main() {
  let info = debug.ReadBuildInfo()
  fmt.Print(info.is_some())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_type_alias_field_access() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "geo",
        "lib.lis",
        r#"
pub struct Point { pub x: int, pub y: int }

pub type Coordinate = Point
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "geo"

fn get_x(c: geo.Coordinate) -> int {
  c.x
}

fn main() {
  let c = geo.Point { x: 10, y: 20 };
  let _ = get_x(c)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_basic() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let result = utils.add(1, 2)
}
"#,
    );

    fs.add_file(
        "utils",
        "helpers.lis",
        r#"
pub fn add(a: int, b: int) -> int {
  return a + b
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_tuple_struct_field_access() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types",
        "lib.lis",
        r#"
pub struct UserId(int)
pub struct Point(int, int)
pub struct Pair<A, B>(A, B)
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "types"

fn get_raw_id(id: types.UserId) -> int {
  id.0
}

fn get_x(p: types.Point) -> int {
  p.0
}

fn main() {
  let id = types.UserId(42);
  let p = types.Point(10, 20);
  let pair = types.Pair(1, "hello");
  let _ = get_raw_id(id) + get_x(p) + pair.0
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_generic_tuple_struct_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types",
        "lib.lis",
        r#"
pub struct Wrapper<T>(T)

impl<T> Wrapper<T> {
  pub fn unwrap(self: Wrapper<T>) -> T {
    self.0
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "types"

fn main() {
  let w = types.Wrapper(42);
  let _ = w.unwrap()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_ufcs_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types",
        "lib.lis",
        r#"
pub struct Box<T> { pub value: T }

impl<T> Box<T> {
  pub fn map<U>(self: Box<T>, f: fn(T) -> U) -> Box<U> {
    Box { value: f(self.value) }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "types"

fn main() {
  let b = types.Box { value: 10 };
  let mapped = b.map(|x: int| x * 2);
  let _ = mapped.value
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn error_in_imported_file_shows_correct_source() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "math",
        "lib.lis",
        r#"
pub fn add(a: int, b: int) -> int {
  return "not a number"
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "math"

fn main() {
  let _ = math.add(1, 2)
}
"#,
    );

    let result = compile_check(fs);

    assert_eq!(result.errors().len(), 1, "Expected exactly one error");

    let error = &result.errors()[0];
    let file_id = error.file_id().expect("Error should have a file_id");

    let file = result
        .emit_input
        .files
        .get(&file_id)
        .expect("file_id should exist in files map");

    assert_eq!(
        file.name, "lib.lis",
        "Error should be in lib.lis, not main.lis"
    );

    assert!(
        file.source.contains(r#"return "not a number""#),
        "Source should contain the erroneous code from math/lib.lis"
    );
}

#[test]
fn multipackage_pipeline_in_dependency() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
fn double(x: int) -> int {
  x * 2
}

pub fn quadruple(x: int) -> int {
  x |> double |> double
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let _ = utils.quadruple(10)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_if_let_in_dependency() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
pub fn unwrap_or_default(opt: Option<int>) -> int {
  if let Some(x) = opt {
    x
  } else {
    0
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let _ = utils.unwrap_or_default(Some(42))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn entry_package_enum_qualified_variant_pattern() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Color {
  Red,
  Green,
  Blue,
}

fn color_to_int(c: Color) -> int {
  match c {
    Color.Red => 1,
    Color.Green => 2,
    Color.Blue => 3,
  }
}

fn main() {
  let _ = color_to_int(Color.Red)
}
"#,
    );

    let result = compile_check(fs);

    assert!(
        result.errors().is_empty(),
        "Expected no errors when matching enum variants with qualified names, got: {:?}",
        result.errors()
    );
}

#[test]
fn pattern_analysis_runs_on_dependency_packages() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
pub enum Status {
  Active,
  Inactive,
  Pending,
}

pub fn status_code(s: Status) -> int {
  match s {
    Status.Active => 1,
    Status.Inactive => 2,
    // Missing: Pending - should trigger non-exhaustive error
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let _ = utils.status_code(utils.Status.Active)
}
"#,
    );

    let result = compile_check(fs);

    let has_exhaustiveness_error = result
        .errors()
        .iter()
        .any(|e| e.to_string().to_lowercase().contains("not exhaustive"));

    assert!(
        has_exhaustiveness_error,
        "Expected non-exhaustive pattern error, got: {:?}",
        result.errors()
    );
}

#[test]
fn linting_runs_on_dependency_packages() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
pub fn compute() -> int {
  let unused_var = 42;  // Should trigger unused variable warning
  100
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let _ = utils.compute()
}
"#,
    );

    let result = compile_check(fs);

    assert!(
        result.errors().is_empty(),
        "Expected no errors, got: {:?}",
        result.errors()
    );

    let has_unused_warning = result
        .lints()
        .iter()
        .any(|l| l.to_string().to_lowercase().contains("unused"));

    assert!(
        has_unused_warning,
        "Expected unused variable warning in dependency package, got lints: {:?}",
        result.lints()
    );
}

#[test]
fn no_duplicate_fact_lints_in_multifile_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
pub fn compute() -> int {
  let unused_var = 42;
  100
}
"#,
    );

    fs.add_file(
        "utils",
        "helpers.lis",
        r#"
pub fn helper() -> int { 1 }
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let _ = utils.compute() + utils.helper()
}
"#,
    );

    let result = compile_check(fs);

    assert!(
        result.errors().is_empty(),
        "Expected no errors, got: {:?}",
        result.errors()
    );

    let unused_warnings: Vec<_> = result
        .lints()
        .iter()
        .filter(|l| l.to_string().to_lowercase().contains("unused"))
        .collect();

    assert_eq!(
        unused_warnings.len(),
        1,
        "Expected exactly 1 unused variable warning, got {}: {:?}",
        unused_warnings.len(),
        unused_warnings
    );
}

#[test]
fn unused_variables_prefixed_in_go_output() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn process(unused_param: int, used_param: int) -> int {
  let unused_var = 42;
  let used_var = used_param * 2;
  used_var
}

fn main() {
  let _ = process(1, 2)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_enum_constructors_not_leaked() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
pub fn add(a: int, b: int) -> int {
  a + b
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

enum Color {
  Red,
  Green,
}

fn main() {
  let x = utils.add(1, 2);
  let c = Color.Red;
  let _ = x
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_cross_package_enum_usage() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "shapes",
        "lib.lis",
        r#"
pub struct Circle {
  pub radius: float64,
}

pub enum ShapeKind {
  CircleKind(Circle),
  RectKind { width: float64, height: float64 },
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "shapes"

fn describe(s: shapes.ShapeKind) -> float64 {
  match s {
    shapes.ShapeKind.CircleKind(c) => c.radius,
    shapes.ShapeKind.RectKind { width, height } => width * height,
  }
}

fn main() {
  let circle = shapes.Circle { radius: 5.0 };
  let shape = shapes.ShapeKind.CircleKind(circle);
  let _ = describe(shape)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_enum_private_payload_bound_from_another_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "shapes",
        "lib.lis",
        r#"
struct Inner { v: int }

pub enum E { Foo { x: Inner }, Bar }

pub fn make() -> E { E.Foo { x: Inner { v: 3 } } }
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "shapes"

fn main() {
  match shapes.make() {
    shapes.E.Foo { x } => fmt.Println(x),
    shapes.E.Bar => fmt.Println("bar"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_intra_package_function_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "math_utils",
        "lib.lis",
        r#"
pub fn square(x: float64) -> float64 {
  x * x
}

pub fn double_square(x: float64) -> float64 {
  square(x) * 2.0
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "math_utils"

fn main() {
  let _ = math_utils.double_square(3.0)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_static_method_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "shapes",
        "lib.lis",
        r#"
pub struct Point {
  pub x: int,
  pub y: int,
}

impl Point {
  pub fn new(x: int, y: int) -> Point {
    Point { x: x, y: y }
  }

  pub fn squared_distance(self: Point) -> int {
    self.x * self.x + self.y * self.y
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "shapes"

fn main() {
  let p = shapes.Point.new(3, 4);
  let _ = p.squared_distance()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn static_method_name_casing_consistency() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "api",
        "lib.lis",
        r#"
pub struct Service {
  pub name: string,
}

impl Service {
  pub fn new(name: string) -> Service {
    Service { name: name }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "api"

struct Helper {
  value: int,
}

impl Helper {
  fn new(v: int) -> Helper {
    Helper { value: v }
  }
}

fn main() {
  let svc = api.Service.new("test")
  let h = Helper.new(42)
  let _ = svc.name
  let _ = h.value
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_import_between_local_packages() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "mymath",
        "lib.lis",
        r#"
pub fn abs(n: int) -> int {
  if n < 0 { -n } else { n }
}
"#,
    );

    fs.add_file(
        "shapes",
        "lib.lis",
        r#"
import "mymath"

pub struct Point {
  pub x: int,
  pub y: int,
}

impl Point {
  pub fn manhattan_distance(self: Point, other: Point) -> int {
    mymath.abs(self.x - other.x) + mymath.abs(self.y - other.y)
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "shapes"

fn main() {
  let p1 = shapes.Point { x: 3, y: 4 };
  let p2 = shapes.Point { x: 0, y: 0 };
  let _ = p1.manhattan_distance(p2)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_deep_nested_path() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "nested/deep/package",
        "mod.lis",
        r#"
pub fn foo() -> int {
  42
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "nested/deep/package"

fn main() {
  let _ = package.foo()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_type_alias_struct_literal() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "internal",
        "mod.lis",
        r#"
pub struct Secret {
  pub value: int,
}
"#,
    );

    fs.add_file(
        "api",
        "mod.lis",
        r#"
import "internal"

pub type PublicSecret = internal.Secret
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "api"

fn main() {
  let s = api.PublicSecret { value: 42 };
  let _ = s.value
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_generic_type_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types",
        "mod.lis",
        r#"
pub struct Box<T> {
  pub value: T,
}
"#,
    );

    fs.add_file(
        "utils",
        "mod.lis",
        r#"
import "types"

pub type Container<T> = types.Box<T>
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "utils"

fn main() {
  let b = utils.Container { value: 42 };
  let _ = b.value
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_type_alias_enum_all_variants() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "events",
        "mod.lis",
        r#"
pub enum Event {
  Click { x: int, y: int },
  KeyPress(string),
  Close,
}
"#,
    );

    fs.add_file(
        "api",
        "mod.lis",
        r#"
import "events"

pub type UIEvent = events.Event
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "api"

fn main() {
  // Struct variant through type alias
  let _ = api.UIEvent.Click { x: 10, y: 20 };
  // Tuple variant through type alias
  let _ = api.UIEvent.KeyPress("Enter");
  // Unit variant through type alias
  let _ = api.UIEvent.Close;
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_type_alias_enum_pattern_matching() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "events",
        "mod.lis",
        r#"
pub enum Event {
  Click { x: int, y: int },
  KeyPress(string),
  Close,
}
"#,
    );

    fs.add_file(
        "api",
        "mod.lis",
        r#"
import "events"

pub type UIEvent = events.Event
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "api"

fn main() {
  let e = api.UIEvent.Click { x: 10, y: 20 };

  // Pattern matching through type alias
  match e {
    api.UIEvent.Click { x, y } => { let _ = x + y; },
    api.UIEvent.KeyPress(k) => { let _ = k; },
    api.UIEvent.Close => {},
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn entry_package_type_alias_cross_package_enum_variant() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "palette",
        "mod.lis",
        r#"
pub enum Color {
  RGB,
  Named(string),
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "palette"

type LocalColor = palette.Color

fn main() {
  let _ = LocalColor.RGB
  let _ = LocalColor.Named("teal")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn entry_package_named_primitive_alias_const_patterns() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:reflect"

type K = reflect.Kind

fn name_of(k: K) -> string {
  match k {
    reflect.String => "string",
    reflect.Int => "int",
    _ => "other",
  }
}

fn main() {
  fmt.Println(name_of(reflect.String))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_enum_static_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "shapes",
        "mod.lis",
        r#"
pub enum Color {
  Red,
  Green,
  Blue,
}

impl Color {
  pub fn default() -> Color {
    Color.Red
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "shapes"

fn main() {
  let c = shapes.Color.default();
  let _ = c;
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn iterate_enum_named_go_keyword() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[iterate]
enum map {
  A,
  B,
}

fn main() {
  let _ = map.variants()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn derived_names_of_go_keyword_types() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[iterate]
enum map {
  Tag,
  A,
}

struct func {
  pub n: int,
}

impl func {
  fn new(n: int) -> func {
    func { n: n }
  }

  fn create(n: int) -> func {
    func.new(n)
  }
}

fn main() {
  let make = func.new
  let _ = make(1)
  let _ = func.create(3)
  let _ = map.variants()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn iterate_enum_export_name_consistency() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[iterate]
pub enum PublicPhase {
  Build,
}

#[iterate]
enum LocalPhase {
  Check,
}

fn main() {
  let _ = LocalPhase.variants()
  let _ = PublicPhase.variants()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_iterate_enum() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "phases",
        "mod.lis",
        r#"
#[iterate]
pub enum BuildPhase {
  Validate,
  Parse,
  Codegen,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "phases"

fn main() {
  let mut total = 0
  for _phase in phases.BuildPhase.variants() {
    total = total + 1
  }
  let _ = total
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn receiver_name_collision_with_parameter() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "builder",
        "mod.lis",
        r#"
pub struct StringBuilder {
  pub content: string,
}

impl StringBuilder {
  pub fn append(self: StringBuilder, s: string) -> StringBuilder {
    StringBuilder { content: self.content + s }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "builder"

fn main() {
  let sb = builder.StringBuilder { content: "hello" };
  let sb2 = sb.append(" world");
  let _ = sb2;
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_struct_literal_none_unwrap() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:runtime/debug"
import "go:fmt"

fn main() {
  let mod_ = debug.Module {
    Path: "example.com/mod",
    Version: "v1.0.0",
    Sum: "",
    Replace: None,
  }
  fmt.Print(mod_.Path)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_struct_field_assignment_unwrap() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:runtime/debug"
import "go:fmt"

fn main() {
  let mut replacement = debug.Module {
    Path: "example.com/replacement",
    Version: "v2.0.0",
    Sum: "",
    Replace: None,
  }
  let mut mod_ = debug.Module {
    Path: "example.com/mod",
    Version: "v1.0.0",
    Sum: "",
    Replace: None,
  }
  mod_.Replace = Some(&replacement)
  fmt.Print(mod_.Path)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_map_nullable_value_unwrap_preserves_none_keys() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:go/ast"
import "go:fmt"

fn main() {
  let none: Option<int> = None
  let mut obj = ast.Object {
    Kind: ast.Bad,
    Name: "x",
    Decl: none,
    Data: none,
    Type: none,
  }
  let mut objects = Map.new<string, Option<mut Ref<ast.Object>>>()
  objects["present"] = Some(&obj)
  objects["absent"] = None
  let scope = ast.Scope {
    Outer: None,
    Objects: Some(objects.clone()),
  }
  fmt.Print(scope.Objects)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn same_package_cross_file_method_casing() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "shapes",
        "types.lis",
        r#"
pub struct Point {
  pub x: float64,
  pub y: float64,
}

impl Point {
  pub fn new(x: float64, y: float64) -> Point {
    Point { x: x, y: y }
  }
}

pub struct Builder {
  pub x: float64,
  pub y: float64,
}

impl Builder {
  pub fn new() -> Builder {
    Builder { x: 0.0, y: 0.0 }
  }

  pub fn with_x(self: Builder, x: float64) -> Builder {
    Builder { x: x, y: self.y }
  }
}
"#,
    );

    fs.add_file(
        "shapes",
        "use_types.lis",
        r#"
pub fn test_local_static() -> float64 {
  let p = Point.new(1.0, 2.0);
  let b = Builder.new().with_x(5.0);
  p.x + b.x
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "shapes"

fn main() {
  let _ = shapes.test_local_static()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_static_method_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "geometry",
        "lib.lis",
        r#"
pub struct Point {
  pub x: float64,
  pub y: float64,
}

impl Point {
  pub fn new(x: float64, y: float64) -> Point {
    Point { x: x, y: y }
  }

  pub fn translate(self: Point, dx: float64, dy: float64) -> Point {
    Point { x: self.x + dx, y: self.y + dy }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "geometry"

fn main() {
  let p = geometry.Point.new(3.0, 4.0);
  let p2 = p.translate(1.0, 1.0);
  let _ = p2.x
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_alias_method_value() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "geometry",
        "lib.lis",
        r#"
pub struct Point {
  pub x: float64,
  pub y: float64,
}

impl Point {
  pub fn area(self) -> float64 {
    self.x * self.y
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "geometry"

type P = geometry.Point

fn main() {
  let area = P.area
  let _ = area(geometry.Point { x: 2.0, y: 3.0 })
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_enum_alias_static_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "palette",
        "lib.lis",
        r#"
pub enum Color {
  Red,
  Green(int),
}

impl Color {
  pub fn fallback() -> Color {
    Color.Red
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import p "palette"

type C = p.Color

fn main() {
  let _ = C.fallback()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_function_value_result_wrapping() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:strconv"

fn main() {
  let parse = strconv.Atoi
  match parse("42") {
    Ok(n) => fmt.Printf("parsed: %d\n", n),
    Err(e) => {
      let msg = e.Error()
      fmt.Println(msg)
    },
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_cross_package_type_alias_imports() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:os"

fn main() {
  let result = os.Stat("/tmp")
  match result {
    Ok(info) => {
      let size = info.Size()
      fmt.Printf("size: %d\n", size)
    },
    Err(e) => {
      let msg = e.Error()
      fmt.Printf("error: %s\n", msg)
    },
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn assert_type_emits_concrete_type_arg() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "store",
        "store.lis",
        r#"
pub fn get_value(key: string) -> Unknown {
  key
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "store"
import "go:fmt"

fn main() {
  let raw = store.get_value("count")
  match assert_type<int>(raw) {
    Some(n) => fmt.Print(n),
    None => fmt.Print("not an int"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_type_same_name_as_prelude_uses_go_methods() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:sync"

fn main() {
  let mut m = sync.Map{}
  m.Store("key", "value")
  match m.Load("key") {
    Some(v) => fmt.Println(f"got: {v}"),
    None => fmt.Println("not found"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_type_in_function_signature() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "models",
        "mod.lis",
        r#"
pub struct Item {
  pub name: string,
  pub value: int,
}
"#,
    );

    fs.add_file(
        "logic",
        "mod.lis",
        r#"
import "models"

pub fn process(item: models.Item) -> string {
  f"{item.name}: {item.value}"
}

pub fn create_item(name: string, value: int) -> models.Item {
  models.Item { name, value }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "models"
import "logic"

fn main() {
  let item = models.Item { name: "test", value: 42 }
  fmt.Println(logic.process(item))

  let created = logic.create_item("created", 100)
  fmt.Println(f"{created.name}: {created.value}")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_interface_method_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "models",
        "models.lis",
        r#"
pub interface Showable {
  fn show() -> string
}

pub struct Item {
  pub name: string,
}

impl Item {
  pub fn show(self) -> string { self.name }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "models"

fn display(item: models.Item) {
  fmt.Println(item.show())
}

fn main() {}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn same_package_pub_interface_method_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

pub interface Shape {
  fn area() -> int
}

fn total_area(s: Shape) -> int {
  s.area()
}

fn main() {
  fmt.Println("test")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn nested_package_type_qualifier() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "core/types",
        "types.lis",
        r#"
pub struct Item {
  pub name: string,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "core/types"

fn main() {
  let item = types.Item { name: "test" }
  fmt.Println(item.name)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_nested_generic_static_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "container",
        "container.lis",
        r#"
pub struct Box<T> { pub item: T }

impl<T> Box<T> {
  pub fn new(item: T) -> Box<T> { Box { item: item } }
  pub fn get(self) -> T { self.item }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "container"

fn main() {
  let nested = container.Box.new(container.Box.new(99))
  fmt.Println(nested.get().get())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_three_value_return_tuple() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:strings"
import "go:fmt"

fn main() {
  let result = strings.Cut("hello-world", "-")
  fmt.Println(result)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_enum_variant_non_t_payload() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "data",
        "data.lis",
        r#"
pub enum Result2<T> {
  Success(T),
  Failure(string),
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "data"

fn process(ok: bool) -> data.Result2<string> {
  if ok {
    data.Result2.Success("done")
  } else {
    data.Result2.Failure("failed")
  }
}

fn main() {
  fmt.Println(process(true))
  fmt.Println(process(false))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn pub_interface_method_accessible_cross_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types",
        "lib.lis",
        r#"
pub interface Greetable {
  fn greet() -> string
}

pub struct Person {
  pub name: string,
}

impl Person {
  pub fn greet(self) -> string {
    f"Hello, I'm {self.name}"
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "types"

fn greet_anyone(g: types.Greetable) -> string {
  g.greet()
}

fn main() {
  let p = types.Person { name: "Alice" }
  let _ = greet_anyone(p)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn import_alias_local_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "lib.lis",
        r#"
pub fn add(a: int, b: int) -> int {
  a + b
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import u "utils"

fn main() {
  let _ = u.add(1, 2)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multiple_json_attributes_merge() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:encoding/json"

#[json(camel_case)]
#[json(omitempty)]
struct User {
  pub first_name: string,
  pub middle_name: string,
}

fn main() {
  let u = User { first_name: "Alice", middle_name: "" }
  let _ = json.Marshal(u)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bare_error_return_wrapped_as_result() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:encoding/json"

#[json]
pub struct Data {
  pub value: int,
}

fn main() {
  let bytes = "{}" as Slice<uint8>
  let mut d = Data { value: 0 }
  match json.Unmarshal(bytes, &d) {
    Ok(_) => {},
    Err(e) => {},
  }
}
"#,
    );

    let result = compile_check(fs);
    assert!(
        result.errors().is_empty(),
        "Expected no errors, got: {:?}",
        result.errors()
    );
}

#[test]
fn covariant_generics_assignment_rejected() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
interface Describable {
  fn describe() -> string
}

struct Dog { name: string }

impl Dog {
  fn describe(self) -> string { self.name }
}

struct Box<T> {
  value: T,
  label: string,
}

fn main() {
  let dog_box: Box<Dog> = Box { value: Dog { name: "A" }, label: "first" }
  let _: Box<Describable> = dog_box
}
"#,
    );

    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.type_mismatch")),
        "Expected type_mismatch error for covariant generics, got: {:?}",
        result.errors()
    );
}

#[test]
fn nested_subpackage_type_reference() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib/sub",
        "mod.lis",
        r#"
pub struct Item {
  pub name: string,
  pub score: int,
}
"#,
    );

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
import "lib/sub"

pub struct Container {
  pub items: Slice<sub.Item>,
}

pub fn first_item(c: Container) -> sub.Item {
  c.items[0]
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"
import "lib/sub"

fn main() {
  let item = sub.Item { name: "test", score: 42 }
  let c = lib.Container { items: [item] }
  fmt.Println(lib.first_item(c).name)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_return_only_string_vs_int() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
pub enum Validated<T> { Valid(T), Invalid(string) }

pub struct ValidationResult<T> {
  pub value: Validated<T>,
  pub field_name: string,
}

impl<T> ValidationResult<T> {
  pub fn new_invalid(field: string, msg: string) -> ValidationResult<T> {
    ValidationResult { value: Validated.Invalid(msg), field_name: field }
  }
}

pub fn validate_positive(field: string, val: int) -> ValidationResult<int> {
  ValidationResult.new_invalid(field, "must be positive")
}

pub fn validate_non_empty(field: string, val: string) -> ValidationResult<string> {
  ValidationResult.new_invalid(field, "must not be empty")
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

fn main() {
  let r1 = lib.validate_positive("age", -1)
  let r2 = lib.validate_non_empty("name", "")
  fmt.Println(r1.field_name)
  fmt.Println(r2.field_name)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_free_function_turbofish() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
pub enum Result2<T, E> { Ok2(T), Err2(E) }

pub fn ok2<T, E>(value: T) -> Result2<T, E> {
  Result2.Ok2(value)
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

fn main() {
  let r = lib.ok2<int, string>(42)
  match r {
    lib.Result2.Ok2(v) => fmt.Println(v),
    lib.Result2.Err2(e) => fmt.Println(e),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_interface_impl_in_main() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
pub interface Printable {
  fn display() -> string
}

pub fn print_all<T: Printable>(items: Slice<T>) -> string {
  items[0].display()
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

struct Name { value: string }
impl Name {
  fn display(self) -> string { self.value }
}

fn main() {
  let names = [Name { value: "alice" }]
  fmt.Println(lib.print_all(names))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_static_method_turbofish() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
pub struct Box<T> { pub val: T }

impl<T> Box<T> {
  pub fn new(v: T) -> Box<T> { Box { val: v } }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

fn main() {
  let b = lib.Box.new<int>(42)
  fmt.Println(b.val)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn shadowing_prelude_types_is_forbidden() {
    for (type_name, definition) in [
        ("Ref", "pub struct Ref { pub name: string }"),
        ("Map", "pub struct Map { pub items: Slice<int> }"),
        ("Slice", "pub struct Slice { pub data: string }"),
        ("Array", "pub enum Array { A, B }"),
        ("Option", "pub enum Option { Some(int), None }"),
        ("Result", "pub enum Result { Ok(int), Err(string) }"),
    ] {
        let mut fs = MockFileSystem::new();
        fs.add_file("lib", "lib.lis", definition);
        fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "import \"lib\"\nfn main() {}");

        let result = compile_check(fs);
        assert!(
            result
                .errors()
                .iter()
                .any(|e| e.code_str() == Some("infer.prelude_type_shadowed")),
            "Expected prelude shadowing error for `{}`, got: {:?}",
            type_name,
            result.errors()
        );
    }
}

#[test]
fn package_named_after_go_builtin_is_sanitized() {
    let mut fs = MockFileSystem::new();
    fs.add_file("panic", "panic.lis", "pub fn helper() -> int { 0 }");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import user_panic "panic"

fn main() {
  let _ = user_panic.helper()
  panic("boom")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn shadowing_prelude_functions_is_forbidden() {
    for (fn_name, definition) in [
        ("panic", "pub fn panic(x: int) -> int { x }"),
        ("imaginary", "pub fn imaginary(x: int) -> int { x }"),
        (
            "assert_type",
            "pub fn assert_type(x: int) -> Option<int> { Some(x) }",
        ),
        ("complex", "pub fn complex(x: int) -> int { x }"),
        ("real", "pub fn real(x: int) -> int { x }"),
        ("min", "pub fn min(x: int) -> int { x }"),
        ("max", "pub fn max(x: int) -> int { x }"),
    ] {
        let mut fs = MockFileSystem::new();
        fs.add_file("lib", "lib.lis", definition);
        fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "import \"lib\"\nfn main() {}");

        let result = compile_check(fs);
        assert!(
            result
                .errors()
                .iter()
                .any(|e| e.code_str() == Some("infer.prelude_function_shadowed")),
            "Expected prelude shadowing error for `{}`, got: {:?}",
            fn_name,
            result.errors()
        );
    }
}

#[test]
fn import_alias_static_method_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Point { pub x: int, pub y: int }
impl Point {
  pub fn new(x: int, y: int) -> Point { Point { x: x, y: y } }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import L "lib"

fn main() {
  let p = L.Point.new(3, 4)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn nested_package_static_method_call() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "models/user",
        "user.lis",
        r#"
pub struct User {
  pub name: string,
  pub email: string,
}

impl User {
  pub fn new(name: string, email: string) -> User {
    User { name: name, email: email }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "models/user"

fn main() {
  let u = user.User.new("Alice", "alice@test.com")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multiple_bounded_impl_blocks_use_declared_constraints() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

pub interface Printable {
  fn print_val() -> string
}
pub interface Summable {
  fn sum_val() -> int
}

struct Container<T: Printable + Summable> {
  value: T,
  label: string
}

impl<T> Container<T> {
  fn get_label(self) -> string {
    self.label
  }
}

impl<T: Printable> Container<T> {
  fn display(self) -> string {
    f"[{self.label}] {self.value.print_val()}"
  }
}

impl<T: Summable> Container<T> {
  fn total(self) -> int {
    self.value.sum_val()
  }
}

struct Item {
  name: string,
  count: int
}

impl Item {
  fn print_val(self) -> string {
    self.name
  }
  fn sum_val(self) -> int {
    self.count
  }
}

fn main() {
  let c = Container { value: Item { name: "widget", count: 5 }, label: "box" }
  fmt.Println(c.display())
  fmt.Println(f"total: {c.total()}")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bounded_and_unbounded_impl_blocks_share_declared_constraint() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

pub interface Printable {
  fn to_string() -> string
}

struct Box<T: Printable> {
  value: T,
}

impl<T: Printable> Box<T> {
  fn print(self) {
    fmt.Println(self.value.to_string())
  }
}

impl<T> Box<T> {
  fn get(self) -> T {
    self.value
  }
}

struct Name {
  name: string
}

impl Name {
  fn to_string(self) -> string {
    self.name
  }
}

fn main() {
  let b = Box { value: Name { name: "Alice" } }
  b.print()
  fmt.Println(b.get().to_string())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_bounded_impl_tracks_imports() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "ifaces",
        "lib.lis",
        r#"
pub interface Showable {
  fn show() -> string
}
"#,
    );

    fs.add_file(
        "containers",
        "lib.lis",
        r#"
import "ifaces"

pub struct Box<T: ifaces.Showable> {
  pub value: T,
}

impl<T: ifaces.Showable> Box<T> {
  pub fn display(self) -> string {
    f"Box({self.value.show()})"
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "containers"

struct Item {
  name: string
}

impl Item {
  fn show(self) -> string {
    self.name
  }
}

fn main() {
  let b = containers.Box { value: Item { name: "hello" } }
  fmt.Println(b.display())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn nested_generics_with_bounded_impls() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "traits",
        "lib.lis",
        r#"
pub interface Showable {
  fn show() -> string
}
"#,
    );

    fs.add_file(
        "types",
        "lib.lis",
        r#"
import "traits"

pub struct Pair<A: traits.Showable, B: traits.Showable> {
  pub first: A,
  pub second: B,
}

impl<A: traits.Showable, B: traits.Showable> Pair<A, B> {
  pub fn show(self) -> string {
    f"({self.first.show()}, {self.second.show()})"
  }

  pub fn display(self) -> string {
    f"Pair{self.show()}"
  }
}

pub struct Tagged<T: traits.Showable> {
  pub value: T,
  pub label: string,
}

impl<T: traits.Showable> Tagged<T> {
  pub fn show(self) -> string {
    f"[{self.label}] {self.value.show()}"
  }

  pub fn display(self) -> string {
    f"Tagged{self.show()}"
  }
}
"#,
    );

    fs.add_file(
        "ops",
        "lib.lis",
        r#"
import "traits"
import "types"

pub fn describe_tagged_pair<A: traits.Showable, B: traits.Showable>(tp: types.Tagged<types.Pair<A, B>>) -> string {
  f"tagged_pair: {tp.display()}"
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "types"
import "ops"

struct Label {
  text: string,
}

impl Label {
  fn show(self) -> string {
    self.text
  }
}

fn main() {
  let l1 = Label { text: "x" }
  let l2 = Label { text: "y" }
  let inner_pair = types.Pair { first: l1, second: l2 }
  let tagged_pair = types.Tagged { value: inner_pair, label: "coords" }
  fmt.Println(ops.describe_tagged_pair(tagged_pair))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn slice_map_with_different_output_type() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  let nums: Slice<int> = [1, 2, 3]
  let strs = nums.map<string>(|x: int| -> string { f"n={x}" })
  for s in strs {
    fmt.Println(s)
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn interface_with_self_referential_method_covariant_rejected() {
    infer(
        r#"
interface Fluent {
  fn next() -> Fluent
}

struct Counter { n: int }
impl Counter {
  fn next(self) -> Counter { Counter { n: self.n + 1 } }
}

fn test() {
  let _c: Fluent = Counter { n: 0 }
}
"#,
    )
    .assert_infer_code("interface_not_implemented");
}

#[test]
fn generic_interface_embedding_type_substitution() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

pub interface Mapper<T> {
  fn map_val() -> T
}

pub interface Filter {
  fn keep() -> bool
}

pub interface Processor<T> {
  embed Mapper<T>
  embed Filter
}

pub struct Score {
  name: string,
  val: int,
}

impl Score {
  pub fn map_val(self) -> string { self.name }
  pub fn keep(self) -> bool { self.val > 50 }
}

fn process_score(item: Score) -> string {
  if item.keep() { item.map_val() } else { "filtered" }
}

fn main() {
  let s = Score { name: "hello", val: 42 }
  fmt.Println(process_score(s))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn match_on_unknown_type_rejected() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:context"

fn main() {
  let ctx = context.WithValue(context.Background(), "user", "Alice")
  match ctx.Value("user") {
    Some(v) => v,
    None => 0,
  }
}
"#,
    );

    let result = compile_check(fs);

    let has_unknown_error = result
        .errors()
        .iter()
        .any(|e| e.to_string().contains("Unknown"));

    assert!(
        has_unknown_error,
        "Expected cannot_match_on_unknown error, got: {:?}",
        result.errors()
    );
}

#[test]
fn cross_package_interface_method_casing() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "models",
        "mod.lis",
        r#"
pub struct User {
  pub name: string,
}

impl User {
  pub fn describe(self) -> string {
    self.name
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "models"

interface Describable {
  fn describe() -> string
}

fn print_it(item: Describable) {
  let _ = fmt.Println(item.describe())
}

fn main() {
  let u = models.User { name: "Alice" }
  print_it(u)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multi_file_package_sibling_visibility() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "point.lis",
        r#"
struct Point {
  x: float64,
  y: float64,
}

impl Point {
  fn new(x: float64, y: float64) -> Point {
    Point { x: x, y: y }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  let p = Point.new(3.0, 4.0)
  let _ = p.x + p.y
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_mut_param_accepted_with_let_mut() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:sort"

fn main() {
  let mut nums = [3, 1, 2];
  sort.Ints(nums)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_mut_param_rejected_with_immutable_arg() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:sort"

fn main() {
  let nums = [3, 1, 2];
  sort.Ints(nums)
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.immutable")),
        "Expected immutable error, got: {:?}",
        result.errors()
    );
}

#[test]
fn go_derived_mut_param_rejected_with_immutable_arg() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:slices"

fn main() {
  let nums = [3, 1, 2];
  slices.Sort(nums)
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.immutable")),
        "Expected immutable error, got: {:?}",
        result.errors()
    );
}

#[test]
fn go_derived_mut_param_accepted_with_let_mut() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:slices"

fn main() {
  let mut nums = [3, 1, 2];
  slices.Sort(nums)
  let mut items = [1, 1, 2];
  slices.Reverse(items)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

/// `Clone` and `Clip` read their argument, so they stay callable on an
/// immutable binding.
#[test]
fn go_non_mutating_slices_helpers_accept_immutable_arg() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:slices"

fn main() {
  let nums = [3, 1, 2];
  let copied = slices.Clone(nums)
  let clipped = slices.Clip(nums)
  fmt.Println(copied, clipped)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_mut_param_selective_only_dst() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:encoding/hex"

fn main() {
  let mut dst: mut Slice<uint8> = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
  let src: Slice<uint8> = [0xDE, 0xAD];
  let _ = hex.Encode(dst, src)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_mut_param_not_bypassed_via_higher_order() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:sort"

fn apply(f: fn(Slice<int>), items: Slice<int>) {
  f(items)
}

fn main() {
  let items = [3, 1, 2]
  apply(sort.Ints, items)
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.needs_writable")),
        "Expected needs_writable error, got: {:?}",
        result.errors()
    );
}

#[test]
fn go_value_receiver_satisfies_interface_by_value() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:sort"

fn sort_it(i: sort.Interface) {
  sort.Sort(i)
}

fn main() {
  let s = sort.IntSlice([3, 1, 2])
  sort_it(s)
  fmt.Println(s)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_pointer_receiver_still_needs_ref_for_interface() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:bytes"
import "go:io"

fn write_to(w: io.Writer) {
  let _ = w
}

fn main() {
  let b = bytes.Buffer {}
  write_to(b)
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.interface_not_implemented")),
        "Expected interface_not_implemented error, got: {:?}",
        result.errors()
    );
}

#[test]
fn go_promoted_value_receiver_satisfies_interface_by_value() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:sort"

struct Ranking {
  embed sort.IntSlice,
}

fn sort_it(i: sort.Interface) {
  sort.Sort(i)
}

fn main() {
  let r = Ranking { IntSlice: sort.IntSlice([3, 1, 2]) }
  sort_it(r)
  fmt.Println(r.IntSlice)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_promoted_pointer_receiver_still_needs_ref_for_interface() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:bytes"
import "go:io"

struct Sink {
  embed bytes.Buffer,
}

fn write_to(w: io.Writer) {
  let _ = w
}

fn main() {
  let s = Sink { Buffer: bytes.Buffer {} }
  write_to(s)
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.interface_not_implemented")),
        "Expected interface_not_implemented error, got: {:?}",
        result.errors()
    );
}

#[test]
fn value_method_set_hint_rejected_outside_go_typedefs() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Counter { pub n: int }

impl Counter {
  #[go(value_method_set)]
  fn bump(self: Ref<Counter>) { self.n += 1 }
}

interface Bumper {
  fn bump()
}

fn use_it(b: Bumper) { b.bump() }

fn main() {
  let mut c = Counter { n: 0 }
  use_it(c)
}
"#,
    );
    let result = compile_check(fs);
    let codes: Vec<_> = result
        .errors()
        .iter()
        .filter_map(|e| e.code_str())
        .collect();
    assert!(
        codes.contains(&"attribute.go_hint_outside_typedef")
            && codes.contains(&"infer.interface_not_implemented"),
        "Expected the hint and the interface to be rejected, got: {codes:?}"
    );
}

#[test]
fn go_delegated_receiver_mutation_rejected_with_immutable_binding() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:sort"

fn main() {
  let s = sort.IntSlice([3, 1, 2])
  s.Sort()
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        result
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.immutable")),
        "Expected immutable error, got: {:?}",
        result.errors()
    );
}

#[test]
fn go_delegated_receiver_mutation_accepted_with_let_mut() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:sort"

fn main() {
  let mut s = sort.IntSlice([3, 1, 2])
  s.Sort()
  fmt.Println(s)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn unused_method_with_go_import_is_emitted() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "go:strings"

struct Name {
  first: string,
  last: string,
}

impl Name {
  fn full(self) -> string {
    strings.Join([self.first, self.last], " ")
  }
}

fn main() {
  let n = Name { first: "A", last: "B" }
  let _ = fmt.Println(n.first)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn const_naming_a_function_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn helper() -> int {
  1
}

const F = helper

fn main() {}
"#,
    );
    let result = compile_check(fs);
    assert!(
        has_code(result.errors(), "infer.const_requires_simple_expression"),
        "expected a function `const` to be rejected: {:?}",
        result.errors()
    );
}

#[test]
fn consts_used_from_another_module_are_emitted() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "limits",
        "limits.lis",
        r#"
const STEP = 2

pub const MAX = 10

pub fn next(n: int) -> int {
  n + STEP
}
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "limits"

fn main() {
  fmt.Println(limits.next(limits.MAX))
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn package_alias_used_in_type_references() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "models/user",
        "user.lis",
        r#"
pub struct User {
  pub name: string,
}

pub fn new(name: string) -> User {
  User { name: name }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import u "models/user"

fn main() {
  let alice = u.new("Alice")
  let users: Slice<u.User> = [alice]
  fmt.Println(users)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multipackage_nested_path_enum_construction() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types/events",
        "mod.lis",
        r#"
pub enum Event {
  Click { x: int, y: int },
  Reset,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "types/events"

fn main() {
  let reset: events.Event = events.Event.Reset
  fmt.Println(reset)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_ufcs_uses_import_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "box.lis",
        r#"
pub struct Box<T> { pub value: T }

impl<T> Box<T> {
  pub fn map<U>(self, f: fn(T) -> U) -> Box<U> {
    Box { value: f(self.value) }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import L "lib"
import "go:fmt"

fn main() {
  let b = L.Box { value: 1 }
  let c = b.map(|x| x + 1)
  fmt.Println(c.value)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_enum_construction_uses_import_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "colors.lis",
        r#"
pub enum Color {
  Red,
  Blue,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import L "lib"

fn main() {
  let c = L.Color.Red
  fmt.Println(c)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn qualified_enum_variant_before_call_needs_no_temp() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "access.lis",
        r#"
pub enum Access {
  Read,
  Write,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

enum Level {
  Low,
  High,
}

struct Command {
  access: lib.Access,
  level: Level,
  name: string,
}

fn label() -> string {
  "status"
}

fn main() {
  let c = Command { access: lib.Access.Read, level: Level.Low, name: label() }
  fmt.Println(c)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_struct_nullable_field_raw_temp_var_no_collision() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:runtime/debug"
import "go:fmt"

fn main() {
  let mod_ = debug.Module {
    Path: "example.com/mod",
    Version: "v1.0.0",
    Sum: "",
    Replace: None,
  }
  let r = mod_.Replace
  let raw_1 = 3
  fmt.Println(r)
  fmt.Println(raw_1)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_option_unwrap_temp_var_no_collision() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:net/http"
import "go:strings"
import "go:fmt"

fn main() {
  let mut body = strings.NewReader("hello")
  let req = http.NewRequest("POST", "https://example.com", Some(body))
  let unwrap_2 = 7
  let _ = unwrap_2
  fmt.Println(req)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn adapted_numeric_literal_through_generic_constructor_compiles() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  let xs: Slice<Option<int32>> = [Some(1), None, Some(3)]
  let mut counts: mut Map<int32, string> = Map.new()
  counts[7] = "seven"
  fmt.Println(xs, counts[7])
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn adapted_numeric_literal_in_tuple_slot_compiles() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  let runes: Slice<(int, int)> = [('A', 2)]
  let wide: Slice<(float64, int)> = [(90071992547409, 1)]
  let narrow: Slice<(uint8, int)> = [(200, 1)]
  let single: Slice<(float32, int)> = [(1.5, 1)]
  fmt.Println(runes, wide, narrow, single)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_function_value_instantiated() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub fn id<T>(x: T) -> T {
  x
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let f = lib.id
  let result = f(42)
  let _ = result
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_static_method_value_instantiated() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Box<T> {
  pub value: T,
}

impl<T> Box<T> {
  pub fn new(x: T) -> Box<T> {
    Box { value: x }
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let f = lib.Box.new
  let b = f(42)
  let _ = b.value
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_instance_method_value() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Point {
  pub x: int,
  pub y: int,
}

impl Point {
  pub fn sum(self) -> int {
    self.x + self.y
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let p = lib.Point { x: 1, y: 2 }
  let g = lib.Point.sum
  let val = g(p)
  let _ = val
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_pointer_receiver_method_value() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Counter {
  pub count: int,
}

impl Counter {
  pub fn increment(self: mut Ref<Counter>) {
    self.count = self.count + 1
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let mut c = lib.Counter { count: 0 }
  let f = lib.Counter.increment
  f(&c)
  let _ = c.count
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_generic_instance_method_value() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Box<T> {
  pub value: T,
}

impl<T> Box<T> {
  pub fn get(self) -> T {
    self.value
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let b = lib.Box { value: 42 }
  let f = lib.Box.get
  let val = f(b)
  let _ = val
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_instance_method_value_as_callback() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub struct Point {
  pub x: int,
  pub y: int,
}

impl Point {
  pub fn sum(self) -> int {
    self.x + self.y
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn apply(p: lib.Point, f: fn(lib.Point) -> int) -> int {
  f(p)
}

fn main() {
  let p = lib.Point { x: 3, y: 4 }
  let result = apply(p, lib.Point.sum)
  let _ = result
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn package_name_go_keyword() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "type",
        "mod.lis",
        r#"
pub fn foo() -> int { 1 }
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import t "type"

fn main() {
  let _ = t.foo()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn package_name_go_builtin() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "print",
        "mod.lis",
        r#"
pub fn hello() -> string { "hello" }
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "print"

fn main() {
  let _ = print.hello()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn package_name_non_identifier_chars() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "foo-bar",
        "mod.lis",
        r#"
pub fn id(x: int) -> int { x }
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import fb "foo-bar"

fn main() {
  let _ = fb.id(1)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_return_only_type_args_via_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub fn make<T>() -> T {
  panic("nope")
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import L "lib"

fn main() {
  let x: int = L.make()
  let _ = x
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn local_alias_cross_package_enum_struct_variant_tag() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub enum Event {
  Click { x: int },
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

type Alias = lib.Event

fn click() -> Alias {
  Alias.Click { x: 1 }
}

fn main() {
  let _ = click()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn enum_type_alias_with_import_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub enum Event {
  Click { x: int },
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import L "lib"

type Alias = L.Event

fn click() -> Alias {
  Alias.Click { x: 1 }
}

fn main() {
  let _ = click()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn impl_bounds_with_package_alias_import_path() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "ifaces",
        "ifaces.lis",
        r#"
pub interface Printable {
  fn print() -> string
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import I "ifaces"

struct Box<T: I.Printable> { value: T }

impl<T: I.Printable> Box<T> {
  fn show(self) -> string {
    self.value.print()
  }
}

struct Name { name: string }

impl Name {
  fn print(self) -> string { self.name }
}

fn main() {
  let b = Box { value: Name { name: "hello" } }
  let _ = b.show()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_type_alias_remote_static_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
pub struct Box { pub x: int }

impl Box {
  pub fn new(x: int) -> Box { Box { x: x } }
}

pub type Alias = Box
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let b = lib.Alias.new(1)
  let _ = b.x
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn local_alias_of_foreign_type_static_method() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "shapes",
        "mod.lis",
        r#"
pub struct Point { pub x: int }

impl Point {
  pub fn new(x: int) -> Point { Point { x } }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import s "shapes"

type P = s.Point

fn main() {
  let a = P.new(1)
  let f = P.new
  let _ = a.x + f(2).x
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_type_alias_native_type_import_dropped() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "mod.lis",
        r#"
pub type Alias = Slice<int>
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"

fn main() {
  let s: lib.Alias = [1]
  let _ = s[0]
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn omitted_none_field_does_not_import_its_type_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "out",
        "out.lis",
        r#"
pub struct Out {
  pub n: int,
}
"#,
    );

    fs.add_file(
        "pb",
        "errors.lis",
        r#"
import "go:net/http"
import "out"

pub struct E {
  pub said: Option<out.Out>,
  pub held: Option<Ref<out.Out>>,
  pub client: Option<Ref<http.Client>>,
}
"#,
    );

    fs.add_file(
        "pb",
        "client.lis",
        r#"
pub fn make() -> E {
  E { said: None, held: None, client: None }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "pb"

fn main() {
  fmt.Println(pb.make())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn omitted_autofill_field_does_not_import_its_type_package() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "foreign",
        "foreign.lis",
        r#"
pub struct Item { pub name: string }
pub struct Indexed { pub entries: mut Map<string, int> }
"#,
    );

    fs.add_file(
        "model",
        "model.lis",
        r#"
import "foreign"

pub struct Context {
  pub title: string,
  pub item: foreign.Item,
  pub optional: Option<foreign.Item>,
}

pub struct Retained {
  pub nested: mut foreign.Indexed,
  pub direct: mut Map<string, foreign.Item>,
}
"#,
    );

    fs.add_file(
        "consumer",
        "consumer.lis",
        r#"
import "model"

pub fn make() -> model.Context {
  model.Context { title: "example", .. }
}
"#,
    );

    fs.add_file(
        "retained",
        "retained.lis",
        r#"
import "model"

pub fn make() -> mut model.Retained {
  model.Retained { .. }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "consumer"
import "retained"

fn main() {
  fmt.Println(consumer.make(), retained.make())
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn script_check_ignores_sibling_files() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  let n = 42
  let _ = n
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "other.lis",
        r#"
struct Point { x: int, y: int }

fn main() {
  let p = Point { x: 1, y: 2 }
  let _ = p
}
"#,
    );

    let result = compile_check_script(fs);
    assert!(
        result.errors().is_empty(),
        "Expected no errors in script check, got: {:?}",
        result.errors()
    );
}

#[test]
fn self_import_cycle_with_match_reports_cycle_error() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "mod",
        "mod.lis",
        r#"
import "mod"

enum Enum {
  Variant,
}

fn foo(e: Enum) {
  match e {
    Enum.Variant => {},
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "mod"
"#,
    );

    let result = compile_check(fs);

    let has_cycle_error = result
        .errors()
        .iter()
        .any(|e| e.to_string().contains("Import cycle"));

    assert!(
        has_cycle_error,
        "Expected import cycle error, got: {:?}",
        result.errors()
    );
}

#[test]
fn cross_package_type_alias_as_qualifier() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "types",
        "types.lis",
        r#"
pub enum Color {
  Red,
  Green,
  Blue,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "types"

type C = types.Color

fn main() {
  let x = C.Red
  match x {
    C.Red => {},
    C.Green => {},
    C.Blue => {},
  }
}
"#,
    );

    let result = compile_check(fs);
    assert!(
        result.errors().is_empty(),
        "Expected no errors, got: {:?}",
        result.errors()
    );
}

#[test]
fn impl_block_in_separate_file_from_struct() {
    let mut fs = MockFileSystem::new();

    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn main() {}");
    fs.add_file(ENTRY_PACKAGE_ID, "a.lis", "pub struct Foo {}");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "z.lis",
        r#"
impl Foo {
  pub fn method(self) {}
}

pub fn bazzle(f: Foo) {
  f.method()
}
"#,
    );

    let result = compile_check(fs);
    assert!(
        result.errors().is_empty(),
        "Expected no errors, got: {:?}",
        result.errors()
    );
}

#[test]
fn relative_import_path_is_rejected() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import "./sub"

fn main() {}
"#,
    );
    fs.add_file("./sub", "lib.lis", "pub struct Foo {}\n");

    let result = compile_check(fs);
    assert_eq!(result.errors().len(), 1);
    assert_eq!(
        result.errors()[0].code_str(),
        Some("resolve.invalid_package_path")
    );
    let rendered = result.errors()[0].plain_help().unwrap_or_default();
    assert!(
        rendered.contains("Relative-path syntax"),
        "expected relative-path help, got: {}",
        rendered
    );
}

#[test]
fn declared_go_dep_without_prefix_suggests_go_prefix() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import "github.com/gin-gonic/gin"

fn main() {}
"#,
    );

    let result = compile_check_with_locator(
        fs,
        locator_with_go_dep("github.com/gin-gonic/gin", "v1.12.0"),
    );
    assert_eq!(result.errors().len(), 1);
    assert_eq!(
        result.errors()[0].code_str(),
        Some("resolve.missing_go_prefix")
    );
    assert_eq!(result.errors()[0].plain_message(), "Missing `go:` prefix");
    let rendered = result.errors()[0].plain_help().unwrap_or_default();
    assert!(
        rendered.contains("import \"go:github.com/gin-gonic/gin\""),
        "expected suggestion in help, got: {}",
        rendered
    );
}

#[test]
fn declared_go_dep_subpackage_without_prefix_suggests_go_prefix() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import "github.com/gin-gonic/gin/render"

fn main() {}
"#,
    );

    let result = compile_check_with_locator(
        fs,
        locator_with_go_dep("github.com/gin-gonic/gin", "v1.12.0"),
    );
    assert_eq!(result.errors().len(), 1);
    assert_eq!(
        result.errors()[0].code_str(),
        Some("resolve.missing_go_prefix")
    );
    let rendered = result.errors()[0].plain_help().unwrap_or_default();
    assert!(
        rendered.contains("import \"go:github.com/gin-gonic/gin/render\""),
        "expected suggestion in help, got: {}",
        rendered
    );
}

#[test]
fn declared_go_dep_blank_without_prefix_preserves_blank_in_suggestion() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import _ "github.com/gin-gonic/gin"

fn main() {}
"#,
    );

    let result = compile_check_with_locator(
        fs,
        locator_with_go_dep("github.com/gin-gonic/gin", "v1.12.0"),
    );
    assert_eq!(result.errors().len(), 1);
    assert_eq!(
        result.errors()[0].code_str(),
        Some("resolve.missing_go_prefix")
    );
    let rendered = result.errors()[0].plain_help().unwrap_or_default();
    assert!(
        rendered.contains("import _ \"go:github.com/gin-gonic/gin\""),
        "expected blank-preserving suggestion in help, got: {}",
        rendered
    );
}

#[test]
fn blank_import_of_project_package_emits_single_diagnostic() {
    let mut fs = MockFileSystem::new();
    fs.add_file("utils", "lib.lis", "pub fn helper() -> int { 42 }\n");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import _ "utils"

fn main() {}
"#,
    );

    let result = compile_check(fs);
    let blank_errors: Vec<_> = result
        .errors()
        .iter()
        .filter(|e| e.code_str() == Some("resolve.blank_import_non_go"))
        .collect();
    assert_eq!(
        blank_errors.len(),
        1,
        "expected single blank_import_non_go diagnostic, got: {:?}",
        result.errors()
    );
}

#[test]
fn undeclared_go_shaped_blank_import_preserves_blank_in_suggestion() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import _ "github.com/some/other"

fn main() {}
"#,
    );

    let result = compile_check_with_locator(
        fs,
        locator_with_go_dep("github.com/gin-gonic/gin", "v1.12.0"),
    );
    let codes: Vec<_> = result.errors().iter().map(|e| e.code_str()).collect();
    assert_eq!(
        codes,
        vec![Some("resolve.invalid_package_path")],
        "expected only invalid_package_path, got: {:?}",
        codes
    );
    let rendered = result.errors()[0].plain_help().unwrap_or_default();
    assert!(
        rendered.contains("import _ \"go:github.com/some/other\""),
        "expected blank-preserving suggestion, got: {}",
        rendered
    );
}

#[test]
fn undeclared_dotted_path_keeps_generic_diagnostic() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"import "github.com/some/other"

fn main() {}
"#,
    );

    let result = compile_check_with_locator(
        fs,
        locator_with_go_dep("github.com/gin-gonic/gin", "v1.12.0"),
    );
    assert_eq!(result.errors().len(), 1);
    assert_eq!(
        result.errors()[0].code_str(),
        Some("resolve.invalid_package_path")
    );
    let rendered = result.errors()[0].plain_help().unwrap_or_default();
    assert!(
        rendered.contains("import \"go:github.com/some/other\""),
        "expected go: import suggestion, got: {}",
        rendered
    );
    assert!(
        rendered.contains("lis add some/other"),
        "expected lis add suggestion, got: {}",
        rendered
    );
}

#[test]
fn multi_file_package_bootstrap_imports() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "foo",
        "foo.lis",
        r#"
pub struct Foo {
  pub value: int
}

impl Foo {
  pub fn new(v: int) -> Foo { Foo { value: v } }
}
"#,
    );

    fs.add_file(
        "bar",
        "bar.lis",
        r#"
pub struct Bar {
  pub name: string
}
"#,
    );

    fs.add_file(
        "gizmo",
        "gizmo.lis",
        r#"
pub struct Widget {
  pub name: string
}
"#,
    );

    fs.add_file(
        "types",
        "enums.lis",
        r#"
import "foo"
import "bar"
import g "gizmo"

pub enum MyEnum {
  Single(foo.Foo),
  Multi(foo.Foo, bar.Bar),
  ContainerSlice(Slice<foo.Foo>),
  Aliased(g.Widget),
}
"#,
    );

    fs.add_file(
        "types",
        "helpers.lis",
        r#"
import "foo"

pub fn make_something() -> foo.Foo {
  foo.Foo.new(99)
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "foo"
import "types"
import "go:fmt"

fn main() {
  let f = foo.Foo.new(42)
  let _ = types.MyEnum.Single(f)
  fmt.Println("OK")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn multi_file_package_bootstrap_imports_stdlib() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "foo",
        "foo.lis",
        r#"
pub struct Foo {
  pub value: int
}

impl Foo {
  pub fn new(v: int) -> Foo { Foo { value: v } }
}
"#,
    );

    fs.add_file(
        "types",
        "enums.lis",
        r#"
import "foo"

pub enum MyEnum {
  Maybe(Option<foo.Foo>),
}
"#,
    );

    fs.add_file(
        "types",
        "helpers.lis",
        r#"
pub fn ping() -> int { 1 }
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "foo"
import "types"
import "go:fmt"

fn main() {
  let f = foo.Foo.new(42)
  let _ = types.MyEnum.Maybe(Option.Some(f))
  fmt.Println("OK")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn generated_dependencies_stay_with_owning_file() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "foo",
        "foo.lis",
        r#"
pub struct Foo {
  pub value: int
}
"#,
    );

    fs.add_file(
        "types",
        "a_helpers.lis",
        r#"
pub fn ping() -> int { 1 }
"#,
    );

    fs.add_file(
        "types",
        "z_enum.lis",
        r#"
import f "foo"

pub enum MyEnum {
  Empty,
  Value(f.Foo),
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "types"

fn main() {
  let _ = types.MyEnum.Empty
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_file_named_bootstrap_does_not_collide() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  let _ = A.A
}

enum A {
  A,
}
"#,
    );

    fs.add_file(ENTRY_PACKAGE_ID, "bootstrap.lis", "");

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_exported_impl_method_kept_when_only_reached_via_fmt_stringer() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  let a = A { a: "text" }
  fmt.Println(a)
}

struct A { a: string }

impl A {
  fn String(self) -> string {
    self.a + "asdf"
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_exported_impl_method_kept_when_only_reached_via_go_stringer() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  let a = A { a: "text" }
  fmt.Printf("%#v\n", a)
}

struct A { a: string }

impl A {
  fn GoString(self) -> string {
    self.a + "asdf"
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_exported_impl_method_kept_when_only_reached_via_error_interface() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  let e = MyErr { msg: "boom" }
  fmt.Println(e)
}

struct MyErr { msg: string }

impl MyErr {
  fn Error(self) -> string {
    "ERR: " + self.msg
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn go_exported_impl_method_kept_even_when_never_called() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct Widget { name: string }

impl Widget {
  fn MarshalJSON(self) -> string {
    "{\"name\":\"" + self.name + "\"}"
  }
}

fn main() {
  let _ = Widget { name: "x" }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lisette_cased_stringer_method_promotes_to_go_exported() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

struct A { a: string }

impl A {
  fn string(self) -> string {
    "lis_" + self.a
  }
}

fn main() {
  let a = A { a: "x" }
  fmt.Println(a)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lisette_cased_error_method_promotes_to_go_exported() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

struct MyErr { msg: string }

impl MyErr {
  fn error(self) -> string {
    "ERR: " + self.msg
  }
}

fn main() {
  let e = MyErr { msg: "boom" }
  fmt.Println(e)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lisette_cased_go_stringer_method_promotes_to_go_exported() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

struct A { a: string }

impl A {
  fn goString(self) -> string {
    "dbg_" + self.a
  }
}

fn main() {
  let a = A { a: "x" }
  fmt.Printf("%#v\n", a)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_marshal_json_lowers_to_go_abi_shape() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:encoding/json"
import "go:fmt"

struct Widget { id: int }

impl Widget {
  fn MarshalJSON(self) -> Result<Slice<uint8>, error> {
    Ok("\"custom\"" as Slice<uint8>)
  }
}

fn main() {
  let w = Widget { id: 7 }
  match json.Marshal(w) {
    Ok(b) => fmt.Println(b as string),
    Err(e) => fmt.Println(e),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_close_lowers_to_bare_error() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct Resource {}

impl Resource {
  fn Close(self) -> Result<(), error> {
    Ok(())
  }
}

fn main() {
  let r = Resource {}
  let _ = r.Close()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn non_error_err_slot_stays_tagged() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct MyError { msg: string }

fn parse(s: string) -> Result<int, MyError> {
  if s == "ok" {
    Ok(1)
  } else {
    Err(MyError { msg: "bad" })
  }
}

fn main() {
  match parse("ok") {
    Ok(_) => {},
    Err(_) => {},
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn nested_result_inner_stays_tagged() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn outer() -> Result<Result<int, error>, error> {
  Ok(Ok(1))
}

fn main() {
  let _ = outer()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

/// Regression: a function whose return type is a type alias of
/// `Result<T, error>` must lower to the Go `(T, error)` ABI shape, not
/// crash on `ok_type()` against the unresolved alias.
#[test]
fn aliased_result_return_lowers() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
type R = Result<int, error>

fn parse() -> R {
  Ok(1)
}

fn main() {
  let _ = parse()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

/// Regression: a `Result<T, E>` whose err slot is a type alias of `error`
/// (`type MyErr = error`) must lower the same as a literal `Result<T, error>`.
#[test]
fn aliased_error_err_slot_lowers() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
type MyErr = error

fn parse() -> Result<int, MyErr> {
  Ok(1)
}

fn main() {
  let _ = parse()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lowered_result_fn_arg_adapts_to_tagged_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub fn resolve<T, R, E>(a: T, f: fn(T) -> Result<R, E>) -> Result<R, E> {
  f(a)
}

fn main() {
  let _ = resolve(42, resultant)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lowered_pointer_err_fn_arg_adapts_to_tagged_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:strconv"

pub fn parser(arg: int) -> Result<int, Ref<strconv.NumError>> {
  Ok(arg)
}

pub fn resolve<T, R, E>(a: T, f: fn(T) -> Result<R, E>) -> Result<R, E> {
  f(a)
}

fn main() {
  let _ = resolve(0, parser)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lowered_result_lambda_arg_adapts_to_tagged_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resolve<T, R, E>(a: T, f: fn(T) -> Result<R, E>) -> Result<R, E> {
  f(a)
}

fn main() {
  let _ = resolve(42, |x| -> Result<int, Face> { Ok(x) })
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lowered_partial_fn_arg_adapts_to_tagged_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn fallible(arg: int) -> Partial<int, Face> {
  Partial.Ok(arg)
}

pub fn resolve<T, R, E>(a: T, f: fn(T) -> Partial<R, E>) -> Partial<R, E> {
  f(a)
}

fn main() {
  let _ = resolve(42, fallible)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lowered_result_fn_arg_adapts_through_variadic_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub fn resolve<R, E>(default: R, _fs: VarArgs<fn(int) -> Result<R, E>>) -> Result<R, E> {
  Ok(default)
}

fn main() {
  let _ = resolve(0, resultant)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn spread_slice_into_variadic_generic_param_adapts_each_element() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub fn resolve<R, E>(default: R, _fs: VarArgs<fn(int) -> Result<R, E>>) -> Result<R, E> {
  Ok(default)
}

fn main() {
  let fns = [resultant]
  let _ = resolve<int, Face>(0, fns...)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn nullable_option_fn_arg_adapts_to_comma_ok_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn lookup(_arg: int) -> Option<Face> {
  None
}

pub fn resolve<T, R>(a: T, f: fn(T) -> Option<R>) -> Option<R> {
  f(a)
}

fn main() {
  let _ = resolve(0, lookup)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bound_result_from_generic_callee_keeps_tagged_return() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub fn resolve<T, R, E>(a: T, f: fn(T) -> Result<R, E>) -> Result<R, E> {
  f(a)
}

fn main() {
  let rez = resolve(42, resultant)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bound_option_from_generic_callee_keeps_tagged_return() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn lookup(_arg: int) -> Option<Face> {
  None
}

pub fn resolve<T, R>(a: T, f: fn(T) -> Option<R>) -> Option<R> {
  f(a)
}

fn main() {
  let rez = resolve(0, lookup)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_result_fn_arg_adapts_to_tagged_generic_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "resolver",
        "resolver.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub fn resolve<T, R, E>(a: T, f: fn(T) -> Result<R, E>) -> Result<R, E> {
  f(a)
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "resolver"

fn main() {
  let rez = resolver.resolve(42, resolver.resultant)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bound_result_from_generic_method_keeps_tagged_return() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub struct Holder { pub n: int }

impl Holder {
  pub fn resolve<R, E>(self, f: fn(int) -> Result<R, E>) -> Result<R, E> {
    f(self.n)
  }
}

fn main() {
  let rez = Holder { n: 4 }.resolve(resultant)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bound_partial_from_generic_method_keeps_tagged_return() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn fallible(arg: int) -> Partial<int, Face> {
  Partial.Ok(arg)
}

pub struct Holder<T> { pub val: T }

impl<T> Holder<T> {
  pub fn resolve<R, E>(self, f: fn(T) -> Partial<R, E>) -> Partial<R, E> {
    f(self.val)
  }
}

fn main() {
  let rez = Holder { val: 4 }.resolve(fallible)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn option_fn_arg_adapts_to_comma_ok_generic_method_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn lookup(_arg: int) -> Option<Face> {
  None
}

pub struct Holder { pub n: int }

impl Holder {
  pub fn resolve<R>(self, f: fn(int) -> Option<R>) -> Option<R> {
    f(self.n)
  }
}

fn main() {
  let rez = Holder { n: 4 }.resolve(lookup)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn comma_ok_fn_arg_emits_lowered_for_generic_method_param() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Holder { pub n: int }

impl Holder {
  pub fn resolve<R>(self, f: fn(int) -> Option<R>) -> Option<R> {
    f(self.n)
  }
}

fn main() {
  let rez = Holder { n: 5 }.resolve(|x| -> Option<int> { Some(x) })
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn spread_slice_into_variadic_generic_method_param_adapts_each_element() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Face {}

pub fn resultant(arg: int) -> Result<int, Face> {
  Ok(arg)
}

pub struct Holder {}

impl Holder {
  pub fn resolve<R, E>(self, default: R, _fs: VarArgs<fn(int) -> Result<R, E>>) -> Result<R, E> {
    Ok(default)
  }
}

fn main() {
  let fns = [resultant]
  let rez = Holder {}.resolve<int, Face>(0, fns...)
  let _ = rez
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn fused_match_arm_bindings_dont_leak() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn parse() -> Result<int, error> { Ok(1) }

fn main() {
  let x = 100
  fmt.Println(x)
  let x = 200
  match parse() {
    Ok(x) => fmt.Println(x),
    Err(_) => fmt.Println("err"),
  }
  fmt.Println(x)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_text_marshaler_skips_adapter() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:encoding"

struct Widget { id: int }

impl Widget {
  fn MarshalText(self) -> Result<Slice<byte>, error> {
    Ok("custom" as Slice<byte>)
  }
}

fn marshaler() -> encoding.TextMarshaler {
  Widget { id: 7 }
}

fn main() {
  let _ = marshaler()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn tuple_with_nilable_option_slot_lowers_recursively() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
type Cmd = fn() -> int

fn produce() -> (int, Option<Cmd>) {
  (42, Some(|| 7))
}

fn consume() -> int {
  let (n, c) = produce()
  match c {
    Some(f) => n + f(),
    None => n,
  }
}

fn main() {
  let _ = consume()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_alias_to_function_is_nilable_in_option_return() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

type Callback = fn() -> int

fn maybe_get() -> Option<Callback> {
  Some(|| 42)
}

fn run(cb: Option<Callback>) -> int {
  match cb {
    Some(f) => f(),
    None => -1,
  }
}

fn main() {
  let cb = maybe_get()
  fmt.Println(run(cb))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_function_alias_is_identical_to_its_function_type_inside_containers() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

type Handler = fn(int) -> string

fn count_fns(fs: Slice<fn(int) -> string>) -> int { fs.length() }

fn count_handlers(hs: Slice<Handler>) -> int { hs.length() }

fn lookup(routes: Map<string, fn(int) -> string>) -> int { routes.length() }

fn main() {
  let h: Handler = |n| f"{n}"
  let hs: Slice<Handler> = [h]
  let fs: Slice<fn(int) -> string> = [h]
  let mut routes = Map.new<string, Handler>()
  routes["a"] = h
  fmt.Println(count_fns(hs), count_handlers(fs), lookup(routes))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_read_lowers_partial_to_io_reader() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:io"

struct Reader {}

impl Reader {
  fn Read(self, _buf: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Both(0, io.EOF)
  }
}

fn use_reader(r: io.Reader) -> int {
  let _ = r
  0
}

fn main() {
  let r = Reader {}
  let _ = use_reader(r as io.Reader)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn non_go_err_result_keeps_tagged_form() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct LoadError { msg: string }

struct Loader {}

impl Loader {
  fn Load(self, _key: string) -> Result<int, LoadError> {
    Ok(0)
  }
}

fn run(l: Loader) -> int {
  match l.Load("k") {
    Ok(n) => n,
    Err(_) => -1,
  }
}

fn main() {
  let l = Loader {}
  let _ = run(l)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn struct_satisfies_inherited_methods_via_lowering() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:io"

struct Dev {}

impl Dev {
  fn Read(self, _p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
  fn Write(self, _p: Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

fn use_rw(_rw: io.ReadWriter) -> int {
  0
}

fn main() {
  let d = Dev {}
  let _ = use_rw(d as io.ReadWriter)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn non_tail_tuple_branch_widens_temp_to_match_assignment() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:io"

struct Reader1 {}
struct Reader2 {}

impl Reader1 {
  fn Read(self, _p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(0)
  }
}

impl Reader2 {
  fn Read(self, _p: mut Slice<uint8>) -> Partial<int, error> {
    Partial.Ok(1)
  }
}

fn pick(flag: bool) -> (io.Reader, int) {
  let result = match flag {
    true => (Reader1 {}, 1),
    false => (Reader2 {}, 2),
  }
  result
}

fn main() {
  let _ = pick(true)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn comma_ok_hint_on_iface_method_synthesizes_adapter_bridge() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:crypto/tls"

struct MyCache {}

impl MyCache {
  fn Get(self, _key: string) -> Option<mut Ref<tls.ClientSessionState>> {
    None
  }
  fn Put(self, _key: string, _cs: Ref<tls.ClientSessionState>) {}
}

fn use_cache(_c: tls.ClientSessionCache) {}

fn main() {
  let c = MyCache {}
  use_cache(c as tls.ClientSessionCache)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn adapter_declarations_drain_to_the_file_that_synthesizes_them() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "types.lis",
        r#"
struct Entry { value: int }

interface Cache {
  #[go(comma_ok)]
  fn get() -> Option<Ref<Entry>>
}

fn consume(_cache: Cache) {}

struct First {}

impl First {
  fn get(self) -> Option<Ref<Entry>> { None }
}

struct Second {}

impl Second {
  fn get(self) -> Option<Ref<Entry>> { None }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "first.lis",
        r#"
fn adapt_first() {
  consume(First {} as Cache)
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  adapt_first()
  consume(Second {} as Cache)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn adapter_reuse_across_files_keeps_one_declaration_with_its_imports() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "types.lis",
        r#"
struct Entry { value: int }
interface Cache {
  #[go(comma_ok)]
  fn get() -> Option<Ref<Entry>>
}
struct Store {}
impl Store {
  fn get(self) -> Option<Ref<Entry>> { None }
}
fn consume(cache: Cache) -> bool { cache.get().is_none() }
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "first.lis",
        r#"
fn first() -> bool { consume(Store {} as Cache) }
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  if !first() { panic("first adaptation failed") }
  if !consume(Store {} as Cache) { panic("reused adaptation failed") }
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn inherited_comma_ok_hint_propagates_to_child_iface_cast() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct Entry { name: string }

pub interface BaseCache {
  #[go(comma_ok)]
  fn Get(key: string) -> Option<Ref<Entry>>
}

pub interface ExtendedCache {
  embed BaseCache
  fn Touch()
}

struct MyCache {}

impl MyCache {
  fn Get(self, _key: string) -> Option<Ref<Entry>> {
    None
  }
  fn Touch(self) {}
}

fn use_extended(_c: ExtendedCache) {}

fn main() {
  let c = MyCache {}
  use_extended(c as ExtendedCache)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_iface_method_comma_ok_hint_applied_in_emission() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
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

fn use_cache(_c: Cache) {}

fn main() {
  let c = MyCache {}
  use_cache(c)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_iface_adapter_uses_exported_go_method_name_for_snake_case() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Entry { name: string }

pub interface Cache {
  #[go(comma_ok)]
  fn get_session(key: string) -> Option<Ref<Entry>>
}

struct MyCache {}

impl MyCache {
  fn get_session(self, _key: string) -> Option<Ref<Entry>> {
    None
  }
}

fn use_cache(_c: Cache) {}

fn main() {
  let c = MyCache {}
  use_cache(c)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cached_adapter_locals_do_not_depend_on_first_caller() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Cache {
  #[go(comma_ok)]
  fn get(key: string) -> Option<Ref<int>>
}

struct MyCache {}

impl MyCache {
  fn get(self, _key: string) -> Option<Ref<int>> {
    None
  }
}

fn use_cache(_c: Cache) {}

fn first(raw: int, option: int) -> int {
  use_cache(MyCache {} as Cache)
  raw + option
}

fn second() {
  use_cache(MyCache {} as Cache)
}

fn main() {
  let _ = first(1, 2)
  second()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn generic_comma_ok_interface_accepts_generic_struct_per_instantiation() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Entry<T> {
  value: T,
}

pub interface Cache<T> {
  #[go(comma_ok)]
  fn get(key: string) -> Option<Ref<Entry<T>>>
}

struct MyCache<T> {
  entry: Entry<T>,
}

impl<T> MyCache<T> {
  fn get(self, _key: string) -> Option<Ref<Entry<T>>> {
    None
  }
}

fn use_int(_c: Cache<int>) {}
fn use_string(_c: Cache<string>) {}

fn main() {
  let ci = MyCache { entry: Entry { value: 1 } }
  let cs = MyCache { entry: Entry { value: "x" } }
  use_int(ci as Cache<int>)
  use_string(cs as Cache<string>)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bare_parameter_interface_conversion_inside_bounded_receiver_with_array_argument() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct Keyed<K: Comparable> {
  key: K,
}

impl<K: Comparable> Keyed<K> {
  fn get(self) -> Option<K> {
    Some(self.key)
  }
}

interface Box<T> {
  fn get() -> T
}

fn consume<T: Comparable>(_box: Box<Option<Array<T, 2>>>) {}

struct Runner<T: Comparable> {
  marker: T,
}

impl<T: Comparable> Runner<T> {
  fn pass(self, keyed: Keyed<Array<T, 2>>) {
    consume(keyed)
  }
}

fn main() {
  let key: Array<int, 2> = [1, 2]
  let runner = Runner { marker: 0 }
  runner.pass(Keyed { key: key })
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bare_parameter_interface_conversion_with_renamed_impl_parameters() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
interface Box<T> {
  fn get() -> T
}

struct Bar<T> {
  value: Option<T>,
}

impl<Item> Bar<Item> {
  fn get(self) -> Option<Item> {
    self.value
  }
}

fn consume<T>(_box: Box<Option<T>>) {}

fn main() {
  consume(Bar { value: Some(1) })
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bare_parameter_interface_conversion_keeps_type_parameters_named_a_and_arg0() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
interface Box<T> {
  fn get(index: int) -> T
}

struct Bar<T> {
  value: T,
}

impl<T> Bar<T> {
  fn get(self, _index: int) -> Option<T> {
    Some(self.value)
  }
}

fn consume<T>(_box: Box<Option<T>>) {}

fn pass<a, arg0>(bar: Bar<a>, _marker: arg0) {
  consume(bar)
}

fn main() {
  pass(Bar { value: 1 }, true)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn adapter_names_avoid_package_qualifiers() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "itemCacheAdapter",
        "raw.lis",
        r#"
pub struct Raw {}
"#,
    );
    fs.add_file(
        "factory",
        "factory.lis",
        r#"
import "itemCacheAdapter"

pub interface Cache {
  #[go(comma_ok)]
  fn get() -> Option<Ref<itemCacheAdapter.Raw>>
}

pub struct Item {}

impl Item {
  pub fn get(self) -> Option<Ref<itemCacheAdapter.Raw>> { None }
}
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "factory"

fn main() {
  let c: factory.Cache = factory.Item {}
  if c.get().is_some() { panic("unexpected") }
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn bare_parameter_interface_conversion_ignores_adapter_names() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
interface Box<T> {
  fn get() -> T
}

struct Bar<T> {
  value: Option<T>,
}

impl<T> Bar<T> {
  fn get(self) -> Option<T> {
    self.value
  }
}

fn consume<T>(_box: Box<Option<T>>) {}

fn generic_collision<barBoxAdapter>(bar: Bar<barBoxAdapter>) {
  consume(bar)
}

fn prime_cache(bar: Bar<int>) {
  consume(bar)
}

fn cached_collision(bar: Bar<int>) {
  let barBoxAdapter = 1
  consume(bar)
  let _ = barBoxAdapter
}

fn main() {
  generic_collision(Bar { value: Some(1) })
  prime_cache(Bar { value: Some(2) })
  cached_collision(Bar { value: Some(3) })
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn receiver_generic_ref_parameter_keeps_pointer_shape() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
interface Marker {
  fn get() -> int
}

struct Item {
  n: int,
}

impl Item {
  fn get(self) -> int {
    self.n
  }
}

struct Holder<T: Marker> {
  item: T,
}

impl<T: Marker> Holder<T> {
  fn read(self, value: Ref<T>) -> int {
    value.*.get()
  }
}

fn main() {
  let holder = Holder { item: Item { n: 1 } }
  let value = Item { n: 2 }
  let _ = holder.read(&value)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn result_with_pointer_error_lowers_to_native_tuple() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:strconv"

fn parse(_s: string) -> Result<int, Ref<strconv.NumError>> {
  Ok(0)
}

fn main() {
  let _ = parse("x")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn strings_index_tests_the_sentinel_in_place() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:strings"

fn find(haystack: string, needle: string) -> int {
  match strings.Index(haystack, needle) {
    Some(i) => i,
    None => -2,
  }
}

fn main() {
  let _ = find("hello", "lo")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn write_only_mut_local_emits_blank_identifier_to_avoid_unused_var_error() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  let mut x = 0
  x = 1
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn write_only_mut_param_keeps_name_in_codegen_via_index_write() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn index_write(items: mut Slice<int>) {
  items[0] = 99
}

fn main() {
  let mut data = [1, 2, 3]
  index_write(data)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn emit_returns_files_alphabetically_sorted_through_rayon_path() {
    let mut fs = MockFileSystem::new();
    fs.add_file("alpha", "alpha.lis", "pub fn entry() -> int { 1 }\n");
    fs.add_file("bravo", "bravo.lis", "pub fn entry() -> int { 2 }\n");
    fs.add_file("charlie", "charlie.lis", "pub fn entry() -> int { 3 }\n");
    fs.add_file("delta", "delta.lis", "pub fn entry() -> int { 4 }\n");
    fs.add_file("echo", "echo.lis", "pub fn entry() -> int { 5 }\n");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "alpha"
import "bravo"
import "charlie"
import "delta"
import "echo"

fn main() {
  let _ = alpha.entry() + bravo.entry() + charlie.entry() + delta.entry() + echo.entry()
}
"#,
    );

    let files = compile_project_files(fs, "github.com/user/myproject", false);
    let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "alpha/alpha.go",
            "bravo/bravo.go",
            "charlie/charlie.go",
            "delta/delta.go",
            "echo/echo.go",
            "main.go",
        ],
        "Planner::emit must return files alphabetically sorted by name",
    );
}

#[test]
fn cross_package_pub_const_screaming_snake_preserves_underscores() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "config",
        "config.lis",
        r#"
pub const MAX_RETRIES: int = 3
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "config"

fn main() {
  let _ = config.MAX_RETRIES
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn same_package_pub_const_use_matches_definition() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub const MAX_RETRIES: int = 3

pub const MAX_TIMEOUT: int = 60

fn main() {
  let _ = MAX_RETRIES
  let _ = MAX_TIMEOUT
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn package_file_diagnostic_source_uses_relative_path() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"greet\"

fn main() {
  let _ = greet.value()
}
",
    );
    fs.add_file_with_display(
        "greet",
        "greet.lis",
        "src/greet/greet.lis",
        "pub fn value() -> int {
  42
}
",
    );

    let result = compile_check(fs);

    let displays: Vec<&str> = result
        .emit_input
        .files
        .values()
        .map(|f| f.display_path.as_str())
        .collect();
    assert!(
        displays.contains(&"src/greet/greet.lis"),
        "package file must carry its relative path on display_path; got: {displays:?}"
    );

    let names: Vec<&str> = result
        .emit_input
        .files
        .values()
        .map(|f| f.name.as_str())
        .collect();
    assert!(
        names.contains(&"greet.lis"),
        "package file must keep bare identity name; got: {names:?}"
    );
}

fn emit_diagnostic_codes(fs: MockFileSystem) -> Vec<String> {
    match try_compile_project_files(fs, "github.com/user/myproject", false) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .iter()
            .filter_map(|diagnostic| diagnostic.code_str().map(str::to_string))
            .collect(),
    }
}

#[test]
fn go_name_collision_generic_params_escape_to_same_name() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn f<int, int_>(x: int, y: int_) -> int {
  let _ = y
  x
}

fn main() {
  let _ = f(1, "a")
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "generic params `int` and `int_` both become int_; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_impl_and_method_generics_escape_to_same_name() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct Box<T> {
  v: T,
}

impl<int> Box<int> {
  fn pair<int_>(x: int, y: int_) -> int {
    let _ = y
    x
  }
}

fn main() {
  let _ = Box.pair(1, "a")
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "impl generic `int` and method generic `int_` share one Go list; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_public_private_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub fn foo_bar() -> int {
  1
}

fn FooBar() -> int {
  2
}

fn main() {
  let _ = foo_bar()
  let _ = FooBar()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "snake and Pascal functions both become FooBar; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_type_vs_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct FooBar {}

pub fn foo_bar() -> int {
  1
}

fn main() {
  let _ = FooBar {}
  let _ = foo_bar()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "type FooBar and exported foo_bar share the package block; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_function_vs_generated_constructor() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub enum Token {
  Word(string),
}

pub fn make_token_word(s: string) -> Token {
  Token.Word(s)
}

fn main() {
  let _ = make_token_word("x")
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "make_token_word collides with generated MakeTokenWord; got: {codes:?}"
    );
}

#[test]
fn private_enum_variant_without_make_function_does_not_collide() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Token {
  Word(string),
}

pub fn make_token_word(s: string) -> int {
  match Token.Word(s) {
    Token.Word(w) => w.length(),
  }
}

fn main() {
  let _ = make_token_word("x")
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "a private enum emits no MakeTokenWord when no code uses it; got: {codes:?}"
    );
}

#[test]
fn private_enum_make_function_is_unexported() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Token {
  Word(string),
}

pub fn make_token_word(s: string) -> int {
  ["x", s].map(Token.Word).length()
}

fn main() {
  let _ = make_token_word("x")
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "a private enum spells its Make function makeTokenWord; got: {codes:?}"
    );
}

#[test]
fn private_enum_make_functions_follow_uses_in_every_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "shapes.lis",
        r#"
enum Shape {
  Circle(float64),
  Square(float64),
  Line(float64),
  Empty,
}

enum Tree {
  Leaf(int),
  Node(Tree, Tree),
}

enum Wrap<T> {
  Full(T),
  Nothing,
}

pub enum Public {
  One(int),
  Two,
}

fn area(s: Shape) -> float64 {
  match s {
    Shape.Circle(r) => r * r,
    Shape.Square(x) => x * x,
    Shape.Line(_) | Shape.Empty => 0.0,
  }
}
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn sum(t: Tree) -> int {
  match t {
    Tree.Leaf(n) => n,
    Tree.Node(l, r) => sum(l) + sum(r),
  }
}

fn main() {
  let circles = [1.0].map(Shape.Circle)
  let tree = Tree.Node(Tree.Leaf(1), Tree.Leaf(2))
  let full = Wrap.Full(1)
  fmt.Println(area(circles[0]), area(Shape.Square(2.0)), area(Shape.Empty), sum(tree), full == Wrap.Nothing, Public.Two)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn private_enum_keeps_make_function_used_only_by_tests() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"go:fmt\"\n\nfn main() {\n  fmt.Println(Shape.Empty)\n}",
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "shapes.lis",
        "enum Shape {\n  Line(float64),\n  Empty,\n}",
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "shapes.test.lis",
        "#[test]\nfn lines() {\n  assert [1.0].map(Shape.Line).length() == 1\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let shapes = outputs
        .iter()
        .find(|f| f.name == "shapes.go")
        .expect("expected a shapes.go output");
    let go = formatted_go(shapes);
    assert!(
        go.contains("func makeShapeLine(") && !go.contains("func makeShapeEmpty("),
        "only the variant that the test uses as a function value keeps its Make function, got:\n{go}"
    );
}

#[test]
fn go_name_collision_struct_vs_generated_tag_type() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Status {
  Ready(int),
}

struct StatusTag {}

fn main() {
  let _ = Status.Ready(1)
  let _ = StatusTag {}
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "user StatusTag collides with the generated tag type; got: {codes:?}"
    );
}

#[test]
fn unit_enum_has_no_tag_type_to_collide_with() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Status {
  Ready,
}

struct StatusTag {}

fn main() {
  let _ = Status.Ready
  let _ = StatusTag {}
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "a unit enum emits no tag type, so StatusTag is free; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_silent_for_distinct_names() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct User {
  name: string,
}

pub fn make_user(n: string) -> User {
  User { name: n }
}

fn main() {
  let _ = make_user("x")
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "a valid program must not be flagged; got: {codes:?}"
    );
}

#[test]
fn reserved_go_prefix_rejects_test_handle_namespace() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn _lisTest_helper() -> int { 1 }

fn main() {
  let _ = _lisTest_helper()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.reserved_go_prefix"),
        "the _lisTest_ prefix is reserved; got: {codes:?}"
    );
}

#[test]
fn reserved_go_prefix_rejects_adapter_protocol_method() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Cache {
  fn LisetteAdapterInner() -> int
}

struct MyCache {}

impl MyCache {
  pub fn lisette_adapter_inner(self) -> int { 42 }
}

fn main() {
  let _ = MyCache {}
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    let reserved = codes
        .iter()
        .filter(|code| *code == "emit.reserved_go_prefix")
        .count();
    assert_eq!(
        reserved, 2,
        "the adapter protocol method is reserved, once per declaration; got: {codes:?}"
    );
}

#[test]
fn reserved_go_prefix_rejects_import_alias() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import _lisTest_fmt \"go:fmt\"\n\nfn main() {\n  _lisTest_fmt.Println(\"x\")\n}",
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.reserved_go_prefix"),
        "a reserved-prefix import alias is a package-scope name and must be rejected; got: {codes:?}"
    );
}

#[test]
fn reserved_go_prefix_skips_import_unused_in_its_own_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import _lisTest_fmt \"go:fmt\"\n\nfn main() {\n  _lisTest_fmt.Println(\"x\")\n}",
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "helper.lis",
        "import _lisTest_fmt \"go:fmt\"\n\nfn helper() -> int {\n  1\n}",
    );

    let codes = emit_diagnostic_codes(fs);
    let reserved = codes
        .iter()
        .filter(|code| *code == "emit.reserved_go_prefix")
        .count();
    assert_eq!(
        reserved, 1,
        "only the file that uses the alias declares it in Go; got: {codes:?}"
    );
}

#[test]
fn reserved_prefix_alias_cannot_shadow_synthesized_test_handle() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "import _lisTest_ctx \"go:fmt\"\n\n#[test]\nfn checks() {\n  _lisTest_ctx.Println(\"x\")\n}",
    );

    let diagnostics = try_compile_project_files_with_tests(fs, "github.com/user/p", false, true)
        .expect_err("expected emission to reject the reserved prefix");
    let codes: Vec<_> = diagnostics
        .iter()
        .filter_map(|d| d.code_str().map(str::to_string))
        .collect();
    assert!(
        codes.iter().any(|c| c == "emit.reserved_go_prefix"),
        "an alias in the test-handle namespace must be rejected before it can shadow the synthesized handle; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_reported_for_unused_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub fn foo_bar() -> int {
  1
}

fn FooBar() -> int {
  2
}

fn main() {
  let _ = foo_bar()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "FooBar is emitted even when unused, so it collides with foo_bar; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_impl_free_function_vs_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Foo {
  x: int,
}

impl Foo {
  fn make() -> Foo {
    Foo { x: 0 }
  }
}

fn fooMake() -> int {
  99
}

fn main() {
  let _ = Foo.make()
  let _ = fooMake()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "a self-less impl method becomes fooMake and collides with the free function; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_struct_field_vs_method() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct User {
  pub foo_bar: int,
}

impl User {
  fn FooBar(self) -> int {
    self.foo_bar
  }
}

fn main() {
  let u = User { foo_bar: 7 }
  let _ = u.FooBar()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "field foo_bar and method FooBar share the selector namespace as FooBar; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_field_vs_generated_stringer() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[display]
pub struct Thing {
  pub string: int,
}

fn main() {
  let t = Thing { string: 1 }
  let _ = t.string
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "field string exports to String, colliding with the generated String() method; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_member_vs_synthesized_to_string() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[display]
struct Point {
  to_string: int,
}

fn main() {
  let p = Point { to_string: 1 }
  let _ = p.to_string
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "field to_string collides with the synthesized #[display] to_string() method; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_interface_methods() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Shape {
  fn foo_bar() -> int
  fn FooBar() -> int
}

fn main() {
  let _ = 1
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "interface methods foo_bar and FooBar both become FooBar; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_import_alias_vs_function() {
    let source = r#"
import FooBar "go:fmt"

pub fn foo_bar() -> int {
  1
}

fn main() {
  let _ = FooBar.Println("x")
  let _ = foo_bar()
}
"#;
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", source);

    let diagnostics = try_compile_project_files(fs, "github.com/user/myproject", false)
        .expect_err("expected emission to reject the name collision");
    let collision = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code_str() == Some("emit.go_name_collision"))
        .expect("import alias FooBar collides with the package-block function FooBar");

    let offset = collision.primary_offset();
    assert!(
        source[offset..].starts_with("FooBar"),
        "collision label should point at the `FooBar` import alias, not the import path; pointed at {:?}",
        &source[offset..(offset + 8).min(source.len())]
    );
}

#[test]
fn go_name_collision_tuple_field_vs_method() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Pair(int, int)

impl Pair {
  fn F0(self) -> int {
    self.0
  }
}

fn main() {
  let p = Pair(1, 2)
  let _ = p.F0()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "tuple field F0 collides with the method F0; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_enum_field_vs_method() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Shape {
  Circle { radius: int },
}

impl Shape {
  fn Radius(self) -> int {
    0
  }
}

fn main() {
  let _ = Shape.Circle { radius: 1 }
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "enum payload field Radius collides with the method Radius; got: {codes:?}"
    );
}

#[test]
fn go_name_collision_silent_for_newtype() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Meters(int)

impl Meters {
  fn doubled(self) -> int {
    1
  }
}

fn main() {
  let m = Meters(5)
  let _ = m.doubled()
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "a single-field tuple is a newtype with no F0 field; got: {codes:?}"
    );
}

#[test]
fn cross_package_enum_and_namespace_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "utils",
        "color.lis",
        r#"
pub enum Color {
  RGB,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "utils"

fn main() {
  fmt.Println("rgb direct", utils.Color.RGB)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn unresolved_constructor_bounds_are_reported_after_parallel_inference() {
    let mut fs = MockFileSystem::new();
    for package in ["first", "second", "third"] {
        fs.add_file(
            package,
            "lib.lis",
            r#"
struct Box<E: error> {}
pub fn run() {
  let value = Box {}
  let _ = value
}
"#,
        );
    }
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "first"
import "second"
import "third"
fn main() {
  first.run()
  second.run()
  third.run()
}
"#,
    );

    let result = compile_check(fs);

    assert_eq!(
        result
            .errors()
            .iter()
            .filter(|diagnostic| {
                diagnostic.code_str() == Some("infer.cannot_infer_struct_type_argument")
            })
            .count(),
        3,
        "{:?}",
        result.errors()
    );
}

#[test]
fn ufcs_method_resolves_across_packages_on_parallel_path() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "lib",
        "box.lis",
        r#"
pub struct Box<T> { pub value: T }

impl<T> Box<T> {
  pub fn map<U>(self, f: fn(T) -> U) -> Box<U> {
    Box { value: f(self.value) }
  }
}
"#,
    );
    fs.add_file("filler_a", "a.lis", "pub fn ping() -> int { 1 }\n");
    fs.add_file("filler_b", "b.lis", "pub fn ping() -> int { 2 }\n");
    fs.add_file("filler_c", "c.lis", "pub fn ping() -> int { 3 }\n");

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "lib"
import "filler_a"
import "filler_b"
import "filler_c"

fn main() {
  let _ = filler_a.ping();
  let _ = filler_b.ping();
  let _ = filler_c.ping();
  let b: lib.Box<int> = lib.Box { value: 5 };
  let mapped = b.map(|x| x + 1);
  let _ = mapped.value;
}
"#,
    );

    let files = compile_project_files(fs, "github.com/user/myproject", false);
    let go: String = files.iter().map(formatted_go).collect();
    assert!(
        go.contains("BoxMap("),
        "UFCS method must lower to a free-function call (BoxMap) even on the \
         parallel inference path; got:\n{go}"
    );
}

#[test]
fn go_name_collision_enum_variant_fields_casing() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum Event {
  Click { foo_bar: int, FooBar: int },
}

fn main() {
  let _ = Event.Click { foo_bar: 1, FooBar: 2 }
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes.iter().any(|code| code == "emit.go_name_collision"),
        "same-variant fields coalescing to one Go field must be rejected; got: {codes:?}"
    );
}

#[test]
fn enum_payload_coalescing_across_variants_not_flagged() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
enum E {
  A { x: int },
  B { x: int, y: string },
}

fn main() {
  let _ = E.A { x: 1 }
  let _ = E.B { x: 2, y: "s" }
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        !codes.iter().any(|code| code == "emit.go_name_collision"),
        "cross-variant field coalescing is intentional; got: {codes:?}"
    );
}

#[test]
fn reserved_go_qualifier_rejects_type_named_after_generated_import() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct fmt {
  x: int,
}

fn main() {
  let _ = fmt { x: 1 }
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes
            .iter()
            .any(|code| code == "emit.reserved_go_qualifier"),
        "type named after a generated import qualifier must be rejected; got: {codes:?}"
    );
}

#[test]
fn reserved_go_qualifier_rejects_type_named_strconv() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
struct strconv {
  x: int,
}

fn main() {
  let _ = strconv { x: 1 }
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes
            .iter()
            .any(|code| code == "emit.reserved_go_qualifier"),
        "type named strconv must be rejected; got: {codes:?}"
    );
}

#[test]
fn reserved_go_qualifier_rejects_type_parameter() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn pick<fmt>(x: fmt) -> fmt {
  x
}

fn main() {
  let _ = pick(1)
}
"#,
    );

    let codes = emit_diagnostic_codes(fs);
    assert!(
        codes
            .iter()
            .any(|code| code == "emit.reserved_go_qualifier"),
        "type parameter named after a generated import qualifier must be rejected; got: {codes:?}"
    );
}

#[test]
fn generated_fmt_import_coexists_with_private_fmt_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[display]
struct Thing {
  pub x: int,
}

fn fmt() -> int {
  1
}

fn main() {
  let _ = Thing { x: 1 }
  let _ = fmt()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn prelude_alias_coexists_with_private_lisette_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn lisette() -> int {
  1
}

fn main() {
  let x = Some(1)
  let _ = x
  let _ = lisette()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn generated_import_qualifier_locals_renamed() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn show(fmt: float64) -> string {
  f"{fmt}"
}

fn count(strconv: int) -> string {
  f"{strconv}"
}

fn main() {
  let strings = 1
  let ok = "abc".contains("a")
  let _ = strings
  let _ = ok
  let _ = show(2.5)
  let _ = count(3)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn json_enum_coexists_with_private_json_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
#[json]
enum Status {
  Ready,
}

fn json() -> int {
  1
}

fn main() {
  let _ = Status.Ready
  let _ = json()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_fmt_alias_preserved_alongside_generated_import() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import f "go:fmt"

#[display]
struct Thing {
  pub x: int,
}

fn main() {
  let _ = Thing { x: 1 }
  let _ = f.Sprintf("x=%d", 1)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_json_alias_preserved_alongside_generated_import() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import js "go:encoding/json"

#[json]
enum Status {
  Ready,
}

fn main() {
  let s = Status.Ready
  let _ = js.Valid([])
  let _ = s
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn user_strings_alias_preserved_alongside_generated_import() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import s "go:strings"

fn main() {
  let _ = s.ToUpper("abc")
  let _ = "abc".contains("a")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_file_inferred_go_type_emits_matching_import() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "helper.lis",
        r#"
import t "go:time"

pub fn count(xs: Slice<t.Duration>) -> int {
  0
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  fmt.Println(count([]))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_file_inferred_local_type_emits_matching_import() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "util",
        "box.lis",
        r#"
pub struct Box<T> {
  pub items: Slice<T>,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "maker.lis",
        r#"
import u "util"

pub fn count(xs: Slice<u.Box<string>>) -> int {
  0
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  fmt.Println(count([]))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn same_alias_in_impl_bounds_does_not_leak_imports() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "iface_a",
        "lib.lis",
        r#"
pub interface Drawable {
  fn draw() -> string
}
"#,
    );

    fs.add_file(
        "iface_b",
        "lib.lis",
        r#"
pub interface Renderable {
  fn render() -> string
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "a.lis",
        r#"
import s "iface_a"

pub struct BoxA<T: s.Drawable> {
  pub v: T,
}

impl<T: s.Drawable> BoxA<T> {
  pub fn show(self) -> string {
    self.v.draw()
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "b.lis",
        r#"
import s "iface_b"

pub struct BoxB<T: s.Renderable> {
  pub v: T,
}

impl<T: s.Renderable> BoxB<T> {
  pub fn show(self) -> string {
    self.v.render()
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn same_alias_for_different_packages_resolves_per_file() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "pkg_a",
        "typ.lis",
        r#"
pub struct Thing {
  pub n: int,
}
"#,
    );

    fs.add_file(
        "pkg_b",
        "typ.lis",
        r#"
pub struct Gadget {
  pub m: int,
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "a.lis",
        r#"
import p "pkg_a"

pub fn make_thing() -> p.Thing {
  p.Thing { n: 1 }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "b.lis",
        r#"
import p "pkg_b"

pub fn make_gadget() -> p.Gadget {
  p.Gadget { m: 2 }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {
  let _ = make_thing()
  let _ = make_gadget()
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn same_go_path_keeps_each_files_own_alias() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "a.lis",
        r#"
import x "go:time"

pub fn from_a(d: x.Duration) -> x.Duration {
  d
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "b.lis",
        r#"
import y "go:time"

pub fn from_b(d: y.Duration) -> y.Duration {
  d
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
fn main() {}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn generated_fmt_requirement_reuses_unaliased_source_import() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

fn main() {
  fmt.Println("direct")
  let s = f"{1.5}"
  let _ = s
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn builtin_named_package_qualifier_consistent_in_match() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "print",
        "mod.lis",
        r#"
pub enum Level {
  Low,
  High,
}

pub const LIMIT = 9

pub fn pick() -> Level {
  Level.High
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "print"

fn main() {
  let level = print.pick()
  match level {
    Low => fmt.Println("low"),
    High => fmt.Println("high"),
  }
  let x = 9
  match x {
    print.LIMIT => fmt.Println("limit"),
    _ => fmt.Println("other"),
  }
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn builtin_named_package_matches_its_own_const_without_self_import() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "print",
        "mod.lis",
        r#"
pub const LIMIT = 9

pub fn classify(n: int) -> string {
  match n {
    LIMIT => "limit",
    _ => "other",
  }
}
"#,
    );

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "print"

fn main() {
  fmt.Println(print.classify(9))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn build_excludes_test_files_from_emit() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "math"

fn main() {
  let _ = math.add(1, 2)
}
"#,
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file("math", "core.test.lis", "fn checks() -> int { add(1, 2) }");

    let outputs = compile_project_files(fs, "github.com/user/myproject", false);
    let names: Vec<&str> = outputs.iter().map(|f| f.name.as_str()).collect();

    assert!(
        names.iter().any(|n| n.contains("core.go")),
        "production file must be emitted, got: {names:?}"
    );
    assert!(
        !names.iter().any(|n| n.contains("test")),
        "no test file may be emitted into the binary, got: {names:?}"
    );
}

#[test]
fn test_impl_on_production_type_rejected_under_parallel_registration() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "math"
import "f1"
import "f2"
import "f3"

fn main() {
  let _ = math.add(1, 2) + f1.one() + f2.two() + f3.three()
}
"#,
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub struct Counter {\n  pub value: int,\n}\n\npub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "impl Counter {\n  fn doubled(self) -> int { self.value + self.value }\n}",
    );
    fs.add_file("f1", "f1.lis", "pub fn one() -> int { 1 }");
    fs.add_file("f2", "f2.lis", "pub fn two() -> int { 2 }");
    fs.add_file("f3", "f3.lis", "pub fn three() -> int { 3 }");

    let result = compile_check(fs);

    assert!(
        result.errors().iter().any(|d| d
            .code_str()
            .is_some_and(|c| c.contains("test_impl_on_production_type"))),
        "the test-impl restriction must fire even when packages register in parallel, got: {:?}",
        result.errors()
    );
}

#[test]
fn underscore_test_suffix_rejected_as_entry_file() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "helpers_test.lis",
        "fn helper() -> int { 1 }",
    );

    let result = compile_script_entry(fs, "helpers_test.lis", CompilePhase::Check);

    assert!(
        result.errors().iter().any(|d| d
            .code_str()
            .is_some_and(|c| c.contains("wrong_test_file_suffix"))),
        "a `_test.lis` entry file must be rejected, got: {:?}",
        result
            .errors()
            .iter()
            .filter_map(|d| d.code_str().map(str::to_string))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_file_rejected_as_emit_entry() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "demo.test.lis", "fn main() {}");

    let result = compile_script_entry(
        fs,
        "demo.test.lis",
        CompilePhase::Emit {
            emit_build: emit::BUILD_HASH,
        },
    );

    assert!(
        result.errors().iter().any(|d| d
            .code_str()
            .is_some_and(|c| c.contains("cannot_emit_test_file"))),
        "a `.test.lis` entry must not be emitted as a program, got: {:?}",
        result
            .errors()
            .iter()
            .filter_map(|d| d.code_str().map(str::to_string))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_file_allowed_as_check_entry() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "demo.test.lis",
        "fn helper() -> int { 1 }",
    );

    let result = compile_script_entry(fs, "demo.test.lis", CompilePhase::Check);

    assert!(
        !result
            .errors()
            .iter()
            .any(|d| d.code_str().is_some_and(|c| {
                c.contains("wrong_test_file_suffix") || c.contains("cannot_emit_test_file")
            })),
        "checking a `.test.lis` file directly must be allowed, got: {:?}",
        result
            .errors()
            .iter()
            .filter_map(|d| d.code_str().map(str::to_string))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_index_records_test_functions() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn alpha() {}\n\n/// Checks beta.\n#[test(\"beta title\")]\nfn beta() {}",
    );

    let result = compile_check(fs);

    assert!(
        !result.errors().iter().any(|d| d.is_error()),
        "no errors expected, got: {:?}",
        result.errors()
    );

    let tests = result.emit_input.test_index.tests();
    assert_eq!(tests.len(), 2, "expected 2 tests, got: {tests:?}");

    let alpha = tests
        .iter()
        .find(|test| test.qualified_name() == "math.alpha")
        .expect("alpha must be recorded");
    assert_eq!(alpha.title, None);

    let beta = tests
        .iter()
        .find(|test| test.qualified_name() == "math.beta")
        .expect("beta must be recorded");
    assert_eq!(beta.title.as_deref(), Some("beta title"));
    assert!(
        beta.doc
            .as_deref()
            .is_some_and(|d| d.contains("Checks beta")),
        "beta doc must be captured, got: {:?}",
        beta.doc
    );
}

#[test]
fn test_index_complete_under_parallel_registration() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"m1\"\nimport \"m2\"\nimport \"m3\"\nimport \"m4\"\n\nfn main() {\n  let _ = m1.v() + m2.v() + m3.v() + m4.v()\n}",
    );
    for m in ["m1", "m2", "m3", "m4"] {
        fs.add_file(m, "core.lis", "pub fn v() -> int { 1 }");
        fs.add_file(m, "core.test.lis", "#[test]\nfn checks() {}");
    }

    let result = compile_check(fs);

    assert!(
        !result.errors().iter().any(|d| d.is_error()),
        "no errors expected, got: {:?}",
        result.errors()
    );
    assert_eq!(
        result.emit_input.test_index.tests().len(),
        4,
        "every package's test must be recorded under parallel registration, got: {:?}",
        result.emit_input.test_index.tests()
    );
}

fn math_test_project() -> MockFileSystem {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file("math", "core.test.lis", "#[test]\nfn addition() {}");
    fs
}

#[test]
fn test_with_context_emits_testkit_wrapper() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn parallel_check(t: TestContext) {\n  t.parallel()\n  let _ = t.run(\"sub\", |s| { s.parallel() })\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let test_file = outputs
        .iter()
        .find(|f| f.name.ends_with("core_test.go"))
        .expect("expected a core_test.go output");
    let go = formatted_go(test_file);

    assert!(
        go.contains("testkit.New(t)"),
        "wrapper must construct the context, got:\n{go}"
    );
    assert!(
        go.contains("testkit.TestContext"),
        "the context type must be package-qualified, got:\n{go}"
    );
    assert!(
        go.contains("github.com/ivov/lisette/prelude/testkit"),
        "the testkit package must be imported, got:\n{go}"
    );
}

#[test]
fn test_emit_produces_go_test_function() {
    let outputs =
        compile_project_files_with_tests(math_test_project(), "github.com/user/p", false, true);

    let test_file = outputs
        .iter()
        .find(|f| f.name.ends_with("core_test.go"))
        .unwrap_or_else(|| {
            panic!(
                "expected a core_test.go output, got: {:?}",
                outputs.iter().map(|f| &f.name).collect::<Vec<_>>()
            )
        });

    let go = formatted_go(test_file);
    assert!(
        go.contains("func TestAddition(t *testing.T)"),
        "expected a Go test function, got:\n{go}"
    );
    assert!(
        go.contains("\"testing\""),
        "expected the testing import, got:\n{go}"
    );
}

#[test]
fn test_wrapper_handle_does_not_shadow_function_named_t() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file("math", "core.test.lis", "#[test]\nfn t() {}");

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        !go.contains("(t *testing.T)"),
        "the wrapper's *testing.T handle must not be named `t`, or it shadows `func t`, got:\n{go}"
    );
    assert!(
        go.contains("t(testkit.New(t2))"),
        "the wrapper must call the package function `t`, passing a renamed handle, got:\n{go}"
    );
}

#[test]
fn synthesized_test_handle_does_not_shadow_user_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "fn ctx() -> int { 1 }\n\n#[test]\nfn checks() {\n  assert ctx() == 1\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("func checks(ctx2 testkit.TestContext)"),
        "the synthesized handle must not take the name of a package function, got:\n{go}"
    );
    assert!(
        go.contains("= ctx()"),
        "the test body must call the package function, not the synthesized handle, got:\n{go}"
    );
}

#[test]
fn synthesized_test_handle_leaves_its_name_to_a_body_local() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn checks() {\n  let ctx = add(1, 2)\n  assert ctx == 3\n}\n\n#[test]\nfn receives() {\n  let ch = Channel.buffered<int>(1)\n  ch.send(1)\n  select {\n    let Some(ctx) = ch.receive() => { assert ctx == 1 },\n    _ => {},\n  }\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("func checks(ctx2 testkit.TestContext)") && go.contains("ctx := Add(1, 2)"),
        "the body local must keep `ctx` and the synthesized handle must take a fresh name, got:\n{go}"
    );
    assert!(
        go.contains("func receives(ctx2 testkit.TestContext)")
            && go.contains("case ctx, ok := <-ch:"),
        "a `select` binding must keep `ctx` and the synthesized handle must take a fresh name, got:\n{go}"
    );
}

#[test]
fn renamed_test_handle_param_is_the_assert_target() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b + handle() }\n\nfn handle() -> int { 0 }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn checks(handle: TestContext) {\n  assert add(1, 2) == 3\n}\n\n#[test]\nfn reserved(chan: TestContext) {\n  assert true\n  t_run(chan)\n}\n\nfn t_run(t: TestContext) {\n  let _ = t.run(\"c\", |range: TestContext| { assert true })\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("func checks(handle2 testkit.TestContext)")
            && go.contains("handle2.FailAssert("),
        "a handle renamed away from a package function must be the assert target, got:\n{go}"
    );
    assert!(
        go.contains("func reserved(ch testkit.TestContext)") && go.contains("ch.FailAssert("),
        "a handle escaped from a reserved word must be the assert target, got:\n{go}"
    );
    assert!(
        go.contains("defer rng.Recover(") && go.contains("rng.FailAssert("),
        "a lambda handle escaped from a reserved word must be the assert target, got:\n{go}"
    );
}

#[test]
fn assert_and_log_take_their_own_line_directive() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn checks(t: TestContext) {\n  let n = add(1, 2)\n  assert n == 3\n  t.log(n)\n  let xs = [n]\n  assert xs.equals([3])\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", true, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    for expected in [
        "//line core.test.lis:4:3\n\tif n != 3 {\n//line core.test.lis:4:3\n\t\tt.FailAssert(",
        "//line core.test.lis:5:3\n\t{\n//line core.test.lis:5:3\n\t\tt.Log(",
        "//line core.test.lis:7:3\n\t{\n//line core.test.lis:7:3\n\t\tassertLeft := xs\n",
        "//line core.test.lis:7:3\n\t\t\tt.FailAssert(",
    ] {
        assert!(
            go.contains(expected),
            "an `assert` or `t.log` must carry its own line, expected:\n{expected}\ngot:\n{go}"
        );
    }
}

#[test]
fn assert_lowers_to_decomposed_failure_call() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn arithmetic() {\n  assert 2 + 2 == 5\n}\n\n#[test]\nfn truthy() {\n  assert true\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("testkit.TestContext") && go.contains("testkit.New(t)"),
        "a no-arg test with `assert` must carry a test handle, got:\n{go}"
    );
    assert!(
        go.contains(".FailAssert(") && go.contains("\"relation\""),
        "a comparison `assert` must report a relation, got:\n{go}"
    );
    assert!(
        go.contains("\"relation\", \"expected ==\""),
        "a comparison `assert` must name the relation in its message, got:\n{go}"
    );
    assert!(
        go.contains("Operand{Label: \"left\", Value: lisette.Debug(")
            && go.contains("Operand{Label: \"right\", Value: lisette.Debug("),
        "a relation `assert` must report both operands labeled and through Debug, got:\n{go}"
    );
    assert!(
        go.contains("\"bare\""),
        "a non-comparison `assert` must report as bare, got:\n{go}"
    );
}

#[test]
fn debug_newtype_over_func_leaves_prelude_unimported() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "struct Cb(fn(int) -> ())\n\nfn main() {\n  let _ = Cb(|n| { let _ = n })\n}",
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.test.lis",
        "#[test]\nfn covers() {\n  let n = 1\n  assert n == 1\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("main.go"))
            .expect("expected a main.go output"),
    );

    assert!(
        !go.contains("lisette"),
        "a func newtype debug method must leave the prelude unimported, got:\n{go}"
    );
}

fn compile_test_source(source: &str) -> String {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file("math", "core.test.lis", source);

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    )
}

#[test]
fn assert_relation_reads_local_and_literal_operands_directly() {
    let go = compile_test_source(
        "#[test]\nfn totals() {\n  let result = add(40, 60)\n  assert result == 100\n}",
    );

    assert!(
        go.contains("if result != 100 {"),
        "operands safe to read twice must be compared in place, got:\n{go}"
    );
    assert!(
        !go.contains("assertLeft"),
        "an `assert` over such operands must bind no temps, got:\n{go}"
    );
    assert!(
        go.contains("lisette.Debug(result)") && go.contains("lisette.Debug(100)"),
        "the failure call must report the operands themselves, got:\n{go}"
    );
}

#[test]
fn assert_relation_binds_a_call_operand_with_short_declaration() {
    let go = compile_test_source(
        "#[test]\nfn smallest() {\n  let one = 1\n  assert min(3, one, 2) == 1\n}",
    );

    assert!(
        go.contains("assertLeft := min(3, one, 2)"),
        "a called operand must bind through `:=`, got:\n{go}"
    );
    assert!(
        go.contains("if assertLeft != 1 {"),
        "the failure test must negate the relation directly, got:\n{go}"
    );
}

#[test]
fn assert_relation_declares_an_imported_constant_operand() {
    let go = compile_test_source(
        "import \"go:time\"\n\n#[test]\nfn waits() {\n  let d: time.Duration = time.Second\n  assert d == time.Second\n}",
    );

    assert!(
        go.contains("var assertRight time.Duration = time.Second"),
        "emit does not tell a typed Go constant from an untyped one, so every Go constant keeps its declaration, got:\n{go}"
    );
}

#[test]
fn assert_relation_declares_a_constant_format_string_operand() {
    let go = compile_test_source(
        "const PREFIX = \"count\"\n\n#[test]\nfn labels() {\n  let text = \"count: 1\"\n  assert f\"{PREFIX}: 1\" == text\n  let n = 1\n  assert f\"{PREFIX}: {n}\" == text\n}",
    );

    assert!(
        go.contains("var assertLeft string = Prefix + \": 1\""),
        "an f-string that joins constant strings is a Go constant, got:\n{go}"
    );
    assert!(
        go.contains("assertLeft2 := fmt.Sprintf(\"%s: %d\", Prefix, n)"),
        "an f-string with an `int` part lowers to `fmt.Sprintf`, which is not a Go constant, got:\n{go}"
    );
}

#[test]
fn assert_relation_binds_a_local_beside_a_called_operand() {
    let go = compile_test_source("#[test]\nfn totals() {\n  let n = 3\n  assert n == add(1, 2)\n}");

    assert!(
        go.contains("assertLeft := n"),
        "a local read before a call must keep its temp, got:\n{go}"
    );
}

#[test]
fn assert_ordering_flips_only_where_a_nan_cannot_differ() {
    let go = compile_test_source(
        "#[test]\nfn ints() {\n  let a = 1\n  let b = 2\n  assert a < b\n}\n\n#[test]\nfn floats() {\n  let x: float64 = 1.0\n  let y: float64 = 2.0\n  assert x < y\n}",
    );

    assert!(
        go.contains("if a >= b {"),
        "an integer ordering must test the flipped operator, got:\n{go}"
    );
    assert!(
        go.contains("if !(x < y) {"),
        "a float ordering must keep the negation, got:\n{go}"
    );
}

#[test]
fn assert_bare_predicate_tests_its_negation() {
    let go = compile_test_source(
        "#[test]\nfn filled() {\n  let xs = [1, 2]\n  assert !xs.is_empty()\n}",
    );

    assert!(
        go.contains("if len(xs) == 0 {"),
        "a negated predicate must test the predicate itself, got:\n{go}"
    );
}

#[test]
fn assert_bare_predicate_parenthesizes_a_struct_literal() {
    let go = compile_test_source(
        "struct Point {\n  x: int,\n}\n\nimpl Point {\n  fn is_origin(self) -> bool { self.x == 0 }\n}\n\n#[test]\nfn origin() {\n  assert Point { x: 0 }.is_origin()\n}",
    );

    assert!(
        go.contains("if !(point{"),
        "a condition opening with a composite literal must be parenthesized, got:\n{go}"
    );
}

#[test]
fn test_log_in_value_position_keeps_span_arguments() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn main() {}");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.test.lis",
        "#[test]\nfn logs(t: TestContext) {\n  let _ = t.log(5)\n  assert true\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = outputs
        .iter()
        .map(formatted_go)
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        go.contains(".Log(") && go.contains("lisette.Debug("),
        "a `t.log` in value position must still emit the span-carrying Log call, got:\n{go}"
    );
}

#[test]
fn user_debug_string_suppresses_synthesized_one() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn main() {}");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.test.lis",
        "pub struct Point { pub x: int }\n\
         impl Point {\n  pub fn debug_string(self) -> string { \"custom\" }\n}\n\
         #[test]\nfn logs(t: TestContext) {\n  t.log(Point { x: 1 })\n  assert true\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = outputs
        .iter()
        .map(formatted_go)
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(
        go.matches("DebugString() string {").count(),
        1,
        "a user `debug_string` must suppress the synthesized DebugString, got:\n{go}"
    );
    assert!(
        go.contains("\"custom\""),
        "the user's DebugString body must be the one kept, got:\n{go}"
    );
}

#[test]
fn private_debug_string_does_not_suppress_synthesis() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn main() {}");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.test.lis",
        "pub struct Point { pub x: int }\n\
         impl Point {\n  fn debug_string(self) -> string { \"priv\" }\n}\n\
         #[test]\nfn logs(t: TestContext) {\n  \
         let _ = Point { x: 1 }.debug_string()\n  t.log(Point { x: 1 })\n  assert true\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = outputs
        .iter()
        .map(formatted_go)
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        go.contains("DebugString() string {"),
        "a private debug_string must not suppress the synthesized DebugString, got:\n{go}"
    );
}

#[test]
fn exact_debug_string_is_recognized_as_override() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn main() {}");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.test.lis",
        "pub struct Point { pub x: int }\n\
         impl Point {\n  pub fn DebugString(self) -> string { \"exact\" }\n}\n\
         #[test]\nfn logs(t: TestContext) {\n  t.log(Point { x: 1 })\n  assert true\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = outputs
        .iter()
        .map(formatted_go)
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(
        go.matches("DebugString() string {").count(),
        1,
        "an exact `DebugString` method must suppress synthesis, got:\n{go}"
    );
    assert!(
        go.contains("\"exact\""),
        "the user's exact DebugString must be kept, got:\n{go}"
    );
}

#[test]
fn bare_test_handle_uses_param_as_handle() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn cases(t) {\n  let _ = t.run(\"c\", |t| { assert true })\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("t testkit.TestContext") && go.contains(".Run("),
        "a bare handle parameter must be typed `testkit.TestContext` and drive subtests, got:\n{go}"
    );
    assert!(
        !go.contains("lisetteTestCtx"),
        "the user's bare handle must be the handle, not a synthesized one, got:\n{go}"
    );
}

#[test]
fn test_skip_lowers_to_testkit_skip() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn wip(t) {\n  t.skip(\"later\")\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains(".Skip(\"later\")"),
        "a `t.skip(reason)` call must lower to the testkit handle's `Skip`, got:\n{go}"
    );
}

#[test]
fn assert_equals_lowers_to_labeled_failure() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn slices_match() {\n  let xs = [1, 2]\n  let ys = [3, 4]\n  assert xs.equals(ys)\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("\"labeled\"") && go.contains("if !slices.Equal(xs, ys) {"),
        "a `.equals()` assert must lower to a labeled record via a negated `slices.Equal`, got:\n{go}"
    );
    assert!(
        go.contains("Label: \"left\"") && go.contains("Label: \"right\""),
        "a labeled record must carry both operands, got:\n{go}"
    );
}

#[test]
fn assert_in_test_context_helper_emits_without_panic() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "fn check(t: TestContext, n: int) {\n  assert n > 0\n}\n\n#[test]\nfn uses(t: TestContext) {\n  check(t, 5)\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );
    assert!(
        go.contains("func check(t testkit.TestContext") && go.contains("t.FailAssert("),
        "an `assert` in a `TestContext` helper must report on its parameter, got:\n{go}"
    );
}

#[test]
fn assert_relation_types_untyped_literal_operand() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn big() {\n  let x: uint64 = 1\n  assert x == 18446744073709551615\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );
    assert!(
        go.contains("uint64 = 18446744073709551615"),
        "an untyped literal operand must be typed, got:\n{go}"
    );
}

#[test]
fn assert_with_discarded_test_param_emits_synthesized_handle() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn checks(_: TestContext) {\n  assert false\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );
    assert!(
        go.contains("testkit.New(t)") && go.contains(".FailAssert("),
        "a discarded test param must still yield a usable handle, got:\n{go}"
    );
}

#[test]
fn assert_in_discarded_subtest_targets_subtest_handle() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn parent(t: TestContext) {\n  let _ = t.run(\"sub\", |_| {\n    assert false\n  })\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );
    assert!(
        !go.contains("func(_ testkit.TestContext)"),
        "a discarded subtest handle used by `assert` must be named, got:\n{go}"
    );
}

#[test]
fn subtest_closure_defers_recover_on_its_handle() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn grouped(t) {\n  let _ = t.run(\"inner\", |s| { s.parallel() })\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        go.contains("defer s.Recover("),
        "a subtest closure must defer Recover on its own handle so an escaping panic renders a spanned frame, got:\n{go}"
    );
}

#[test]
fn discarded_subtest_handle_is_named_so_recover_can_target_it() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn grouped(t) {\n  let _ = t.run(\"inner\", |_| { panic(\"boom\") })\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );

    assert!(
        !go.contains("func(_ testkit.TestContext)"),
        "a discarded subtest handle must be named so the deferred Recover has a receiver, got:\n{go}"
    );
    assert!(
        go.contains("defer lisetteSub") && go.contains(".Recover("),
        "a subtest that only panics must still defer Recover on its synthesized handle, got:\n{go}"
    );
}

#[test]
fn let_assert_lowers_to_failure_on_mismatch() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }\npub fn parse(n: int) -> Result<int, int> { Ok(n) }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn checks() {\n  let assert Ok(h) = parse(1)\n  let _ = h\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let go = formatted_go(
        outputs
            .iter()
            .find(|f| f.name.ends_with("core_test.go"))
            .expect("expected a core_test.go output"),
    );
    assert!(
        go.contains(".FailAssert(") && go.contains("\"let_assert\""),
        "a `let assert` mismatch must report through the test channel, got:\n{go}"
    );
    assert!(
        go.contains("lisette.Debug("),
        "a `let assert` failure must include the actual value, got:\n{go}"
    );
}

#[test]
fn colliding_test_wrapper_names_are_reported() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "#[test]\nfn foo_bar() {}\n\n#[test]\nfn foo__bar() {}",
    );

    let diagnostics = try_compile_project_files_with_tests(fs, "github.com/user/p", false, true)
        .expect_err("expected emission to reject colliding test wrappers");
    let collided = diagnostics.iter().any(|d| {
        d.code_str()
            .is_some_and(|c| c.contains("go_name_collision"))
    });
    assert!(
        collided,
        "two tests mapping to the same Go test name must be reported"
    );
}

#[test]
fn build_does_not_emit_test_functions() {
    let outputs = compile_project_files(math_test_project(), "github.com/user/p", false);

    assert!(
        !outputs.iter().any(|f| f.name.contains("test")),
        "build must not emit any test file, got: {:?}",
        outputs.iter().map(|f| &f.name).collect::<Vec<_>>()
    );
    assert!(
        !outputs.iter().any(|f| formatted_go(f).contains("testing")),
        "build output must not reference testing"
    );
}

#[test]
fn fixed_size_array_lowers() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"

struct Grid {
  cells: Array<int, 3>,
}

fn first(xs: Array<int, 3>) -> int {
  xs[0]
}

fn make_arr() -> Array<int, 3> {
  [10, 20, 30]
}

fn main() {
  let xs: Array<int, 3> = [1, 2, 3]
  let g = Grid { cells: [4, 5, 6] }
  let same = xs == make_arr()
  fmt.Println(xs.length(), xs[0], same, first(g.cells))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn file_comment_header_per_file() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        "util",
        "strings.lis",
        r#"//! Copyright 2026 Acme Corp.
//! SPDX-License-Identifier: Apache-2.0

pub fn shout(s: string) -> string {
  s + "!"
}
"#,
    );

    fs.add_file(
        "util",
        "numbers.lis",
        r#"//! Generated from numbers.csv, do not edit by hand.

pub fn double(n: int) -> int {
  n * 2
}
"#,
    );

    fs.add_file("util", "plain.lis", "pub fn id(n: int) -> int { n }\n");

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"//! Entry point header.

import "go:fmt"
import "util"

fn main() {
  fmt.Println(util.shout("hi"), util.double(util.id(2)))
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn file_comment_bare_lines_keep_gaps() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"//! Copyright 2026 Acme Corp.
//!
//! Provenance: generated on 2026-07-15.

import "go:fmt"

fn main() {
  fmt.Println("hi")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn file_comment_in_test_file() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}",
    );
    fs.add_file(
        "math",
        "core.lis",
        "pub fn add(a: int, b: int) -> int { a + b }",
    );
    fs.add_file(
        "math",
        "core.test.lis",
        "//! Test file header.\n\n#[test]\nfn adds(t: TestContext) {\n  assert add(1, 2) == 3\n}",
    );

    let outputs = compile_project_files_with_tests(fs, "github.com/user/p", false, true);
    let test_file = outputs
        .iter()
        .find(|f| f.name.ends_with("core_test.go"))
        .expect("core_test.go must be emitted");
    let go = formatted_go(test_file);
    assert!(
        go.starts_with("// Test file header.\n\npackage math"),
        "test file must carry its header above the package clause; got:\n{go}"
    );
    let plain_file = outputs
        .iter()
        .find(|f| f.name.ends_with("/core.go"))
        .expect("core.go must be emitted");
    assert!(
        formatted_go(plain_file).starts_with("package math"),
        "a file without a header must start at the package clause"
    );
}

#[test]
fn file_comment_edge_bare_lines_survive() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"//!
//! Copyright 2026 Acme Corp.
//!

import "go:fmt"

fn main() {
  fmt.Println("hi")
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn snake_case_impl_satisfies_comma_ok_go_iface_via_adapter() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:crypto/tls"

struct MyCache {}

impl MyCache {
  pub fn get(self, _key: string) -> Option<mut Ref<tls.ClientSessionState>> {
    None
  }
  pub fn put(self, _key: string, _cs: Ref<tls.ClientSessionState>) {}
}

fn use_cache(_c: tls.ClientSessionCache) {}

fn main() {
  let c = MyCache {}
  use_cache(c as tls.ClientSessionCache)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn snake_case_impl_satisfies_pascal_case_lisette_iface() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub interface Runner {
  fn Run() -> int
}

struct Job {}

impl Job {
  pub fn run(self) -> int { 1 }
}

fn use_it(r: Runner) -> int { r.Run() }

fn main() {
  let _ = use_it(Job {})
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn snake_case_enum_impl_satisfies_comma_ok_go_iface_via_adapter() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:crypto/tls"

enum CacheKind { Mem }

impl CacheKind {
  pub fn get(self, _key: string) -> Option<mut Ref<tls.ClientSessionState>> {
    None
  }
  pub fn put(self, _key: string, _cs: Ref<tls.ClientSessionState>) {}
}

fn use_cache(_c: tls.ClientSessionCache) {}

fn main() {
  use_cache(CacheKind.Mem as tls.ClientSessionCache)
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn snake_case_alias_typed_value_gets_comma_ok_adapter() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:crypto/tls"

pub struct CacheBase {}
impl CacheBase {
  pub fn get(self, _key: string) -> Option<mut Ref<tls.ClientSessionState>> {
    None
  }
  pub fn put(self, _key: string, _cs: Ref<tls.ClientSessionState>) {}
}
pub type MyCache = CacheBase

fn main() {
  let c: MyCache = CacheBase {}
  let _ = c as tls.ClientSessionCache
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn adapter_dedups_parent_methods_sharing_go_selector() {
    let mut fs = MockFileSystem::new();

    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
pub struct Entry { pub name: string }

pub interface ParentA {
  #[go(comma_ok)]
  fn get_item(key: string) -> Option<Ref<Entry>>
}

pub interface ParentB {
  #[go(comma_ok)]
  fn getItem(key: string) -> Option<Ref<Entry>>
}

pub interface Combined {
  embed ParentA
  embed ParentB
}

struct S {}
impl S {
  pub fn get_item(self, _key: string) -> Option<Ref<Entry>> { None }
}

fn main() {
  let _ = S {} as Combined
}
"#,
    );

    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn a_rejected_bound_reports_once() {
    for source in [
        "fn main() { let _ = zero<Map<string, int>>() }",
        "fn main() { let _ = zero<Channel<int>>() }",
    ] {
        let mut fs = MockFileSystem::new();
        fs.add_file(ENTRY_PACKAGE_ID, "main.lis", source);
        let analysis = compile_check_script(fs);
        let count = analysis
            .diagnostics()
            .iter()
            .filter(|d| d.code_str() == Some("infer.not_zeroable_bound"))
            .count();
        assert_eq!(count, 1, "expected one diagnostic for {source}");
    }
}

#[test]
fn distinct_errors_sharing_a_span_both_survive() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "struct Bad { a: Channel<int>, b: fn(int) -> int, n: int }\nfn main() { let _ = Bad { n: 1, .. } }",
    );
    let analysis = compile_check_script(fs);
    let count = analysis
        .diagnostics()
        .iter()
        .filter(|d| d.code_str() == Some("infer.field_no_zero"))
        .count();
    assert_eq!(count, 2);
}

#[test]
fn sibling_functions_named_like_imports_keep_package_members() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "alpha",
        "alpha.lis",
        r#"
pub const LIMIT = 10
pub fn twice(x: int) -> int { x * 2 }
pub struct Item { pub n: int }
"#,
    );
    fs.add_file(
        "other",
        "a.lis",
        r#"
import "go:time"
import "alpha"

pub fn run() -> int { alpha.LIMIT + alpha.twice(1) + alpha.Item { n: 1 }.n }
pub fn wait() -> time.Duration { time.Second }
"#,
    );
    fs.add_file(
        "other",
        "b.lis",
        r#"
pub fn helper() -> string { f"{alpha()}{time()}" }
fn alpha() -> int { 1 }
fn time() -> string { "t" }
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "other"

fn main() {
  fmt.Println(other.run(), other.wait(), other.helper())
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn local_named_like_an_inferred_package_keeps_the_package_type() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "mid",
        "m.lis",
        r#"
import "go:time"

pub fn get() -> time.Duration { time.Second }
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "mid"

fn main() {
  let time = 3
  let d = mid.get()
  let ds = [d, d]
  fmt.Println(time, ds.length())
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn lowered_partial_both_preserves_argument_order() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        include_str!("partial_both_order.lis"),
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn type_name_case_does_not_change_which_methods_are_emitted() {
    let template = r#"
import "go:fmt"

struct NAME {
  x: int,
}

impl NAME {
  fn get_x(self) -> int { self.x }
  fn make() -> NAME { NAME { x: 3 } }
  fn build() -> NAME { NAME { x: 4 } }
  fn unused_helper() -> int { 5 }
}

enum KIND {
  One,
  Two(int),
}

impl KIND {
  fn unit() -> KIND { KIND.Two(1) }
}

fn start() -> int { NAME.make().x }

fn main() {
  let f = NAME.build
  let v = NAME.make()
  fmt.Println(NAME.get_x(v), f().x, start())
  match KIND.unit() {
    KIND.One => fmt.Println("one"),
    KIND.Two(n) => fmt.Println(n),
  }
}
"#;
    let emit_with = |name: &str, kind: &str| {
        let mut fs = MockFileSystem::new();
        let source = template.replace("NAME", name).replace("KIND", kind);
        fs.add_file(ENTRY_PACKAGE_ID, "main.lis", &source);
        let mut files = compile_project_files(fs, "github.com/user/myproject", false);
        files.sort_by(|a, b| a.name.cmp(&b.name));
        files
            .iter()
            .map(formatted_go)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let upper = emit_with("Zork", "Quux");
    let lower = emit_with("zork", "quux");
    assert_eq!(lower, upper.replace("Zork", "zork").replace("Quux", "quux"));
}

#[test]
fn cross_package_struct_literal_keeps_declared_type_name() {
    let mut fs = MockFileSystem::new();
    fs.add_file("geo", "geo.lis", "pub struct Point_2d { pub x: int }");
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "geo"
import "go:fmt"

fn make() -> geo.Point_2d {
  geo.Point_2d { x: 1 }
}

fn main() {
  fmt.Println(make().x)
}
"#,
    );
    assert_build_snapshot!(fs, "github.com/user/myproject");
}

#[test]
fn cross_package_function_const_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "lib",
        "lib.lis",
        r#"
pub fn double(x: int) -> int { x * 2 }
pub const HANDLER: fn(int) -> int = double
"#,
    );
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        r#"
import "go:fmt"
import "lib"

const A: fn(int) -> int = lib.HANDLER

fn main() {
  let b = lib.HANDLER
  fmt.Println(A(1), b(2))
}
"#,
    );
    let result = compile_check(fs);
    assert!(
        has_code(result.errors(), "infer.const_requires_simple_expression"),
        "expected a function `const` to be rejected: {:?}",
        result.errors()
    );
}

fn entry_codes(analysis: &semantics::Analysis) -> Vec<String> {
    analysis
        .errors()
        .iter()
        .filter_map(|d| d.code_str().map(str::to_string))
        .collect()
}

#[test]
fn script_without_main_rejected() {
    for source in [
        "fn take(t: (int, float64)) -> float64 { t.1 }\n",
        "struct S {}\n\nimpl S {\n  fn main() {}\n}\n",
    ] {
        let mut fs = MockFileSystem::new();
        fs.add_file(ENTRY_PACKAGE_ID, "main.lis", source);
        let codes = entry_codes(&compile_check_script(fs));
        assert_eq!(codes, vec!["infer.missing_main_function"], "{source}");
    }
}

#[test]
fn project_without_main_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn helper() -> int { 1 }\n");
    let codes = entry_codes(&compile_check_project(fs));
    assert_eq!(codes, vec!["infer.missing_main_function"]);
}

#[test]
fn project_main_in_sibling_file_accepted() {
    let mut fs = MockFileSystem::new();
    fs.add_file(ENTRY_PACKAGE_ID, "main.lis", "fn helper() {}\n");
    fs.add_file(ENTRY_PACKAGE_ID, "app.lis", "fn main() { helper() }\n");
    let codes = entry_codes(&compile_check_project(fs));
    assert!(codes.is_empty(), "{codes:?}");
}

#[test]
fn main_signature_follows_go_rules() {
    for source in [
        "pub fn main() {}\n",
        "fn main<T>() {}\n",
        "fn main(x: int) {}\n",
        "fn main() -> int { 1 }\n",
    ] {
        let mut fs = MockFileSystem::new();
        fs.add_file(ENTRY_PACKAGE_ID, "main.lis", source);
        let codes = entry_codes(&compile_check_script(fs));
        assert_eq!(codes, vec!["infer.invalid_main_signature"], "{source}");
    }
}

#[test]
fn method_named_main_is_not_entry_function() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        "struct S {}\n\nimpl S {\n  fn main(self, x: int) -> int { x }\n}\n\nfn main() {\n  let _ = S {}.main(1)\n}\n",
    );
    let codes = entry_codes(&compile_check_script(fs));
    assert!(codes.is_empty(), "{codes:?}");
}

fn parallel_wave_project(package_source: impl Fn(&str) -> String) -> MockFileSystem {
    let packages = ["alpha", "beta", "gamma", "delta"];
    let mut fs = MockFileSystem::new();
    for package in packages {
        fs.add_file(package, "lib.lis", &package_source(package));
    }
    let imports: String = packages
        .iter()
        .map(|package| format!("import \"{package}\"\n"))
        .collect();
    let calls: String = packages
        .iter()
        .map(|package| format!("  let _ = {package}.run()\n"))
        .collect();
    fs.add_file(
        ENTRY_PACKAGE_ID,
        "main.lis",
        &format!("{imports}\nfn main() {{\n{calls}}}\n"),
    );
    fs
}

fn diagnostic_count(analysis: &semantics::Analysis, code: &str) -> usize {
    analysis
        .diagnostics()
        .iter()
        .filter(|d| d.code_str() == Some(code))
        .count()
}

#[test]
fn parallel_inference_keeps_bindings_of_every_package() {
    let fs = parallel_wave_project(|package| {
        format!("pub fn run() -> int {{\n  let unused_{package} = 1\n  2\n}}\n")
    });
    let analysis = compile_check(fs);
    assert_eq!(
        diagnostic_count(&analysis, "lint.unused_variable"),
        4,
        "{:?}",
        analysis.diagnostics().iter().collect::<Vec<_>>()
    );
}

#[test]
fn parallel_inference_keeps_list_facts_of_every_package() {
    let fs = parallel_wave_project(|_| {
        "pub fn run() -> Result<int, string> {\n  let r: Result<int, string> = try {\n    Err(\"no\")?\n  }\n  r\n}\n"
            .to_string()
    });
    let analysis = compile_check(fs);
    assert_eq!(
        diagnostic_count(&analysis, "lint.try_block_no_success_path"),
        4,
        "{:?}",
        analysis.diagnostics().iter().collect::<Vec<_>>()
    );
}

#[test]
fn parallel_inference_reports_uninferred_values_of_every_package() {
    let fs = parallel_wave_project(|package| {
        if package == "alpha" || package == "gamma" {
            "pub fn run() {\n  let _ = Slice.new()\n}\n".to_string()
        } else {
            "pub fn run() {\n  let _x = []\n}\n".to_string()
        }
    });
    let analysis = compile_check(fs);
    assert_eq!(
        (
            diagnostic_count(&analysis, "infer.missing_type_argument"),
            diagnostic_count(&analysis, "infer.type_not_inferred"),
        ),
        (2, 2),
        "{:?}",
        analysis.diagnostics().iter().collect::<Vec<_>>()
    );
}

#[test]
fn parallel_inference_reports_uninferred_bounded_references_of_every_package() {
    let fs = parallel_wave_project(|_| {
        "fn largest<T: Comparable>(a: T, b: T) -> T {\n  if a == b { a } else { b }\n}\n\npub fn run() {\n  let _f = largest\n}\n"
            .to_string()
    });
    let analysis = compile_check(fs);
    assert_eq!(
        diagnostic_count(&analysis, "infer.cannot_infer_bounded_function_reference"),
        4,
        "{:?}",
        analysis.diagnostics().iter().collect::<Vec<_>>()
    );
}

#[test]
fn parallel_inference_keeps_equals_methods_used_by_every_package() {
    let mut fs = parallel_wave_project(|package| {
        let ty = &package[..1].to_uppercase();
        format!("import \"base\"\n\npub fn run() -> base.Eq {{\n  base.{ty} {{}}\n}}\n")
    });
    let types = ["A", "B", "G", "D"];
    let structs: String = types
        .iter()
        .map(|ty| format!("pub struct {ty} {{}}\n\nimpl {ty} {{\n  fn equals(self, other: int) -> bool {{\n    other == 0\n  }}\n}}\n\n"))
        .collect();
    fs.add_file(
        "base",
        "lib.lis",
        &format!("pub interface Eq {{\n  fn equals(other: int) -> bool\n}}\n\n{structs}"),
    );
    let analysis = compile_check(fs);
    assert_eq!(
        diagnostic_count(&analysis, "lint.unused_function"),
        0,
        "{:?}",
        analysis.diagnostics().iter().collect::<Vec<_>>()
    );
}
