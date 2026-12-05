use crate::_harness::emit::emit_with_go_typedefs;
use crate::{assert_emit_snapshot, assert_emit_snapshot_with_go_typedefs};

#[test]
fn embedded_imported_non_stringer_string_method_blocks_shadow() {
    let input = r#"
import "go:example.com/lib"

#[display]
struct D { pub x: int }

struct C {
  embed lib.N,
  embed D,
  pub value: int,
}
"#;
    let typedef = r#"
pub struct N {}

impl N {
  pub fn String(self) -> int
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn import_single() {
    let input = r#"
import "go:io"
import "go:fmt"

fn test() {
  fmt.Print("Using imports")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_multiple() {
    let input = r#"
import "go:io"
import "go:os"
import "go:io/fs"
import "go:fmt"

fn test() {
  fmt.Print("Multiple imports")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_nested_path() {
    let input = r#"
import "internal/api"
import "internal/handlers"
import "go:fmt"

fn test() {
  fmt.Print("Nested path imports")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_deep_nested() {
    let input = r#"
import "internal/services/auth"
import "go:fmt"

fn test() {
  fmt.Print("Deep nested import")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_with_usage() {
    let input = r#"
import "go:io"
import "go:fmt"

fn test() {
  let x = "hello";
  fmt.Print(x)
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_order_preserved() {
    let input = r#"
import "services/billing"
import "services/auth"
import "services/notifications"
import "go:fmt"

fn test() {
  fmt.Print("Import order test")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_named_alias() {
    let input = r#"
import router "go:github.com/gorilla/mux"
import "go:fmt"

fn test() {
  fmt.Print("Named alias import")
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:github.com/gorilla/mux", "")]);
}

#[test]
fn import_blank() {
    let input = r#"
import _ "go:os"
import "go:fmt"

fn test() {
  let _ = fmt.Print("Blank import");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_alias_named_like_a_reserved_package_is_kept_as_written() {
    let input = r#"
import documentation "go:strings"

fn test() -> string {
  documentation.ToUpper("a")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_mixed_aliases() {
    let input = r#"
import mystrings "go:strings"
import _ "go:os"
import "go:fmt"

fn test() {
  let _ = fmt.Print("Mixed alias imports");
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn import_local_with_alias() {
    let input = r#"
import h "utils/helpers"
import "go:fmt"

fn test() {
  fmt.Print("Local package with alias")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn aliased_go_import_preserved_for_unused_type() {
    let input = r#"
import s "go:sync"

struct Wrapper {
  mu: s.Mutex,
}

fn main() {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn aliased_go_import_used_by_enum_layout() {
    let input = r#"
import t "go:time"

enum Event {
  At(t.Time),
  After { delay: t.Duration },
}

fn main() {}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn renamed_param_skips_import_alias_name() {
    let input = r#"
import x_1 "go:fmt"

fn x() -> int { 1 }

fn f(x: int) -> int {
  x_1.Println(x)
  x
}

fn main() {
  let _ = x()
  x_1.Println(f(3))
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_opaque_type_struct_literal() {
    let input = r#"
import "go:sync"

fn test() {
  let mut wg = sync.WaitGroup{}
  wg.Add(1)
  wg.Wait()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_opaque_type_with_internal_pointer_field_struct_literal() {
    let input = r#"
import "go:time"

fn test() -> bool {
  let t = time.Time{}
  t.IsZero()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_partially_hidden_struct_autofill_struct_literal() {
    let input = r#"
import "go:container/ring"

fn test() -> int {
  let r = ring.Ring { Value: 1, .. }
  match assert_type<int>(r.Value) {
    Some(n) => n,
    None => 0,
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_partially_hidden_struct_spread_update_needs_no_curation() {
    let input = r#"
import "go:archive/zip"

fn test(base: zip.File) -> zip.File {
  zip.File { FileHeader: base.FileHeader, ..base }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_struct_with_unexported_embed_autofills() {
    let input = r#"
import "go:runtime"

fn test() {
  let mut p = runtime.Pinner { .. }
  p.Unpin()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_struct_autofill_leaves_omitted_map_field_nil() {
    let input = r#"
import "go:encoding/pem"

fn test() -> string {
  let b = pem.Block { Type: "X", .. }
  match b.Headers {
    Some(headers) => headers["key"],
    None => "",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_struct_map_field_written_through_some() {
    let input = r#"
import "go:encoding/pem"

fn test() -> string {
  let mut headers = Map.new<string, string>()
  headers["key"] = "value"
  let b = pem.Block { Type: "X", Headers: Some(headers), .. }
  match b.Headers {
    Some(h) => h["key"],
    None => "",
  }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_nullable_field_reads_test_nil_in_place() {
    let input = r#"
import "go:net/http"
import "go:net/url"

fn has_user(u: url.URL) -> bool {
  u.User.is_some()
}

fn path_of(r: Ref<http.Request>) -> string {
  let Some(u) = r.URL else { return "" }
  u.Path
}

fn set_auth(req: mut Ref<http.Request>, auth: string) {
  if let Some(h) = req.Header {
    let mut h = h
    h.Set("Authorization", auth)
  }
}

fn close_body(resp: Ref<http.Response>) {
  if let Some(body) = resp.Body {
    let _ = body.Close()
  }
}
"#;
    assert_emit_snapshot!(input);
}

const NULLABLE_VARS_TYPEDEF: &str = r#"
import "go:io"

pub struct E { pub Msg: string }

pub var Output: Option<io.Writer>
pub var Target: Option<mut Ref<E>>

pub fn Use(w: Option<io.Writer>)
pub fn Inspect(e: Option<mut Ref<E>>)
pub fn Bump(n: Option<int>)
pub fn Scan(w: Option<Ref<Slice<Option<io.Writer>>>>)

pub struct Holder {
  pub Next: Option<mut Ref<E>>,
  pub Count: Option<int>,
  pub Writers: Option<Ref<Slice<Option<io.Writer>>>>,
}
"#;

#[test]
fn go_nullable_var_reads_bridge_to_option() {
    let input = r#"
import "go:example.com/vars"

fn has_output() -> bool {
  vars.Output.is_some()
}

fn message() -> string {
  match vars.Target {
    Some(e) => e.Msg,
    None => "none",
  }
}

fn has_target() -> bool {
  let target = vars.Target
  target.is_some()
}

fn parenthesized() -> bool {
  match (vars.Target) {
    Some(_) => true,
    None => false,
  }
}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[("go:example.com/vars", NULLABLE_VARS_TYPEDEF)]
    );
}

#[test]
fn go_nullable_var_read_imports_its_package() {
    let input = r#"
import "go:example.com/vars"

fn has_output() -> bool {
  let output = vars.Output
  output.is_some()
}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[("go:example.com/vars", NULLABLE_VARS_TYPEDEF)]
    );
}

#[test]
fn go_nullable_var_writes_unwrap_option() {
    let input = r#"
import "go:example.com/vars"

fn clear() {
  vars.Output = None
}

fn set(e: mut Ref<vars.E>) {
  vars.Target = Some(e)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[("go:example.com/vars", NULLABLE_VARS_TYPEDEF)]
    );
}

#[test]
fn go_nullable_slots_pass_to_go_parameters() {
    let input = r#"
import "go:example.com/vars"
import "go:io"

fn forward() {
  vars.Inspect(vars.Target)
}

fn forward_parenthesized() {
  vars.Inspect((vars.Target))
}

fn forward_field(h: mut Ref<vars.Holder>) {
  vars.Inspect(h.Next)
}

fn forward_pointer_to_value(h: mut Ref<vars.Holder>) {
  vars.Bump(h.Count)
}

fn forward_nested_interface(h: Ref<vars.Holder>) {
  vars.Scan(h.Writers)
}

fn forward_interface() {
  vars.Use(vars.Output)
}

fn takes(w: Option<io.Writer>) -> bool {
  w.is_some()
}

fn forward_to_lisette() -> bool {
  takes(vars.Output)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[("go:example.com/vars", NULLABLE_VARS_TYPEDEF)]
    );
}

#[test]
fn go_struct_autofill_writes_omitted_named_map_field() {
    let input = r#"
import "go:net/url"

struct Wrapper { values: mut url.Values }

fn test() -> string {
  let mut w = Wrapper { .. }
  w.values.Add("key", "value")
  w.values.Get("key")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_named_map_type_autofill_emits_empty_go_literal() {
    let input = r#"
import "go:net/url"

fn test() -> string {
  let mut v = url.Values{..}
  v.Add("key", "value")
  v.Get("key")
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_named_scalar_type_autofill_emits_conversion() {
    let input = r#"
import "go:time"

fn test() -> string {
  time.Duration{..}.String()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_named_slice_type_autofill_emits_nil_conversion() {
    let input = r#"
import "go:sort"

fn test() -> int {
  sort.StringSlice{..}.Len()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_chained_named_type_autofill_peels_to_its_go_underlying() {
    let input = r#"
import "go:example.com/lib"

fn index() -> lib.Index {
  lib.Index{..}
}

fn tally() -> lib.Tally {
  lib.Tally{..}
}

fn roster() -> lib.Roster {
  lib.Roster{..}
}
"#;
    let typedef = r#"
pub struct Table(mut Map<string, int>)

pub struct Index(mut Table)

pub struct Count(int64)

pub struct Tally(Count)

pub struct Names(mut Slice<string>)

pub struct Roster(mut Names)
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn go_opaque_type_autofill_spread() {
    let input = r#"
import "go:sync"

fn test() {
  let mut wg = sync.WaitGroup { .. }
  wg.Add(1)
  wg.Wait()
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lisette_struct_with_go_imported_field_autofills() {
    let input = r#"
import "go:net/http"

struct Wrapper { srv: http.Server }

fn test() -> Wrapper {
  Wrapper { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lisette_struct_with_go_named_scalar_autofills() {
    let input = r#"
import "go:time"

struct Wrapper { d: time.Duration }

fn test() -> Wrapper {
  Wrapper { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lisette_struct_with_go_named_slice_autofills_to_nil() {
    let input = r#"
import "go:sort"

struct Wrapper { s: mut sort.StringSlice }

fn test() -> Wrapper {
  Wrapper { .. }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn lisette_struct_with_go_interface_field_emits() {
    let input = r#"
import "go:context"

struct Wrapper { ctx: context.Context }

fn test() -> Wrapper {
  Wrapper { ctx: context.Background() }
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn go_underscored_type_and_field_names_stay_verbatim() {
    let input = r#"
import "go:example.com/lib"

fn test() -> int {
  let mut s = lib.Stat_t{..}
  s.Pad_cgo_0 = 1
  let t = lib.Stat_t{ Pad_cgo_0: s.Pad_cgo_0, .. }
  t.Pad_cgo_0
}
"#;
    let typedef = r#"
pub struct Stat_t {
  pub Pad_cgo_0: int,
  pub Size: int,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn third_party_go_import_path_emitted_in_full() {
    let input = r#"
import "go:github.com/bwmarrin/discordgo"

fn session() -> discordgo.Session {
  discordgo.Session{}
}
"#;
    let typedef = r#"
pub struct Session {}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:github.com/bwmarrin/discordgo", typedef)]);
}

#[test]
fn third_party_go_type_uses_short_package_qualifier() {
    let input = r#"
import "go:github.com/bwmarrin/discordgo"

fn make() -> Ref<discordgo.Session> {
  &discordgo.Session{}
}
"#;
    let typedef = r#"
pub struct Session {}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:github.com/bwmarrin/discordgo", typedef)]);
}

#[test]
fn versioned_go_module_uses_package_directive_as_alias() {
    let input = r#"
import "go:example.com/bubbletea/v2"

fn make() -> Ref<tea.Program> {
  &tea.Program{}
}
"#;
    let typedef = r#"// Package: tea

pub struct Program {}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/bubbletea/v2", typedef)]);
}

#[test]
fn two_versioned_packages_with_distinct_package_names_coexist() {
    let input = r#"
import "go:example.com/bubbletea/v2"
import "go:example.com/lipgloss/v2"

fn make() -> Ref<tea.Program> {
  let _ = lipgloss.Style{}
  &tea.Program{}
}
"#;
    let tea_typedef = r#"// Package: tea

pub struct Program {}
"#;
    let lipgloss_typedef = r#"// Package: lipgloss

pub struct Style {}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[
            ("go:example.com/bubbletea/v2", tea_typedef),
            ("go:example.com/lipgloss/v2", lipgloss_typedef),
        ]
    );
}

#[test]
fn distinct_versioned_packages_do_not_falsely_collide() {
    let sdp = r#"
pub struct SessionDescription {}
"#;
    let dtls = r#"
pub struct Config {}
"#;
    let input = r#"
import "go:example.com/sdp/v3"
import "go:example.com/dtls/v3"

fn make() {
  let _ = sdp.SessionDescription {}
  let _ = dtls.Config {}
}
"#;
    let result = emit_with_go_typedefs(
        input,
        &[
            ("go:example.com/sdp/v3", sdp),
            ("go:example.com/dtls/v3", dtls),
        ],
    );
    assert!(
        !result.files.is_empty(),
        "distinct `/v3` packages must emit successfully"
    );
}

#[test]
fn go_type_uses_declared_package_name_not_path_segment() {
    let input = r#"
import "go:example.com/ultraviolet"

fn handle(_msg: uv.Event) {
}
"#;
    let typedef = r#"// Package: uv

pub struct Event {}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/ultraviolet", typedef)]);
}

#[test]
fn transitive_go_import_uses_declared_package_name() {
    let input = r#"
import "go:example.com/bubbletea"

struct Model {}

impl Model {
  fn Init(self: Model) -> tea.Cmd {
    || ()
  }
}
"#;
    let tea_typedef = r#"// Package: tea

import "go:example.com/ultraviolet"

pub type Cmd = fn() -> uv.Event
"#;
    let uv_typedef = r#"// Package: uv

pub interface Event {}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[
            ("go:example.com/ultraviolet", uv_typedef),
            ("go:example.com/bubbletea", tea_typedef),
        ]
    );
}

#[test]
fn go_imported_const_underscore_preserved() {
    let input = r#"
import "go:example.com/grpc_health_v1"

fn main() {
  let _ = grpc_health_v1.HealthCheckResponse_SERVING
}
"#;
    let typedef = r#"
pub const HealthCheckResponse_SERVING: int = 1
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/grpc_health_v1", typedef)]);
}

#[test]
fn package_local_option_alias_does_not_collide_with_prelude_option() {
    // Regression: a Go module that declares its own `type Option = ...`
    // (e.g. the functional-options pattern) would trip `Type::is_option`
    // because it compared unqualified tails, causing an ICE in the emit
    // phase when the package-local Option was treated as prelude.Option.
    let input = r#"
import "go:example.com/validator"

fn test() {
  let _ = validator.WithOption()
}
"#;
    let typedef = r#"
pub struct Validate {}

pub type Option = fn(Ref<Validate>) -> ()

pub fn WithOption() -> Option
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/validator", typedef)]);
}

#[test]
fn import_filter_ignores_package_alias_in_string_literal() {
    let input = r#"
import "go:fmt"
import "go:example.com/lib"

fn test() {
  let s: lib.IntSlice = [1]
  fmt.Println("lib.", s[0])
}
"#;
    let typedef = r#"
pub type IntSlice = Slice<int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn import_filter_handles_apostrophe_in_doc_comments() {
    let input = r#"
import "go:fmt"
import "go:example.com/lib"

/// Doesn't do much.
pub fn first() {
  fmt.Println(lib.Value)
}

/// Doesn't do much either.
pub fn second() {
  fmt.Println("done")
}
"#;
    let typedef = r#"
pub const Value: int = 1
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/lib", typedef)]);
}

#[test]
fn gopkg_in_dotted_version_path_resolves_package() {
    let input = r#"
import "go:gopkg.in/yaml.v3"

fn test() {
  let _ = yaml.Decoder{}
}
"#;
    let typedef = r#"// Package: yaml

pub struct Decoder {}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:gopkg.in/yaml.v3", typedef)]);
}

#[test]
fn gopkg_in_package_const_access_emits_correct_qualifier() {
    let input = r#"
import "go:gopkg.in/yaml.v3"

fn test() {
  let _ = yaml.ScalarNode
}
"#;
    let typedef = r#"// Package: yaml

pub struct Kind(uint32)
pub const ScalarNode: Kind = 8
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:gopkg.in/yaml.v3", typedef)]);
}

#[test]
fn gopkg_in_instance_method_emits_correct_qualifier() {
    let input = r#"
import "go:gopkg.in/yaml.v3"

fn test() {
  let mut d = yaml.Decoder{}
  d.KnownFields(true)
}
"#;
    let typedef = r#"// Package: yaml

pub struct Decoder {}

impl Decoder {
  pub fn KnownFields(self: Ref<Decoder>, enable: bool)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:gopkg.in/yaml.v3", typedef)]);
}

#[test]
fn gopkg_in_struct_pattern_match_emits_correct_qualifier() {
    let input = r#"
import "go:gopkg.in/yaml.v3"

fn describe(e: yaml.TypeError) -> int {
  match e {
    yaml.TypeError { Errors: errs } => errs.length(),
  }
}
"#;
    let typedef = r#"// Package: yaml

pub struct TypeError {
  pub Errors: Slice<string>,
}
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:gopkg.in/yaml.v3", typedef)]);
}

#[test]
fn cross_package_non_generic_alias_call_emits_without_type_args() {
    let input = r#"
import "go:example.com/cli"

fn make() -> Ref<cli.StringFlag> {
  &cli.StringFlag { Name: "n", Value: "v", .. }
}
"#;
    let typedef = r#"
pub struct FlagBase<T, C> {
  pub Name: string,
  pub Value: T,
  pub Config: C,
}

pub type StringFlag = FlagBase<string, int>
"#;
    assert_emit_snapshot_with_go_typedefs!(input, &[("go:example.com/cli", typedef)]);
}

#[test]
fn assigning_a_go_package_variable_imports_the_package() {
    let input = r#"
import "go:os"

fn main() {
  os.Args = ["a"]
}
"#;
    assert_emit_snapshot!(input);
}

#[test]
fn unread_payload_type_does_not_import_its_package() {
    let input = r#"
import "go:net/http"
import "go:time"

fn main() {
  let r: Result<time.Time, error> = http.ParseTime("Mon, 02 Jan 2006 15:04:05 GMT")
  if !r.is_ok() { panic("parse failed") }
}
"#;
    assert_emit_snapshot!(input);
}

const UNDERSCORE_METHOD_TYPEDEF: &str = r#"
pub struct Msg {}

impl Msg {
  pub fn XXX_Size(self) -> int
  pub fn Reset(self: Ref<Msg>)
}

pub fn New() -> Ref<Msg>
"#;

#[test]
fn go_method_with_underscore_name_keeps_its_name() {
    let input = r#"
import pb "go:example.com/pb"

fn sizes() -> int {
  let m = pb.New()
  let f = pb.Msg.XXX_Size
  let g = m.XXX_Size
  let reset = m.Reset
  reset()
  f(m.*) + g() + m.XXX_Size()
}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[("go:example.com/pb", UNDERSCORE_METHOD_TYPEDEF)]
    );
}

#[test]
fn go_method_with_underscore_name_satisfies_interface() {
    let input = r#"
import pb "go:example.com/pb"

interface Sized {
  fn XXX_Size() -> int
}

fn measure(s: Sized) -> int { s.XXX_Size() }

fn sizes() -> int {
  let m = pb.New()
  measure(m.*)
}
"#;
    assert_emit_snapshot_with_go_typedefs!(
        input,
        &[("go:example.com/pb", UNDERSCORE_METHOD_TYPEDEF)]
    );
}

#[test]
fn import_alias_is_reserved_before_loop_names() {
    let input = r#"
import "go:fmt"
import i "go:strings"

fn f(s: string) {
  for b in s.bytes() {
    fmt.Println(i.ToUpper("x"), b)
  }
}

fn main() { }
"#;
    assert_emit_snapshot!(input);
}
