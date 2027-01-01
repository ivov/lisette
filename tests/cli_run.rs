#![expect(clippy::print_stderr)]

#[expect(clippy::allow_attributes)]
#[allow(dead_code, unused_imports)]
mod _harness;
#[cfg(unix)]
#[path = "cli_run/signals.rs"]
mod signals;

use _harness::go::go_available;
use std::env;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::process::Output;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn scaffold_marker_project(root: &Path) -> (PathBuf, PathBuf) {
    let project = root.join("proj");
    let invocation = root.join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"cwdprobe\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"
import "go:os"

fn main() {
  match os.ReadFile("lis-run-cwd-marker") {
    Ok(_) => fmt.Println("FOUND_MARKER"),
    Err(_) => fmt.Println("NO_MARKER"),
  }
}
"#,
    )
    .unwrap();

    fs::write(invocation.join("lis-run-cwd-marker"), "ok").unwrap();

    (project, invocation)
}

fn lis_run(project: &Path, invocation: &Path, extra: &[&str]) -> Output {
    let manifest = repo().join("Cargo.toml");
    let mut cmd = Command::new("cargo");
    cmd.args(["run", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", "lisette", "--", "run"])
        .arg(project)
        .args(extra)
        .current_dir(invocation)
        .env("NO_COLOR", "1");
    cmd.output().expect("failed to invoke lisette")
}

fn lis(project: &Path, subcommand: &str) -> Output {
    let manifest = repo().join("Cargo.toml");
    Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", "lisette", "--", subcommand])
        .arg(project)
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to invoke lisette")
}

fn lis_check_fix(project: &Path, flags: &[&str]) -> Output {
    let manifest = repo().join("Cargo.toml");
    Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", "lisette", "--", "check", "--fix"])
        .args(flags)
        .arg(project)
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to invoke lisette")
}

#[test]
fn unreachable_partial_err_through_go_interface() {
    if !go_available() {
        eprintln!("skipping unreachable_partial_err_through_go_interface: `go` not found");
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let source = scratch.path().join("interface.lis");
    fs::write(
        &source,
        r#"
import "go:io"
import "go:fmt"

struct FailingWriter {}
impl FailingWriter {
  fn Write(self, _data: Slice<byte>) -> Partial<int, error> {
    let _ = fmt.Println("WRITE")
    Partial.Err(io.EOF)
  }
}

fn via_interface(w: io.Writer) {
  if let Partial.Err(_) = w.Write([1]) {
    panic("Err reached through Go interface")
  } else {
    let _ = fmt.Println("ELSE")
  }
}

fn main() { via_interface(FailingWriter {}) }
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "WRITE\nELSE");
}

#[test]
fn lowered_partial_both_preserves_argument_order() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("partial_order.lis");
    fs::write(
        &source,
        include_str!("fast_suite/spec/build/partial_both_order.lis"),
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "first\nsecond");
}

#[test]
fn reference_field_assignment_keeps_order_with_writes_and_rebinds() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("reference_assignment.lis");
    fs::write(
        &source,
        r#"import "go:fmt"

struct Ctx { n: int, log: Slice<string> }

fn touch(ctx: mut Ref<Ctx>) -> int {
  ctx.log = ctx.log.append("touch")
  ctx.n = 1
  2
}

fn writes_in_call(ctx: mut Ref<Ctx>) {
  ctx.n = touch(ctx)
}

fn closure_rebinds(a: mut Ref<Ctx>, b: mut Ref<Ctx>) {
  let mut r = a
  let swap = || -> int { r = b; 3 }
  r.n = swap()
}

fn main() {
  let mut e = Ctx { n: 0, log: [] }
  writes_in_call(&e)
  fmt.Println(e.n, e.log)
  let mut x = Ctx { n: 0, log: [] }
  let mut y = Ctx { n: 0, log: [] }
  closure_rebinds(&x, &y)
  fmt.Println(x.n, y.n)
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "2 [touch]\n3 0");
}

#[test]
fn range_bound_through_reference_reads_length_once() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("range_bound.lis");
    fs::write(
        &source,
        r#"import "go:fmt"

fn count(xs: mut Ref<mut Slice<int>>) -> int {
  let mut iterations = 0
  for _i in 1..xs.length() {
    iterations += 1
    xs.* = []
  }
  iterations
}

fn count_alias() -> int {
  let mut s = [1, 2, 3, 4]
  let p = &s
  let clear = || { s = [] }
  let mut iterations = 0
  for _i in 1..p.length() {
    iterations += 1
    clear()
  }
  iterations
}

fn main() {
  let mut s = [1, 2, 3, 4]
  fmt.Println(count(&s))
  fmt.Println(count_alias())
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "3\n3");
}

const STRENGTHENED_IMPL_BOX: &str = r#"
pub struct Box<T: Comparable> { pub items: Slice<T> }

impl<T: Ordered> Box<T> {
  pub fn equals(self, other: Box<T>) -> bool {
    self.items.equals(other.items)
  }
}
"#;

const CONSTRAINED_MAP_BOX: &str = r#"
pub struct Box<T: Comparable> { pub values: Map<T, int> }
"#;

const UNBOUNDED_WRAP: &str = r#"
import "box"

pub struct Wrap<T> { pub value: box.Box<T> }
"#;

fn assert_rejected_at_check(output: &Output, expected: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "expected a checker rejection:\nstdout: {stdout}\nstderr: {stderr}"
    );
    let combined = format!("{stdout}{stderr}");
    assert!(
        combined.contains(expected),
        "expected `{expected}` at check, got:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        !combined.contains("invalid operation"),
        "reached Go build instead of rejecting at check:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn parallel_strengthened_impl_bound_rejected() {
    if !go_available() {
        eprintln!("skipping parallel_strengthened_impl_bound_rejected: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/box")).unwrap();
    for pad in ["a", "b", "c"] {
        fs::create_dir_all(project.join("src").join(pad)).unwrap();
        fs::write(
            project.join("src").join(pad).join(format!("{pad}.lis")),
            "pub fn ping() -> int { 1 }\n",
        )
        .unwrap();
    }
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/eqpar\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/box/box.lis"), STRENGTHENED_IMPL_BOX).unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "box"
import "a"
import "b"
import "c"

fn main() {
  let _ = a.ping()
  let _ = b.ping()
  let _ = c.ping()
  let _ = box.Box { items: [1] }
}
"#,
    )
    .unwrap();

    assert_rejected_at_check(
        &lis(&project, "check"),
        "`impl` cannot strengthen receiver bounds",
    );
}

#[test]
fn cached_constrained_type_rejects_unbounded_argument() {
    if !go_available() {
        eprintln!("skipping cached_constrained_type_rejects_unbounded_argument: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/box")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/eqcache\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/box/box.lis"), CONSTRAINED_MAP_BOX).unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"box\"\n\nfn main() {\n  let _ = box.Box { values: Map.new<int, int>() }\n}\n",
    )
    .unwrap();

    let first = lis(&project, "run");
    assert!(
        first.status.success(),
        "first run should cache `box`:\nstderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );

    fs::create_dir_all(project.join("src/wrap")).unwrap();
    fs::write(project.join("src/wrap/wrap.lis"), UNBOUNDED_WRAP).unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "wrap"

fn main() {
  let _ = 1
}
"#,
    )
    .unwrap();

    assert_rejected_at_check(&lis(&project, "check"), "Missing bound on type parameter");
}

#[test]
fn cached_unannotated_const_keeps_its_type() {
    if !go_available() {
        eprintln!("skipping cached_unannotated_const_keeps_its_type: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/a")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"constcache\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/a/a.lis"),
        "pub const K: int = 4\npub const B = K == 4\npub const J = K * 2 + 1\n",
    )
    .unwrap();
    let main = |n: u8| {
        format!(
            "import \"go:fmt\"\nimport \"a\"\n\nconst C = a.B\n\nfn main() {{\n  fmt.Println(C, a.J << 1, {n})\n}}\n"
        )
    };

    fs::write(project.join("src/main.lis"), main(1)).unwrap();
    let first = lis(&project, "run");
    assert!(
        first.status.success(),
        "first run should cache `a`:\nstderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let cached = fs::read_dir(project.join("target/.lisette/cache"))
        .unwrap()
        .any(|entry| entry.unwrap().path().join("a.cache").exists());
    assert!(cached, "first run should write the cache of `a`");

    fs::write(project.join("src/main.lis"), main(2)).unwrap();
    let second = lis(&project, "run");
    assert!(
        second.status.success(),
        "second run should read `a` from the cache:\nstderr: {}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&second.stdout).trim(), "true 18 2");
}

#[test]
fn growing_circular_alias_rejected_at_check() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"growingalias\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"type A<T> = Option<A<Option<T>>>
type M = Map<A<int>, int>

fn main() {}
"#,
    )
    .unwrap();

    assert_rejected_at_check(&lis(&project, "check"), "Circular type alias");
}

#[test]
fn cached_aliased_interface_bound_keeps_its_identity() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/constraints")).unwrap();
    fs::create_dir_all(project.join("src/box")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/boundcache\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/constraints/constraints.lis"),
        "pub interface Parent<T> {\n  fn value() -> T\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/box/box.lis"),
        "import c \"constraints\"\n\npub interface Box<T: c.Parent<string>> {}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"box\"\n\nfn main() {}\n",
    )
    .unwrap();

    let first = lis(&project, "check");
    assert!(
        first.status.success(),
        "first check should cache `box`:\nstderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );

    fs::create_dir_all(project.join("src/wrap")).unwrap();
    fs::write(
        project.join("src/wrap/wrap.lis"),
        r#"import "box"
import c "constraints"

pub interface Wrap<U: box.Box<T>, T: c.Parent<string>> {}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"wrap\"\n\nfn main() {}\n",
    )
    .unwrap();

    let matching = lis(&project, "check");
    assert!(
        matching.status.success(),
        "matching imported bounds should pass after a cache hit:\nstderr: {}",
        String::from_utf8_lossy(&matching.stderr)
    );

    fs::write(
        project.join("src/wrap/wrap.lis"),
        r#"import "box"
import c "constraints"

pub interface Wrap<U: box.Box<T>, T: c.Parent<int>> {}
"#,
    )
    .unwrap();
    assert_rejected_at_check(&lis(&project, "check"), "Missing bound on type parameter");
}

#[test]
fn cached_public_bound_can_reference_private_interface() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/box")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/privatebound\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/box/box.lis"),
        r#"interface Hidden {
  fn show() -> string
}

pub interface Box<T: Hidden> {}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"box\"\n\nfn main() {}\n",
    )
    .unwrap();

    let first = lis(&project, "check");
    assert!(
        first.status.success(),
        "first check should succeed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&first.stdout),
        String::from_utf8_lossy(&first.stderr)
    );

    let second = lis(&project, "check");
    assert!(
        second.status.success(),
        "cached check should succeed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&second.stdout),
        String::from_utf8_lossy(&second.stderr)
    );

    fs::create_dir_all(project.join("src/wrap")).unwrap();
    fs::write(
        project.join("src/wrap/wrap.lis"),
        r#"import "box"

struct Plain {}

pub interface Wrap<T: box.Box<Plain>> {}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"wrap\"\n\nfn main() {}\n",
    )
    .unwrap();
    assert_rejected_at_check(&lis(&project, "check"), "does not implement");
}

#[test]
fn cached_public_function_bound_can_reference_private_interface() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/api")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/privatefunctionbound\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/api/api.lis"),
        r#"interface Hidden {
  fn show() -> string
}

pub fn use<T: Hidden>(_value: T) {}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"api\"\n\nfn main() {}\n",
    )
    .unwrap();

    let first = lis(&project, "check");
    assert!(
        first.status.success(),
        "first check should cache `api`:\nstderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );

    fs::create_dir_all(project.join("src/use_api")).unwrap();
    fs::write(
        project.join("src/use_api/use_api.lis"),
        r#"import "api"

struct Plain {}

pub fn call() {
  api.use(Plain {})
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"use_api\"\n\nfn main() {}\n",
    )
    .unwrap();

    assert_rejected_at_check(&lis(&project, "check"), "does not implement");
}

#[test]
fn cached_public_interface_can_embed_private_parent() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/api")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/privateparent\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/api/api.lis"),
        r#"interface Hidden {
  fn show() -> string
}

pub interface Public {
  embed Hidden
}

pub fn use(_value: Public) {}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"api\"\n\nfn main() {}\n",
    )
    .unwrap();

    let first = lis(&project, "check");
    assert!(
        first.status.success(),
        "first check should cache `api`:\nstderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );

    fs::create_dir_all(project.join("src/use_api")).unwrap();
    fs::write(
        project.join("src/use_api/use_api.lis"),
        r#"import "api"

struct Plain {}

pub fn call() {
  api.use(Plain {})
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"use_api\"\n\nfn main() {}\n",
    )
    .unwrap();

    assert_rejected_at_check(&lis(&project, "check"), "does not implement");
}

#[test]
fn cached_package_rechecks_conformance_when_exported_method_names_change() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/r")).unwrap();
    fs::create_dir_all(project.join("src/q")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/methodnames\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/r/r.lis"),
        "interface G { fn get() -> int }\n\npub fn use_it(g: G) -> int { g.get() }\n",
    )
    .unwrap();
    fs::write(
        project.join("src/q/q.lis"),
        r#"import "r"

struct T { v: int }

impl T {
  fn get(self) -> int { self.v }
}

pub fn run() -> int { r.use_it(T { v: 1 }) }
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"
import "q"

pub interface Unrelated { fn get() -> int }

fn main() { fmt.Println(q.run()) }
"#,
    )
    .unwrap();

    let first = lis(&project, "check");
    assert!(
        first.status.success(),
        "first check should cache `q`:\nstderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let cached = fs::read_dir(project.join("target/.lisette/cache"))
        .unwrap()
        .any(|entry| entry.unwrap().path().join("q.cache").exists());
    assert!(cached, "first check should write the cache of `q`");

    fs::write(
        project.join("src/main.lis"),
        "import \"go:fmt\"\nimport \"q\"\n\nfn main() { fmt.Println(q.run()) }\n",
    )
    .unwrap();

    assert_rejected_at_check(
        &lis(&project, "check"),
        "add `pub` to the private method `get`",
    );
}

#[test]
fn parallel_registration_validates_bounds_with_dependency_ufcs_methods() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    for package in ["dep", "use_a", "use_b"] {
        fs::create_dir_all(project.join("src").join(package)).unwrap();
    }
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/parallelbounds\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/dep/dep.lis"),
        r#"pub struct Box<T> {
  pub value: T
}

impl Box<int> {
  pub fn show(self) -> string { "box" }
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/use_a/use_a.lis"),
        r#"import "dep"

pub interface Shower {
  fn show() -> string
}

pub interface Need<T: Shower> {}

pub interface Uses<T: Need<dep.Box<int>>> {}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/use_b/use_b.lis"),
        r#"import "dep"

pub struct Keep {
  pub value: dep.Box<int>
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"use_a\"\nimport \"use_b\"\n\nfn main() {}\n",
    )
    .unwrap();

    assert_rejected_at_check(
        &lis(&project, "check"),
        "Specialized impl cannot satisfy interface",
    );
}

#[test]
fn imported_weaker_interface_bound_equals_accepted() {
    if !go_available() {
        eprintln!("skipping imported_weaker_interface_bound_equals_accepted: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/iface")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/iface_bound\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/iface/iface.lis"),
        r#"pub interface Parent {
  fn p()
}

pub interface Child {
  embed Parent

  fn c()
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "iface"

#[equality]
struct Box<T: iface.Child> { value: T }

impl<T: iface.Parent> Box<T> {
  fn equals(self, other: Box<T>) -> bool {
    true
  }
}

fn main() {}
"#,
    )
    .unwrap();

    let output = lis(&project, "check");
    assert!(
        output.status.success(),
        "imported weaker interface bound should be accepted:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
#[test]
fn invalid_text_argument_is_a_usage_error() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let manifest = repo().join("Cargo.toml");
    let language_project = repo().join("tests/cli_language/project");
    let bad = OsStr::from_bytes(b"main\xff.lis");

    let invocations: [&[&OsStr]; 3] = [
        &[bad],
        &[OsStr::new("check"), language_project.as_os_str(), bad],
        &[OsStr::new("--version"), bad],
    ];

    for extra in invocations {
        let output = Command::new("cargo")
            .args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest)
            .args(["-p", "lisette", "--"])
            .args(extra)
            .env("NO_COLOR", "1")
            .output()
            .expect("failed to invoke lisette");
        let stderr = String::from_utf8_lossy(&output.stderr);

        assert_eq!(
            output.status.code(),
            Some(1),
            "{extra:?}: an argument that is not valid text must exit 1:\nstderr: {stderr}"
        );
        assert!(
            !stderr.contains("INTERNAL COMPILER ERROR"),
            "{extra:?}: an argument that is not valid text must not report a compiler bug:\nstderr: {stderr}"
        );
        assert!(
            stderr.contains("`main\u{FFFD}.lis` is not valid text"),
            "{extra:?}: the error must name the argument:\nstderr: {stderr}"
        );
    }
}

#[test]
fn test_wrapper_for_function_named_t_builds_and_runs() {
    if !go_available() {
        eprintln!("skipping test_wrapper_for_function_named_t_builds_and_runs: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/tcollide\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), "fn main() {}\n").unwrap();
    fs::write(project.join("src/probe.test.lis"), "#[test]\nfn t() {}\n").unwrap();

    let output = lis(&project, "test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(
        output.status.success(),
        "a #[test] function named `t` must build and run:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        !combined.contains("is not a function"),
        "the wrapper's *testing.T handle must not shadow `func t`:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_executes_binary_in_invocation_cwd() {
    if !go_available() {
        eprintln!("skipping run_executes_binary_in_invocation_cwd: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let (project, invocation) = scaffold_marker_project(scratch.path());

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("FOUND_MARKER"),
        "program did not resolve a relative path against the invocation cwd:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_forwards_go_flags() {
    if !go_available() {
        eprintln!("skipping run_forwards_go_flags: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let (project, invocation) = scaffold_marker_project(scratch.path());

    let output = lis_run(&project, &invocation, &["--go-flags", "-trimpath"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run --go-flags -trimpath failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("FOUND_MARKER"),
        "program output unexpected with --go-flags:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_bounded_generic_reference_params_keep_their_pointer() {
    assert_generic_program_runs(
        r#"import "go:fmt"

interface Speaker {
  fn speak() -> string
}

interface Counter {
  fn increment()
}

struct Person { name: string }

impl Person {
  fn speak(self) -> string { self.name }
}

struct Hits { total: int }

impl Hits {
  fn increment(self: mut Ref<Hits>) {
    self.total += 1
  }
}

fn store_if_new<T: Comparable>(slot: mut Ref<T>, value: T) -> bool {
  if slot.* == value {
    return false
  }
  slot.* = value
  true
}

fn read_speaker<T: Speaker>(slot: Ref<T>) -> T {
  let _ = slot.speak()
  slot.*
}

fn copy_over<T: Speaker>(dst: mut Ref<T>, src: Ref<T>) -> string {
  dst.* = src.*
  dst.speak()
}

fn increment_all<T: Counter>(items: Slice<T>) {
  for item in items {
    item.increment()
  }
}

fn main() {
  let mut count = 7
  let replaced = store_if_new(&count, 1)
  let mut a = Person { name: "a" }
  let b = Person { name: "b" }
  let copied = copy_over(&a, &b)
  let mut home = Hits { total: 0 }
  let mut away = Hits { total: 3 }
  increment_all([&home, &away])
  fmt.Println(count, replaced, copied, read_speaker(&a).speak(), home.total, away.total)
}
"#,
        "1 true b b 1 4",
    );
}

#[test]
fn run_bounded_generic_reference_dereferences_the_type_parameter() {
    assert_generic_program_runs(
        r#"import "go:fmt"

interface Speaker {
  fn speak() -> string
}

struct Person { name: string }

impl Person {
  fn speak(self) -> string { self.name }
}

fn pick<T: Speaker>(a: Ref<T>, b: T) -> string {
  a.speak() + b.speak()
}

fn take<T: Speaker>(a: Ref<T>) -> T {
  a.*
}

fn first<T: Speaker>(xs: Slice<Ref<T>>) -> string {
  xs[0].speak()
}

fn main() {
  let p = Person { name: "a" }
  let q = Person { name: "b" }
  fmt.Println(pick(&p, q), take(&p).speak(), first([&p]))
}
"#,
        "ab a a",
    );
}

#[test]
fn run_bounded_generics_compose_across_calls_and_values() {
    assert_generic_program_runs(
        r#"
import "go:fmt"

interface Speaker { fn speak() -> string }
interface Voice { fn speak() -> string }
struct Person { name: string }
impl Person { fn speak(self) -> string { self.name } }

fn show<T: Speaker>(slot: Ref<T>) -> string { slot.speak() }
fn pick<T: Speaker, U>(slot: Ref<T>, value: U) -> U {
  let _ = slot.speak()
  value
}
fn empty<T: Speaker, U>(slot: Ref<T>) -> Slice<U> {
  let _ = slot.speak()
  []
}
fn invoke<T>(f: fn(Ref<T>) -> string, slot: Ref<T>) -> string { f(slot) }
fn identity<T>(value: T) -> T { value }
fn copy_and_show<T: Speaker>(slot: Ref<T>) -> string {
  let copy = slot.*
  let reference = &copy
  let refs: Slice<Ref<T>> = [identity(reference)]
  let inferred = show
  let annotated: fn(Ref<T>) -> string = show
  let speaker = reference.* as Voice
  inferred(refs[0]) + invoke(annotated, reference) + speaker.speak()
}

interface Bumper { fn bump() }
struct Counter { n: int }
impl Counter { fn bump(self) { let _ = self.n } }
fn use_bound<T: Bumper, U>(slot: Ref<T>, value: U) -> U { slot.bump(); value }

interface Container<V: Speaker> { fn count() -> int }
struct Basket {}
impl Basket { fn count(self) -> int { 1 } }
fn dependent<T: Speaker, U: Container<T>>(slot: Ref<T>, basket: U) -> string {
  let _ = basket.count()
  slot.speak()
}

fn main() {
  let p = Person { name: "p" }
  let xs: Slice<int> = empty(&p)
  let c = Counter { n: 3 }
  let inferred = use_bound(&c, c)
  let explicit = use_bound<Counter, Counter>(&c, c)
  fmt.Println(pick<Person, int>(&p, 7), xs.length(), copy_and_show(&p), inferred.n, explicit.n, dependent(&p, Basket {}))
}
"#,
        "7 0 ppp 3 3 p",
    );
}

#[test]
fn run_bounded_generics_across_packages_and_aliases() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/bounds")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"refpackages\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/bounds/bounds.lis"),
        r#"
pub interface Speaker { fn speak() -> string }
pub type Talker = Speaker
pub struct Person { pub name: string }
impl Person { pub fn speak(self) -> string { self.name } }
pub fn show<T: Speaker>(slot: Ref<T>) -> string { slot.speak() }
pub fn value<T: Talker>(item: T) -> string { item.speak() }
pub fn relay<T: Talker, PT>(slot: Ref<T>, value: PT) -> PT {
  let f = show
  let _ = f(slot)
  value
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"
import "go:fmt"
import "bounds"
fn wrapper<T: bounds.Speaker>(slot: Ref<T>) -> string {
  let f = bounds.show
  let g: fn(Ref<T>) -> string = bounds.show
  f(slot) + g(slot)
}
fn main() {
  let p = bounds.Person { name: "x" }
  fmt.Println(bounds.relay<bounds.Person, int>(&p, 4), wrapper(&p), bounds.value(p))
}
"#,
    )
    .unwrap();
    let output = lis_run(&project, scratch.path(), &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(stdout.trim(), "4 xx x", "stderr: {stderr}");
}

#[test]
fn package_in_major_version_folder_keeps_its_name() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/lib/v2")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"versioned\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/lib/v2/v2.lis"),
        r#"
pub struct Thing { pub n: int }
pub fn make(n: int) -> Thing { Thing { n } }
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"
import "go:fmt"
import "lib/v2"
fn main() {
  let make = v2.make
  fmt.Println(v2.make(2).n, make(3).n)
}
"#,
    )
    .unwrap();
    let output = lis_run(&project, scratch.path(), &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(stdout.trim(), "2 3", "stderr: {stderr}");
}

#[test]
fn generic_type_alias_static_method_value_runs() {
    assert_generic_program_runs(
        r#"import "go:fmt"

struct Holder<U> { value: U }
impl<U> Holder<U> {
  fn echo(value: U) -> U { value }
}
type H = Holder<int>

fn main() {
  let f: fn(int) -> int = H.echo
  fmt.Println(f(7))
}
"#,
        "7",
    );
}

#[test]
fn generic_type_alias_static_method_chain_runs() {
    assert_generic_program_runs(
        r#"import "go:fmt"

struct Holder<U> { value: U }
impl<U> Holder<U> {
  fn echo(value: U) -> U { value }
  fn choose<V>(value: U, other: V) -> V { other }
  fn empty() -> Slice<U> { [] }
}
type H = Holder<int>
type Chained = H

fn main() {
  let echo: fn(int) -> int = Chained.echo
  let choose: fn(int, string) -> string = Chained.choose
  let empty: fn() -> Slice<int> = Chained.empty
  fmt.Println(echo(7), choose(7, "value"), empty().length())
}
"#,
        "7 value 0",
    );
}

#[test]
fn generic_type_alias_static_method_calls_run() {
    assert_generic_program_runs(
        r#"import "go:fmt"

struct Holder<U> { value: U }
impl<U> Holder<U> {
  fn echo(value: U) -> U { value }
  fn choose<V>(value: U, other: V) -> V { other }
  fn empty() -> Slice<U> { [] }
}
type H = Holder<int>
type Chained = H

fn main() {
  fmt.Println(H.echo(7), Chained.echo(8))
  fmt.Println(H.choose(7, "inferred"), Chained.choose(7, "chained"))
  let values: Slice<int> = Chained.empty()
  fmt.Println(values.length())
}
"#,
        "7 8\ninferred chained\n0",
    );
}

#[test]
fn generic_type_alias_static_method_value_with_unused_impl_parameter_runs() {
    assert_generic_program_runs(
        r#"import "go:fmt"

struct Holder<T> { value: T }
impl<U> Holder<U> {
  fn echo<V>(value: V) -> V { value }
}
type H = Holder<int>

fn main() {
  let f: fn(string) -> string = H.echo
  fmt.Println(f("seven"))
}
"#,
        "seven",
    );
}

#[test]
fn generic_type_alias_identity_runs() {
    assert_generic_program_runs(
        r#"import "go:fmt"

type Identity<U> = U

fn print_value<U>(value: Identity<U>) { fmt.Println(value) }

fn main() {
  print_value(7)
}
"#,
        "7",
    );
}

#[test]
fn generic_type_alias_identity_nested_and_chained_runs() {
    assert_generic_program_runs(
        r#"import "go:fmt"

type Identity<U> = U
type Chained<V> = Identity<V>
type Doubled<U> = Identity<Identity<U>>
type Concrete = Chained<int>
type Second<A, B> = Chained<B>
type Values<U> = Slice<Identity<U>>

struct Holder<U> { value: Chained<U> }

fn first<U>(values: Slice<Identity<U>>) -> Chained<U> { values[0] }
fn second<A, B>(left: A, right: Second<A, B>) -> Second<A, B> { right }
fn echo<U>(value: Identity<U>) -> Identity<U> { value }
fn echo_doubled<U>(value: Doubled<U>) -> Doubled<U> { value }

fn main() {
  let values: Values<int> = [7]
  let value: Concrete = first(values)
  let holder: Holder<int> = Holder { value }
  let callback: fn(Identity<int>) -> Chained<int> = echo
  fmt.Println(holder.value, second("left", value), callback(value), echo_doubled(7))
}
"#,
        "7 7 7 7",
    );
}

fn assert_generic_program_runs(source: &str, expected: &str) {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"boundregression\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), source).unwrap();
    let output = lis_run(&project, scratch.path(), &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "lis run failed:\n{stdout}\n{stderr}"
    );
    assert_eq!(stdout.trim(), expected, "stderr: {stderr}");
}

#[test]
fn run_bounded_generics_preserve_compatible_callback_joins() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Speaker { fn speak() -> string }
struct Person { name: string }
impl Person { fn speak(self) -> string { self.name } }
type Pointer<T: Speaker> = Ref<T>
fn by_value<T: Speaker>(slot: Pointer<T>) -> string { slot.speak() }
fn by_reference<T: Speaker>(slot: Ref<T>) -> string { slot.speak() }
fn main() {
  let p = Person { name: "p" }
  let chosen = if true { by_value } else { by_reference }
  fmt.Println(chosen(&p))
  let first = by_value
  let second = by_reference
  let _ = first(&p)
  let _ = second(&p)
  let chosen_after_calls = if false { first } else { second }
  fmt.Println(chosen_after_calls(&p))
  let callbacks = [by_value, by_reference]
  for callback in callbacks { fmt.Println(callback(&p)) }
}
"#,
        "p\np\np\np",
    );
}

#[test]
fn run_bounded_generics_keep_arguments_inferred_through_other_bounds() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Source<U> { fn get() -> U }
struct Person {}
impl Person { fn get(self) -> int { 7 } }
fn read<T: Source<U>, U: Comparable>(slot: Ref<T>) { fmt.Println(slot.get()) }
struct Helper {}
impl Helper {
  fn read<T: Source<U>, U: Comparable>(self, slot: Ref<T>) { fmt.Println(slot.get()) }
}
fn main() {
  let p = Person {}
  read(&p)
  read<Person, int>(&p)
  let callback: fn(Ref<Person>) = read
  callback(&p)
  Helper {}.read(&p)
}
"#,
        "7\n7\n7\n7",
    );
}

#[test]
fn run_bounded_generics_keep_explicit_arguments_absent_from_value_types() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Source<U> { fn get() -> U }
struct Person {}
impl Person { fn get(self) -> int { 7 } }
fn print_value<T: Source<U>, U>(slot: Ref<T>) { fmt.Println(slot.get()) }
fn read<T: Source<int>, Unused>(slot: Ref<T>) -> int { slot.get() }
fn main() {
  let p = Person {}
  print_value<Person, int>(&p)
  fmt.Println(read<Person, bool>(&p))
}
"#,
        "7\n7",
    );
}

#[test]
fn run_generic_option_return_interface_bounds() {
    assert_generic_program_runs(
        r#"
import "go:fmt"

interface Box<U> { fn get() -> U }
struct Bar<S> { x: Option<S> }
impl<S> Bar<S> { fn get(self) -> Option<S> { self.x } }

fn read<T: Box<Option<int>>>(value: T) -> int {
  value.get().unwrap_or(0)
}
fn outer<T: Box<Option<int>>>(slot: Ref<T>) -> int {
  slot.get().unwrap_or(0)
}
fn relay<U, T: Box<U>>(value: T) -> U { value.get() }
fn identity<T: Box<Option<int>>>(value: T) -> T {
  let _ = value.get()
  value
}
fn callback<T: Box<Option<int>>>(value: T) -> int {
  let getter = value.get
  getter().unwrap_or(0)
}
fn main() {
  let some = Bar { x: Some(7) }
  let none: Bar<int> = Bar { x: None }
  fmt.Println(read(some), read(none))
  fmt.Println(outer(&some), outer(&none))
  fmt.Println(relay(some).unwrap_or(0), relay(none).unwrap_or(0))
  fmt.Println(identity(some).x.unwrap_or(0), identity(none).x.unwrap_or(0))
  fmt.Println(callback(some), callback(none))
  let getter = some.get
  fmt.Println(getter().unwrap_or(0), Bar.get(none).unwrap_or(0))
}
"#,
        "7 0\n7 0\n7 0\n7 0\n7 0\n7 0",
    );
}

#[test]
fn run_generic_option_return_interface_bounds_with_nullable_payloads() {
    assert_generic_program_runs(
        r#"
import "go:fmt"

interface Box<U> { fn get() -> U }
struct Thing { x: int }
struct Bar<S> { x: Option<S> }
impl<S> Bar<S> { fn get(self) -> Option<S> { self.x } }
struct Direct { x: Option<Ref<Thing>> }
impl Direct { fn get(self) -> Option<Ref<Thing>> { self.x } }
struct Stored<U> { x: U }
impl<U> Stored<U> { fn get(self) -> U { self.x } }

fn read<T: Box<Option<Ref<Thing>>>>(value: T) -> int {
  match value.get() { Some(thing) => thing.x, None => 0 }
}
fn read_ref<T: Box<Option<Ref<Thing>>>>(slot: Ref<T>) -> int {
  read(slot.*)
}
fn main() {
  let thing = Thing { x: 7 }
  let some = Bar { x: Some(&thing) }
  let none: Bar<Ref<Thing>> = Bar { x: None }
  fmt.Println(read(some), read(none), read_ref(&some), read_ref(&none))
  fmt.Println(read(Direct { x: Some(&thing) }), read(Direct { x: None }))
  let stored_none: Stored<Option<Ref<Thing>>> = Stored { x: None }
  fmt.Println(read(Stored { x: Some(&thing) }), read(stored_none))
}
"#,
        "7 0 7 0\n7 0\n7 0",
    );
}

#[test]
fn run_generic_option_return_interface_bounds_across_packages() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/boxes")).unwrap();
    fs::create_dir_all(project.join("src/values")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"optionbounds\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/boxes/boxes.lis"),
        r#"
pub interface Box<U> { fn get() -> U }
pub interface IntBox { embed Box<Option<int>> }
pub type Bound = IntBox
pub interface Fixed { fn get() -> Option<int> }
pub fn read<T: Bound>(value: T) -> int { value.get().unwrap_or(0) }
pub fn read_ref<T: Bound>(slot: Ref<T>) -> int { read(slot.*) }
pub fn read_fixed(value: Fixed) -> int { value.get().unwrap_or(0) }
pub struct Holder<T: Bound> { pub value: T }
impl<T: Bound> Holder<T> {
  pub fn read(self) -> int { self.value.get().unwrap_or(0) }
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/values/values.lis"),
        r#"
pub struct Bar<S> { pub x: Option<S> }
impl<S> Bar<S> { pub fn get(self) -> Option<S> { self.x } }
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"
import "go:fmt"
import "boxes"
import "values"

fn get() -> Option<int> { Some(7) }
struct Helper {}
impl Helper { fn get<U>(self, value: U) -> Option<U> { Some(value) } }
fn main() {
  let some = values.Bar { x: Some(7) }
  let none: values.Bar<int> = values.Bar { x: None }
  fmt.Println(boxes.read(some), boxes.read(none))
  fmt.Println(boxes.read_ref(&some), boxes.read_ref(&none))
  fmt.Println(boxes.read_fixed(some), boxes.read_fixed(none))
  fmt.Println((boxes.Holder { value: some }).read(), (boxes.Holder { value: none }).read())
  let getter = some.get
  fmt.Println(getter().unwrap_or(0), get().unwrap_or(0), (Helper {}).get(7).unwrap_or(0))
}
"#,
    )
    .unwrap();

    let check = lis(&project, "check");
    assert!(
        check.status.success(),
        "lis check failed:\n{}\n{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr),
    );
    let output = lis_run(&project, scratch.path(), &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "lis run failed:\n{stdout}\n{stderr}"
    );
    assert_eq!(
        stdout.trim(),
        "7 0\n7 0\n7 0\n7 0\n7 7 7",
        "stderr: {stderr}"
    );
}

#[test]
fn run_generic_return_bound_preserves_go_interface_adapters() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
import "go:io"

interface Source<U> { fn ReadByte() -> U }
struct Reader {}
impl Reader { fn ReadByte(self) -> Result<uint8, error> { Ok(7) } }

fn read<T: Source<Result<uint8, error>>>(value: T) -> uint8 {
  value.ReadByte().unwrap_or(0)
}
fn read_go(value: io.ByteReader) -> uint8 { value.ReadByte().unwrap_or(0) }
fn main() { fmt.Println(read(Reader {}), read_go(Reader {})) }
"#,
        "7 7",
    );
}

#[test]
fn run_bounded_generics_survive_generated_adapters_and_generic_methods() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Speaker { fn speak() -> string }
struct Person {}
impl Person { fn speak(self) -> string { "p" } }
interface Box<U> { fn get() -> U }
struct Bar<S> { x: Option<S> }
impl<S> Bar<S> { fn get(self) -> Option<S> { self.x } }
fn consume<U>(box: Box<Option<U>>) { let _ = box.get() }

struct Helper<U> { value: U }
impl<U> Helper<U> {
  fn show<T: Speaker>(self, slot: Ref<T>) -> string { slot.speak() }
  fn print_value<T: Speaker, Unused>(self, slot: Ref<T>) { fmt.Println(slot.speak()) }
}
fn outer<T: Speaker, U>(slot: Ref<T>, item: U) -> string {
  consume(Bar { x: Some(slot.*) })
  consume(Bar { x: Some(item) })
  let helper = Helper { value: 1 }
  helper.print_value<T, bool>(slot)
  helper.show(slot) + helper.show<T>(slot)
}
fn main() { let p = Person {}; fmt.Println(outer(&p, 2)) }
"#,
        "p\npp",
    );
}

#[test]
fn run_unused_equality_type_keeps_nested_user_equals() {
    if !go_available() {
        eprintln!("skipping run_unused_equality_type_keeps_nested_user_equals: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"eqprune\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

struct Inner { x: int }

fn same(a: int, b: int) -> bool { a == b }

impl Inner {
  fn equals(self, other: Inner) -> bool {
    same(self.x, other.x)
  }
}

#[equality]
struct Outer { inner: Inner }

fn main() {
  fmt.Println("OK")
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed (nested user equals or its helper likely pruned):\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("OK"),
        "program did not run:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_used_equality_dispatches_to_nested_equals_with_helper() {
    if !go_available() {
        eprintln!(
            "skipping run_used_equality_dispatches_to_nested_equals_with_helper: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"eqhelper\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

struct Inner { x: int }

fn same(a: int, b: int) -> bool { a == b }

impl Inner {
  fn equals(self, other: Inner) -> bool {
    same(self.x, other.x)
  }
}

#[equality]
struct Outer { inner: Inner }

fn main() {
  let a = Outer { inner: Inner { x: 1 } }
  let b = Outer { inner: Inner { x: 1 } }
  fmt.Println(a.equals(b))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("true"),
        "expected `true`:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_equality_on_recursive_enums_compares_structurally() {
    if !go_available() {
        eprintln!("skipping run_equality_on_recursive_enums_compares_structurally: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"eqrecursive\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

#[equality]
enum List {
  Nil,
  Cons(int, List),
}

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

fn main() {
  let a = List.Cons(1, List.Cons(2, List.Nil))
  let b = List.Cons(1, List.Cons(2, List.Nil))
  let c = List.Cons(1, List.Cons(3, List.Nil))
  let d = List.Cons(1, List.Nil)
  fmt.Println(a.equals(b), a.equals(c), a.equals(d))
  let t1 = Tree.Node(Pair { l: Tree.Leaf, r: Tree.Leaf })
  let t2 = Tree.Node(Pair { l: Tree.Leaf, r: Tree.Leaf })
  let t3 = Tree.Node(Pair { l: t1, r: Tree.Leaf })
  fmt.Println(t1.equals(t2), t1.equals(t3))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.lines().any(|line| line == "true false false")
            && stdout.lines().any(|line| line == "true false"),
        "expected structural equality results:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_match_arm_after_a_failing_guard_sees_the_original_subject() {
    if !go_available() {
        eprintln!(
            "skipping run_match_arm_after_a_failing_guard_sees_the_original_subject: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"guardsubject\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

fn shadowed(opt: Option<int>) -> int {
  let current = opt
  let mut current = current
  let clear = || -> bool { current = None; false }
  match current {
    Some(x) if clear() => x,
    Some(y) => y,
    None => 0,
  }
}

fn plain(opt: Option<int>) -> int {
  let mut current = opt
  let clear = || -> bool { current = None; false }
  match current {
    Some(x) if clear() => x,
    Some(y) => y,
    None => 0,
  }
}

fn main() {
  fmt.Println(shadowed(Some(7)), plain(Some(9)))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.lines().any(|line| line == "7 9"),
        "a guard that clears the subject must not change what later arms read:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_guarded_match_picks_the_first_arm_whose_guard_holds() {
    if !go_available() {
        eprintln!(
            "skipping run_guarded_match_picks_the_first_arm_whose_guard_holds: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"guardarms\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

fn classify(r: Result<int, string>) -> string {
  let mut out = ""
  match r {
    Ok(n) if n > 10 => { out = f"big {n}" },
    Ok(n) if n > 0 => { out = f"small {n}" },
    Ok(n) => { out = f"zero {n}" },
    Err(e) => { out = f"err {e}" },
  }
  out
}

fn first_negative(items: Slice<int>) -> int {
  let mut found = 0
  for item in items {
    match item {
      n if n < 0 => { found = n; break },
      _ => (),
    }
  }
  found
}

fn either(opt: Option<int>, flag: bool) -> int {
  let mut out = 0
  match opt {
    Some(n) if n > 10 || flag => { out = 1 },
    Some(_) => { out = 2 },
    None => { out = 3 },
  }
  out
}

fn skip_negatives(items: Slice<int>) -> int {
  let mut sum = 0
  for item in items {
    match item {
      n if n > 0 => { sum = sum + n },
      _ => { continue },
    }
  }
  sum
}

fn main() {
  fmt.Println(classify(Ok(42)))
  fmt.Println(classify(Ok(5)))
  fmt.Println(classify(Ok(0)))
  fmt.Println(classify(Err("bad")))
  fmt.Println(first_negative([3, 1, -7, -2]))
  fmt.Println(skip_negatives([3, -1, 4]))
  fmt.Println(either(None, true))
  fmt.Println(either(Some(20), false))
  fmt.Println(either(Some(1), false))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(
        stdout.trim(),
        "big 42\nsmall 5\nzero 0\nerr bad\n-7\n7\n3\n1\n2",
        "stderr: {stderr}"
    );
}

#[test]
fn run_let_else_in_arm_still_tests_a_reassigned_subject() {
    if !go_available() {
        eprintln!("skipping run_let_else_in_arm_still_tests_a_reassigned_subject: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"letelse\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

enum Event {
  Click { x: int, y: int },
  Close,
}

fn reassigned(start: Event) -> int {
  let mut e = start
  match e {
    Event.Click { x, y } => {
      e = Event.Close
      let Event.Click { x: a, y: b } = e else { return 7 }
      a + b + x + y
    },
    _ => 0,
  }
}

fn kept(e: Event) -> int {
  match e {
    Event.Click { x, y } => {
      let Event.Click { x: a, y: b } = e else { return 0 }
      a + b + x + y
    },
    _ => 0,
  }
}

fn main() {
  let click = Event.Click { x: 30, y: 12 }
  fmt.Println(reassigned(click), kept(click), kept(Event.Close))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(stdout.trim(), "7 84 0", "stderr: {stderr}");
}

#[test]
fn run_inlined_slice_helpers_match_the_prelude_bodies() {
    if !go_available() {
        eprintln!("skipping run_inlined_slice_helpers_match_the_prelude_bodies: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"slicehelpers\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"
import "go:encoding/json"

fn mapped(xs: Slice<int>) -> Slice<int> {
  xs.map(|x| x * 2)
}

fn kept(xs: Slice<int>) -> Slice<int> {
  xs.filter(|x| x > 2)
}

fn total(xs: Slice<int>) -> int {
  xs.fold(100, |acc, x| acc + x)
}

fn first_big(xs: Slice<int>) -> int {
  match xs.find(|x| x > 2) {
    Some(found) => found,
    None => -1,
  }
}

fn encoded(xs: Slice<int>) -> string {
  match json.Marshal(xs) {
    Ok(bytes) => bytes as string,
    Err(_) => "err",
  }
}

fn source() -> Slice<int> {
  fmt.Println("src")
  [1, 2, 3]
}

fn main() {
  let xs: Slice<int> = [1, 2, 3, 4]
  let empty: Slice<int> = []
  fmt.Println(mapped(xs), kept(xs), total(xs), first_big(xs))
  fmt.Println(mapped(empty), kept(empty), total(empty), first_big(empty))
  fmt.Println(encoded(mapped(empty)), encoded(kept(empty)))
  fmt.Println(source().map(|x| x * 10))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(
        stdout.trim(),
        "[2 4 6 8] [3 4] 110 3\n[] [] 100 -1\n[] null\nsrc\n[10 20 30]",
        "stderr: {stderr}"
    );
}

#[test]
fn run_counted_loops_iterate_from_zero_up_to_the_bound() {
    if !go_available() {
        eprintln!("skipping run_counted_loops_iterate_from_zero_up_to_the_bound: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"counted\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

fn counted(n: int) -> int {
  let mut sum = 0
  for i in 0..n {
    sum += i
  }
  sum
}

fn repeats(n: int) -> int {
  let mut count = 0
  for _ in 0..n {
    count += 1
  }
  count
}

fn inclusive() -> int {
  let mut sum = 0
  for i in 0..=3 {
    sum += i
  }
  sum
}

fn breaks() -> int {
  let mut last = -1
  for i in 0..10 {
    if i == 4 { break }
    last = i
  }
  last
}

fn main() {
  fmt.Println(counted(4), counted(0), counted(-3))
  fmt.Println(repeats(3), repeats(-1))
  fmt.Println(inclusive(), breaks())
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(stdout.trim(), "6 0 0\n3 0\n6 3", "stderr: {stderr}");
}

#[test]
fn run_equality_matching_parametrized_interface_bound_builds() {
    if !go_available() {
        eprintln!(
            "skipping run_equality_matching_parametrized_interface_bound_builds: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"eqparam\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

interface Parent<T> {
  fn p() -> T
}

struct Holder { tag: string }

impl Holder {
  fn p(self) -> string {
    self.tag
  }
}

#[equality]
struct Box<T: Parent<string>> { value: T }

impl<T: Parent<string>> Box<T> {
  fn equals(self, other: Box<T>) -> bool {
    self.value.p() == other.value.p()
  }
}

fn main() {
  let a = Box { value: Holder { tag: "x" } }
  let b = Box { value: Holder { tag: "y" } }
  fmt.Println(a.equals(b))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("false"),
        "expected `false`:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn run_equality_user_type_parametrized_bound_builds() {
    if !go_available() {
        eprintln!("skipping run_equality_user_type_parametrized_bound_builds: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let invocation = scratch.path().join("invocation");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::create_dir_all(&invocation).unwrap();

    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"equserarg\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"

struct Key { v: int }

interface Parent<T> {
  fn p() -> T
}

struct Leaf { k: Key }

impl Leaf {
  fn p(self) -> Key {
    self.k
  }
}

#[equality]
struct Box<T: Parent<Key>> { value: T }

impl<T: Parent<Key>> Box<T> {
  fn equals(self, other: Box<T>) -> bool {
    self.value.p().v == other.value.p().v
  }
}

fn main() {
  let a = Box { value: Leaf { k: Key { v: 1 } } }
  let b = Box { value: Leaf { k: Key { v: 2 } } }
  fmt.Println(a.equals(b))
}
"#,
    )
    .unwrap();

    let output = lis_run(&project, &invocation, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("false"),
        "expected `false`:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn orphan_package_tests_are_discovered() {
    if !go_available() {
        eprintln!("skipping orphan_package_tests_are_discovered: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/orphan")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"orphandemo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), "fn main() {\n}\n").unwrap();
    fs::write(
        project.join("src/orphan/orphan.lis"),
        "pub fn helper() -> int { 42 }\n",
    )
    .unwrap();
    fs::write(
        project.join("src/orphan/orphan.test.lis"),
        "#[test]\nfn orphan_pass() { assert helper() == 42 }\n\n#[test]\nfn orphan_fail() { assert helper() == 999 }\n",
    )
    .unwrap();

    let output = lis(&project, "test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(
        combined.contains("orphan_pass") && combined.contains("orphan_fail"),
        "tests in an unimported package must be discovered:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        !output.status.success(),
        "the failing orphan test must make the run fail:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn single_file_check_ignores_unrelated_test_packages() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(
        dir.join("script.lis"),
        "pub fn hi() -> int { 1 }\n\nfn main() {}\n",
    )
    .unwrap();
    fs::write(
        dir.join("sub/broken.test.lis"),
        "#[test]\nfn bad() { let _: int = \"type error\" }\n",
    )
    .unwrap();

    let output = lis(&dir.join("script.lis"), "check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "a single-file script check must not pull in an unrelated test package:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

#[test]
fn build_does_not_report_items_used_only_by_tests() {
    if !go_available() {
        eprintln!("skipping build_does_not_report_items_used_only_by_tests: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"testonly\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"
import "go:strings"

const GREETING = "hi"

type Name = string

struct Point { x: int, y: int }

enum Color { Red, Blue }

fn helper(n: int) -> int {
  n + 1
}

fn joined() -> string {
  strings.Join(["a", "b"], ",")
}

fn main() {
  fmt.Println("Hello world!")
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.test.lis"),
        r#"#[test]
fn uses_everything() {
  assert helper(1) == 2
  assert joined() == "a,b"
  assert GREETING == "hi"
  let n: Name = "x"
  assert n == "x"
  let p = Point { x: 1, y: 2 }
  assert p.x + p.y == 3
  assert Color.Red == Color.Red
}
"#,
    )
    .unwrap();

    let build = lis(&project, "build");
    let build_out = format!(
        "{}{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(
        build.status.success(),
        "`lis build` must succeed:\n{build_out}"
    );
    assert!(
        !build_out.contains("lint.unused_"),
        "`lis build` must not report items that the test files use:\n{build_out}"
    );

    let check = lis(&project, "check");
    let check_out = format!(
        "{}{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(
        check.status.success(),
        "`lis check` must succeed:\n{check_out}"
    );
    assert!(
        check_out.contains("lint.unused_enum_variant"),
        "`lis check` must still report a variant nothing uses:\n{check_out}"
    );
}

#[test]
fn loose_dir_check_does_not_duplicate_child_diagnostics() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::create_dir_all(dir.join("child")).unwrap();
    fs::write(dir.join("top.lis"), "pub fn top() -> int { 1 }\n").unwrap();
    fs::write(dir.join("child/child.lis"), "pub fn ch() -> int { 2 }\n").unwrap();
    fs::write(
        dir.join("child/child.test.lis"),
        "#[test]\nfn child_bad() { let _: int = \"err\" }\n",
    )
    .unwrap();

    let output = lis(dir, "check");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let hits = combined.matches("child_bad").count();
    assert_eq!(
        hits, 1,
        "a loose-directory check must report a child package's diagnostic once, not once per ancestor sweep:\n{combined}"
    );
}

#[test]
fn t_log_renders_logged_values_in_a_logs_section() {
    if !go_available() {
        eprintln!("skipping t_log_renders_logged_values_in_a_logs_section: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"logdemo\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), "fn main() {\n}\n").unwrap();
    fs::write(
        project.join("src/demo.test.lis"),
        "#[test]\nfn logs_a_value(t: TestContext) {\n  let user = \"alice\"\n  t.log(user)\n  assert user.length() == 5\n}\n",
    )
    .unwrap();

    let output = lis(&project, "test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(
        output.status.success(),
        "lis test should pass with a logged value:\n{combined}"
    );
    assert!(
        combined.contains("Logs") && combined.contains("\"alice\""),
        "the report should show the logged value in a Logs section:\n{combined}"
    );
}

fn scaffold_orphan_project(root: &Path, orphan_body: &str) -> PathBuf {
    let project = root.join("proj");
    fs::create_dir_all(project.join("src/lib")).unwrap();
    fs::create_dir_all(project.join("src/orphan")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/orphanproj\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/lib/lib.lis"), "pub fn f() -> int { 1 }\n").unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"lib\"\n\nfn main() {\n  let _ = lib.f()\n}\n",
    )
    .unwrap();
    fs::write(project.join("src/orphan/orphan.lis"), orphan_body).unwrap();
    project
}

fn contains_file_named(dir: &Path, name: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if contains_file_named(&path, name) {
                return true;
            }
        } else if path.file_name().and_then(|n| n.to_str()) == Some(name) {
            return true;
        }
    }
    false
}

#[test]
fn broken_orphan_package_fails_check() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_orphan_project(
        scratch.path(),
        "pub fn broken(x: int) -> int {\n  x + \"boom\"\n}\n",
    );

    let output = lis(&project, "check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(
        !output.status.success(),
        "a type error in an unimported package must fail check:\n{combined}"
    );
    assert!(
        combined.contains("Type mismatch") && combined.contains("infer.type_mismatch"),
        "the orphan's real type error should surface:\n{combined}"
    );
}

#[test]
fn clean_orphan_package_warns_at_check_but_passes() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_orphan_project(scratch.path(), "pub fn helper() -> int { 1 }\n");

    let output = lis(&project, "check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(
        output.status.success(),
        "a clean unreachable package is a warning, not an error:\n{combined}"
    );
    assert!(
        combined.contains("Unreachable package: `orphan`"),
        "check should warn about the unreachable package:\n{combined}"
    );
}

#[test]
fn build_excludes_and_notes_orphan_package() {
    if !go_available() {
        eprintln!("skipping build_excludes_and_notes_orphan_package: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_orphan_project(scratch.path(), "pub fn helper() -> int { 1 }\n");

    let output = lis(&project, "build");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(
        output.status.success(),
        "the binary is sound, so build succeeds:\n{combined}"
    );
    assert!(
        combined.contains("Unreachable package: `orphan`"),
        "build should warn about the unreachable package:\n{combined}"
    );
    assert!(
        !contains_file_named(&project.join("target"), "orphan.go"),
        "the orphan package must not be emitted into target/"
    );
}

fn target_contains_text(dir: &Path, needle: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if target_contains_text(&path, needle) {
                return true;
            }
        } else if let Ok(content) = fs::read_to_string(&path)
            && content.contains(needle)
        {
            return true;
        }
    }
    false
}

#[test]
fn lis_test_does_not_emit_production_orphan_or_its_dependency() {
    if !go_available() {
        eprintln!(
            "skipping lis_test_does_not_emit_production_orphan_or_its_dependency: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/lib")).unwrap();
    fs::create_dir_all(project.join("src/orphan")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/orphantest\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/lib/lib.lis"), "pub fn f() -> int { 1 }\n").unwrap();
    fs::write(
        project.join("src/lib/lib.test.lis"),
        "#[test]\nfn f_returns_one() {\n  assert f() == 1\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"lib\"\n\nfn main() {\n  let _ = lib.f()\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/orphan/orphan.lis"),
        "import \"go:archive/tar\"\n\npub fn make() -> tar.Header {\n  tar.Header {}\n}\n",
    )
    .unwrap();

    let output = lis(&project, "test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");

    assert!(output.status.success(), "lis test should pass:\n{combined}");
    assert!(
        !contains_file_named(&project.join("target"), "orphan.go"),
        "lis test must not emit the production orphan into target/"
    );
    assert!(
        !target_contains_text(&project.join("target"), "archive/tar"),
        "the orphan's unique Go dependency must not leak into emitted output:\n{combined}"
    );
}

#[test]
fn check_and_run_agree_on_a_named_file() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(
        dir.join("main.lis"),
        "import \"go:fmt\"\n\nfn main() {\n  fmt.Println(greet())\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("greet.lis"),
        "fn greet() -> string {\n  \"hi\"\n}\n",
    )
    .unwrap();

    let check_file = lis(&dir.join("main.lis"), "check");
    let run_file = lis(&dir.join("main.lis"), "run");
    let check_dir = lis(dir, "check");

    for (label, output) in [
        ("check <file>", &check_file),
        ("run <file>", &run_file),
        ("check <dir>", &check_dir),
    ] {
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!output.status.success(), "{label} passed:\n{combined}");
        assert!(
            combined.contains("Name not found"),
            "{label} missed the sibling call:\n{combined}"
        );
    }
}

#[test]
fn a_directory_of_single_file_programs_checks_clean() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    for (name, text) in [("a.lis", "script a"), ("b.lis", "script b")] {
        fs::write(
            dir.join(name),
            format!("import \"go:fmt\"\n\nfn main() {{\n  fmt.Println(\"{text}\")\n}}\n"),
        )
        .unwrap();
    }

    let output = lis(dir, "check");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success(),
        "unrelated single-file programs must not collide:\n{combined}"
    );

    if !go_available() {
        eprintln!("skipping the run half of a_directory_of_single_file_programs_checks_clean");
        return;
    }
    for (name, text) in [("a.lis", "script a"), ("b.lis", "script b")] {
        let output = lis(&dir.join(name), "run");
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), text);
    }
}

fn scaffold_util_project(root: &Path) -> PathBuf {
    let project = root.join("proj");
    fs::create_dir_all(project.join("src/util")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"demoproj\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"go:fmt\"\nimport \"util\"\n\nfn main() {\n  fmt.Println(util.greet())\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/util/util.lis"),
        "pub fn greet() -> string {\n  \"hi from util\"\n}\n",
    )
    .unwrap();
    project
}

#[test]
fn a_project_source_file_is_checked_as_its_project() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_util_project(scratch.path());

    let output = lis(&project.join("src/main.lis"), "check");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(
        output.status.success(),
        "a project entrypoint must resolve its own packages:\n{combined}"
    );
    assert!(
        combined.contains("2 files"),
        "the whole project should have been checked:\n{combined}"
    );
    assert!(
        !combined.contains("lis new"),
        "a file inside a project must never be told to create one:\n{combined}"
    );
}

#[test]
fn running_a_project_package_names_the_project() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_util_project(scratch.path());

    let output = lis(&project.join("src/util/util.lis"), "run");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(!output.status.success(), "a package is not a program");
    assert!(combined.contains("demoproj"), "{combined}");
    assert!(combined.contains("main"), "{combined}");
    assert!(!combined.contains("lis new"), "{combined}");
}

#[test]
fn a_file_beside_a_project_is_not_told_to_create_one() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_util_project(scratch.path());
    fs::write(
        project.join("play.lis"),
        "import \"util\"\n\nfn main() {\n  let _ = util.greet()\n}\n",
    )
    .unwrap();

    let output = lis(&project.join("play.lis"), "check");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(!output.status.success(), "a lone file resolves no packages");
    assert!(combined.contains("Package not found"), "{combined}");
    assert!(!combined.contains("lis new"), "{combined}");
}

#[test]
fn a_tree_walk_checks_a_nested_project_as_a_project() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_util_project(scratch.path());
    fs::write(
        scratch.path().join("loose.lis"),
        "import \"go:fmt\"\n\nfn main() {\n  fmt.Println(\"loose\")\n}\n",
    )
    .unwrap();

    for target in [scratch.path(), &project.join("src")] {
        let output = lis(target, "check");
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.status.success(),
            "project files under {} must resolve their own packages:\n{combined}",
            target.display()
        );
    }
}

#[test]
fn a_non_lisette_file_under_src_is_not_a_project_target() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scaffold_util_project(scratch.path());
    fs::write(project.join("src/README.md"), "not lisette\n").unwrap();

    let output = lis(&project.join("src/README.md"), "build");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(
        !output.status.success(),
        "naming a non-`.lis` file must not build its directory's project:\n{combined}"
    );
    assert!(
        !combined.contains("Emit completed"),
        "the project must not be built:\n{combined}"
    );
}

#[test]
fn a_tree_walk_reports_a_nested_project_with_no_sources() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("decl");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"declonly\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/api.d.lis"), "pub fn helper() -> int\n").unwrap();

    let walked = lis(scratch.path(), "check");
    let direct = lis(&project, "check");

    for (label, output) in [("tree walk", &walked), ("direct", &direct)] {
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "{label} must not pass a project with no production sources:\n{combined}"
        );
        assert!(
            combined.contains("No Lisette sources"),
            "{label}: {combined}"
        );
    }
}

fn lis_in(cwd: &Path, args: &[&str]) -> Output {
    let manifest = repo().join("Cargo.toml");
    Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .args(["-p", "lisette", "--"])
        .args(args)
        .current_dir(cwd)
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to invoke lisette")
}

fn combined(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

const GREETER: &str = "import \"go:fmt\"\n\nfn main() {\n  fmt.Println(\"hi\")\n}\n";

#[test]
fn emit_writes_one_go_file_beside_no_target_dir() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();

    let output = lis_in(dir, &["emit", "greet.lis"]);

    assert!(output.status.success(), "{}", combined(&output));
    let go = fs::read_to_string(dir.join("greet.go")).expect("greet.go must exist");
    assert!(go.contains("package main"), "{go}");
    assert!(
        !dir.join("target").exists(),
        "a script emit must not create `target/`"
    );
}

#[test]
fn emit_output_flag_chooses_the_path() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();

    let output = lis_in(dir, &["emit", "greet.lis", "-o", "out/custom.go"]);

    assert!(output.status.success(), "{}", combined(&output));
    assert!(dir.join("out/custom.go").is_file());
    assert!(!dir.join("greet.go").exists());
}

#[test]
fn build_links_a_runnable_binary_into_the_working_dir() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();

    let output = lis_in(dir, &["build", "greet.lis"]);
    assert!(output.status.success(), "{}", combined(&output));
    assert!(
        !dir.join("target").exists(),
        "a script build must not create `target/`"
    );

    let ran = Command::new(dir.join("greet"))
        .output()
        .expect("the built binary must run");
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), "hi");
}

#[test]
fn an_extensionless_script_runs_checks_and_builds() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("backup"), GREETER).unwrap();

    let checked = lis_in(dir, &["check", "backup"]);
    assert!(checked.status.success(), "{}", combined(&checked));

    let ran = lis_in(dir, &["run", "backup"]);
    assert!(ran.status.success(), "{}", combined(&ran));
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), "hi");

    let built = lis_in(dir, &["build", "backup", "-o", "backup.bin"]);
    assert!(built.status.success(), "{}", combined(&built));
    assert!(dir.join("backup.bin").is_file());
}

#[test]
fn build_refuses_to_overwrite_the_script_it_compiles() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("backup"), GREETER).unwrap();

    let output = lis_in(dir, &["build", "backup"]);

    assert!(!output.status.success(), "{}", combined(&output));
    assert!(
        combined(&output).contains("is the script being compiled"),
        "{}",
        combined(&output)
    );
    assert_eq!(
        fs::read_to_string(dir.join("backup")).unwrap(),
        GREETER,
        "the source must survive a refused build"
    );
}

#[test]
fn output_flag_aimed_at_any_input_file_is_refused() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();

    for args in [
        vec!["emit", "greet.lis", "-o", "greet.lis"],
        vec!["build", "greet.lis", "-o", "greet.lis"],
    ] {
        let output = lis_in(dir, &args);
        assert!(!output.status.success(), "{args:?}: {}", combined(&output));
        assert_eq!(
            fs::read_to_string(dir.join("greet.lis")).unwrap(),
            GREETER,
            "{args:?} must leave the source untouched"
        );
    }
}

#[test]
fn a_script_named_the_way_go_ignores_still_builds() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();

    for name in ["_leading.lis", ".hidden.lis", "-dashed.lis", "..."] {
        fs::write(dir.join(name), GREETER).unwrap();
        let relative = format!("./{name}");

        let ran = lis_in(dir, &["run", &relative]);
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout).trim(),
            "hi",
            "`{name}`: {}",
            combined(&ran)
        );

        let built = lis_in(dir, &["build", &relative, "-o", "out.bin"]);
        assert!(built.status.success(), "`{name}`: {}", combined(&built));
    }
}

#[test]
fn a_stale_go_file_in_the_build_directory_is_pruned() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();

    let scratch_tmp = dir.join("tmp");
    fs::create_dir(&scratch_tmp).unwrap();
    let build = || {
        let manifest = repo().join("Cargo.toml");
        Command::new("cargo")
            .args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest)
            .args(["-p", "lisette", "--", "build", "greet.lis", "-o", "out.bin"])
            .current_dir(dir)
            .env("NO_COLOR", "1")
            .env("TMPDIR", &scratch_tmp)
            .env("TMP", &scratch_tmp)
            .env("TEMP", &scratch_tmp)
            .output()
            .expect("failed to invoke lisette")
    };

    let first = build();
    assert!(first.status.success(), "{}", combined(&first));

    let build_dir = fs::read_dir(&scratch_tmp)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.join("greet.go").is_file())
        .expect("the build directory must sit under the test's own TMPDIR");
    fs::write(
        build_dir.join("orphan.go"),
        "package main\n\nfunc dupe() {}\n",
    )
    .unwrap();

    let second = build();
    assert!(second.status.success(), "{}", combined(&second));
    assert!(
        !build_dir.join("orphan.go").exists(),
        "a Go file outside the emit must not survive into `go build`"
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_named_apart_from_its_target_still_runs() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet-tool.lis"), GREETER).unwrap();
    symlink(dir.join("greet-tool.lis"), dir.join("greet")).unwrap();

    let scratch_tmp = dir.join("tmp");
    fs::create_dir(&scratch_tmp).unwrap();
    let run = |target: &str| {
        let manifest = repo().join("Cargo.toml");
        Command::new("cargo")
            .args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest)
            .args(["-p", "lisette", "--", "run", target])
            .current_dir(dir)
            .env("NO_COLOR", "1")
            .env("TMPDIR", &scratch_tmp)
            .env("TMP", &scratch_tmp)
            .env("TEMP", &scratch_tmp)
            .output()
            .expect("failed to invoke lisette")
    };

    for target in ["greet", "greet-tool.lis", "greet"] {
        let output = run(target);
        assert!(output.status.success(), "`{target}`: {}", combined(&output));
    }

    let build_dir = fs::read_dir(&scratch_tmp)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.join("go.mod").is_file())
        .expect("the build directory must sit under the test's own TMPDIR");
    let go_files: Vec<String> = fs::read_dir(&build_dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".go"))
        .collect();
    assert_eq!(
        go_files.len(),
        1,
        "one script must leave one Go file behind, found {go_files:?}"
    );
}

#[test]
fn a_hard_link_to_the_script_is_refused() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();
    fs::hard_link(dir.join("greet.lis"), dir.join("linked.go")).unwrap();

    let output = lis_in(dir, &["emit", "greet.lis", "-o", "linked.go"]);

    assert!(!output.status.success(), "{}", combined(&output));
    assert_eq!(
        fs::read_to_string(dir.join("greet.lis")).unwrap(),
        GREETER,
        "a hard link shares no pathname with its source, and still is it"
    );
}

#[test]
fn a_path_through_a_missing_directory_cannot_reach_the_script() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();

    for args in [
        vec!["emit", "greet.lis", "-o", "missing/../greet.lis"],
        vec!["build", "greet.lis", "-o", "missing/../greet.lis"],
    ] {
        let output = lis_in(dir, &args);
        assert!(!output.status.success(), "{args:?}: {}", combined(&output));
        assert_eq!(
            fs::read_to_string(dir.join("greet.lis")).unwrap(),
            GREETER,
            "{args:?} must not reach the source through a directory made later"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_symlinked_parent_cannot_reach_the_script() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::create_dir(dir.join("real")).unwrap();
    symlink("real", dir.join("link")).unwrap();
    fs::write(dir.join("real/greet.lis"), GREETER).unwrap();

    for args in [
        vec!["emit", "greet.lis", "-o", "../link/missing/../greet.lis"],
        vec!["build", "greet.lis", "-o", "../link/missing/../greet.lis"],
    ] {
        let output = lis_in(&dir.join("real"), &args);
        assert!(!output.status.success(), "{args:?}: {}", combined(&output));
        assert_eq!(
            fs::read_to_string(dir.join("real/greet.lis")).unwrap(),
            GREETER,
            "{args:?} must not reach the source by crossing a symlink with `..`"
        );
    }
}

#[test]
fn a_path_that_can_only_name_a_directory_is_refused() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();
    fs::write(dir.join("victim"), "precious\n").unwrap();

    for args in [
        vec!["emit", "greet.lis", "-o", "fresh/"],
        vec!["emit", "greet.lis", "-o", "victim/"],
        vec!["build", "greet.lis", "-o", "fresh/"],
        vec!["emit", "greet.lis", "-o", "fresh/."],
        vec!["emit", "greet.lis", "-o", "victim/."],
        vec!["build", "greet.lis", "-o", "fresh/."],
    ] {
        let output = lis_in(dir, &args);
        let text = combined(&output);
        assert!(!output.status.success(), "{args:?}: {text}");
        assert!(text.contains("names a directory"), "{args:?}: {text}");
    }

    assert!(
        !dir.join("fresh").exists(),
        "these paths name a directory, so no file `fresh` may appear"
    );
    assert_eq!(
        fs::read_to_string(dir.join("victim")).unwrap(),
        "precious\n",
        "these are paths the kernel refuses, so the file must survive"
    );

    let ordinary = lis_in(dir, &["emit", "greet.lis", "-o", "./out.go"]);
    assert!(ordinary.status.success(), "{}", combined(&ordinary));
    assert!(
        dir.join("out.go").is_file(),
        "a `.` inside a path is still an ordinary path"
    );
}

#[test]
fn a_path_leading_through_a_file_is_refused() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();
    fs::write(dir.join("blocker"), "not a directory\n").unwrap();

    for args in [
        vec!["emit", "greet.lis", "-o", "blocker/../out.go"],
        vec!["build", "greet.lis", "-o", "blocker/../out"],
    ] {
        let output = lis_in(dir, &args);
        let text = combined(&output);
        assert!(!output.status.success(), "{args:?}: {text}");
        assert!(text.contains("is not a directory"), "{args:?}: {text}");
    }

    assert!(
        !dir.join("out.go").exists() && !dir.join("out").exists(),
        "a path the kernel answers with ENOTDIR must not be folded into a sibling write"
    );
}

#[test]
fn a_directory_destination_is_refused_rather_than_written_into() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("greet.lis"), GREETER).unwrap();
    fs::create_dir(dir.join("greet")).unwrap();
    fs::create_dir(dir.join("dest")).unwrap();

    for args in [
        vec!["build", "greet.lis"],
        vec!["build", "greet.lis", "-o", "dest"],
        vec!["emit", "greet.lis", "-o", "dest"],
    ] {
        let output = lis_in(dir, &args);
        let text = combined(&output);
        assert!(!output.status.success(), "{args:?}: {text}");
        assert!(text.contains("is a directory"), "{args:?}: {text}");
    }

    assert!(
        fs::read_dir(dir.join("greet")).unwrap().next().is_none(),
        "nothing may be written inside the colliding directory"
    );
    assert!(
        fs::read_dir(dir.join("dest")).unwrap().next().is_none(),
        "nothing may be written inside the named directory"
    );
}

#[test]
fn a_nonexistent_target_names_the_path() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();

    for subcommand in ["run", "emit", "build"] {
        let output = lis_in(dir, &[subcommand, "nope"]);
        let text = combined(&output);
        assert!(!output.status.success(), "{subcommand}: {text}");
        assert!(
            text.contains("Path `nope` does not exist"),
            "{subcommand}: {text}"
        );
    }
}

#[test]
fn project_emit_and_build_reject_the_output_flag() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"outflag\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), "fn main() {}\n").unwrap();

    for subcommand in ["emit", "build"] {
        let output = lis_in(&project, &[subcommand, ".", "-o", "somewhere"]);
        let text = combined(&output);
        assert!(!output.status.success(), "{subcommand}: {text}");
        assert!(
            text.contains("has no meaning for a project"),
            "{subcommand}: {text}"
        );
    }
}

#[test]
fn const_patterns_build_and_run_with_renamed_go_constants() {
    if !go_available() {
        eprintln!(
            "skipping const_patterns_build_and_run_with_renamed_go_constants: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/cfg")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"github.com/user/constpat\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/cfg/cfg.lis"), "pub const LIMIT = 10\n").unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "cfg"
import "go:fmt"
import "go:os"

const MAX_SIZE = 1024

fn classify(n: int) -> string {
  match n {
    MAX_SIZE => "max",
    cfg.LIMIT => "limit",
    _ => "other",
  }
}

fn describe(flag: int) -> string {
  match flag {
    os.O_RDONLY => "readonly",
    _ => "other",
  }
}

fn main() {
  fmt.Println(classify(1024))
  fmt.Println(classify(10))
  fmt.Println(describe(0))
}
"#,
    )
    .unwrap();

    let output = lis(&project, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "const patterns must emit the Go names of their constants:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert!(
        stdout.contains("max") && stdout.contains("limit") && stdout.contains("readonly"),
        "const patterns did not match at runtime:\nstdout: {stdout}\nstderr: {stderr}"
    );
}

const ARGUMENT_ECHO: &str = r#"import "go:fmt"
import "go:os"
import "go:strings"

fn main() {
  fmt.Println(strings.Join(os.Args[1..], "|"))
}
"#;

#[test]
fn arguments_after_a_file_target_reach_the_program() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("echo.lis"), ARGUMENT_ECHO).unwrap();

    let output = lis_in(dir, &["run", "echo.lis", "alpha", "beta"]);

    assert!(output.status.success(), "{}", combined(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "alpha|beta");
}

#[test]
fn a_script_receives_the_flags_the_compiler_also_knows() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("echo.lis"), ARGUMENT_ECHO).unwrap();

    let output = lis_in(
        dir,
        &[
            "run",
            "--sourcemap",
            "echo.lis",
            "--sourcemap",
            "--verbose",
            "input.txt",
        ],
    );

    assert!(output.status.success(), "{}", combined(&output));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "--sourcemap|--verbose|input.txt",
        "the compiler must keep only the `--sourcemap` before the target"
    );
}

#[test]
fn a_sourcemapped_script_panic_names_the_script_file() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path().canonicalize().unwrap();
    let source = "fn main() {\n  let xs = [1]\n  let i = 3\n  let _ = xs[i]\n}\n";
    fs::write(dir.join("crash.lis"), source).unwrap();

    let output = lis_in(&dir, &["run", "--sourcemap", "crash.lis"]);

    let expected = format!("{}:4", dir.join("crash.lis").display());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(&expected),
        "expected `{expected}` in the trace:\n{}",
        combined(&output)
    );
}

#[test]
fn a_trimpath_script_trace_does_not_name_its_folder() {
    if !go_available() {
        return;
    }
    let parent = tempfile::tempdir().expect("create temp dir");
    let dir = parent.path().canonicalize().unwrap();
    let source = "fn main() {\n  let xs = [1]\n  let i = 3\n  let _ = xs[i]\n}\n";
    fs::write(dir.join("crash.lis"), source).unwrap();

    let crash = lis_in(
        &dir,
        &["run", "--sourcemap", "--go-flags", "-trimpath", "crash.lis"],
    );
    let trace = String::from_utf8_lossy(&crash.stderr);
    assert!(
        trace.contains("__lisette__/lis-script@/crash.lis:4")
            && !trace.contains(dir.to_str().unwrap()),
        "{trace}"
    );
}

#[test]
fn a_separator_after_a_script_reaches_the_program() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    fs::write(dir.join("echo.lis"), ARGUMENT_ECHO).unwrap();

    let output = lis_in(dir, &["run", "echo.lis", "--", "alpha"]);

    assert!(output.status.success(), "{}", combined(&output));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "--|alpha");
}

#[cfg(unix)]
fn executable_script(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join(name);
    fs::write(&path, format!("#!/usr/bin/env -S lis run\n\n{body}")).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).unwrap();
    path
}

#[cfg(unix)]
fn lis_on_path() -> PathBuf {
    let build = Command::new("cargo")
        .args([
            "build",
            "-p",
            "lisette",
            "--quiet",
            "--message-format=json-render-diagnostics",
        ])
        .current_dir(repo())
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to build lisette");
    assert!(build.status.success(), "{}", combined(&build));

    let executable = String::from_utf8_lossy(&build.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["target"]["name"] == "lis")
        .filter_map(|message| Some(PathBuf::from(message["executable"].as_str()?)))
        .next_back()
        .expect("cargo did not report where it put `lis`");

    executable
        .parent()
        .expect("the `lis` executable has a parent directory")
        .to_path_buf()
}

#[cfg(unix)]
fn env_available() -> bool {
    Path::new("/usr/bin/env").exists()
}

#[cfg(unix)]
#[test]
fn an_executable_script_runs_through_its_shebang() {
    if !go_available() || !env_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    let bin = lis_on_path();

    for name in ["greet.lis", "backup"] {
        let script = executable_script(dir, name, ARGUMENT_ECHO);

        let output = Command::new(&script)
            .args(["alpha", "beta"])
            .env(
                "PATH",
                format!("{}:{}", bin.display(), env::var("PATH").unwrap()),
            )
            .env("NO_COLOR", "1")
            .output()
            .expect("failed to execute the script");

        assert!(output.status.success(), "`{name}`: {}", combined(&output));
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            "alpha|beta",
            "`{name}`: {}",
            combined(&output)
        );
    }
}

#[test]
fn failed_guard_retries_each_matching_or_pattern_alternative() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("guard_retry.lis");
    fs::write(
        &source,
        r#"import "go:fmt"

fn pick(n: int, retry: fn() -> bool) -> int {
  match n {
    _ | 0 if retry() => 7,
    _ => -1,
  }
}

fn pick_pair(t: (int, int), retry: fn() -> bool) -> int {
  match t {
    (0, _) | (_, 0) if retry() => 7,
    _ => -1,
  }
}

fn pick_nested(t: (int, int), retry: fn() -> bool) -> int {
  match t {
    (0 | _, x) if retry() => x,
    _ => -1,
  }
}

fn main() {
  let mut calls = 0
  let second_call = || {
    calls += 1
    calls % 2 == 0
  }
  let single = pick(0, second_call)
  let single_calls = calls
  let pair = pick_pair((0, 0), second_call)
  let pair_calls = calls
  let nested = pick_nested((0, 7), second_call)
  fmt.Println(single, single_calls, pair, pair_calls, nested, calls)
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "7 2 7 4 7 6");
}

#[cfg(unix)]
#[test]
fn a_shebang_survives_check_format_emit_and_build() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let dir = scratch.path();
    let script = executable_script(dir, "greet.lis", GREETER);
    let source = fs::read_to_string(&script).unwrap();

    for args in [
        vec!["check", "greet.lis"],
        vec!["format", "--check", "greet.lis"],
        vec!["emit", "greet.lis"],
        vec!["build", "greet.lis", "-o", "greet.bin"],
    ] {
        let output = lis_in(dir, &args);
        assert!(output.status.success(), "{args:?}: {}", combined(&output));
    }

    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        source,
        "the shebang must round-trip through `lis format`"
    );
    let go = fs::read_to_string(dir.join("greet.go")).unwrap();
    assert!(
        !go.contains("#!"),
        "the shebang is a kernel instruction, not Go:\n{go}"
    );
}

#[test]
fn select_operand_order() {
    assert_generic_program_runs(
        r#"import "go:fmt"
fn channel(ch: Channel<int>) -> Channel<int> { fmt.Println("channel"); ch }
fn value() -> Option<int> { fmt.Println("value"); Some(7) }
fn test() -> Option<int> {
  let ch = Channel.buffered<int>(1)
  select {
    channel(ch).send(value()?) => {},
    _ => {},
  }
  Some(0)
}
fn main() { fmt.Println(test()) }
"#,
        "channel\nvalue\nSome(0)",
    );
}

#[test]
fn format_callback_effects() {
    assert_generic_program_runs(
        r#"import "go:fmt"
struct Item { change: fn() }
impl Item { fn String(self) -> string { self.change(); "item" } }
fn main() {
 let mut values = [1]
 let item = Item { change: || { values[0] = 2 } }
 fmt.Println(values[0], f"{item}")
 fmt.Println(values[0])
}
"#,
        "1 item\n2",
    );
}

#[test]
fn consumer_abi_invalidates_dependency_artifact() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    fs::create_dir_all(root.join("src/support")).unwrap();
    fs::write(
        root.join("lisette.toml"),
        "[project]\nname = \"audit\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/support/lib.lis"),
        "pub struct Provider {}\nimpl Provider { pub fn get(self) -> Option<int> { Some(42) } }\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.lis"),
        r#"import "go:fmt"
import "support"
fn main() { fmt.Println(support.Provider {}.get()) }
"#,
    )
    .unwrap();
    let initial = lis(root, "build");
    assert!(
        initial.status.success(),
        "{}",
        String::from_utf8_lossy(&initial.stderr)
    );
    let consumer = r#"import "go:fmt"
import "support"
interface Getter<T> { fn get() -> T }
fn use_get<G: Getter<Option<int>>>(g: G) -> Option<int> { g.get() }
fn main() { fmt.Println(use_get(support.Provider {})) }
"#;
    fs::write(root.join("src/main.lis"), consumer).unwrap();
    let warmed = lis(root, "build");
    assert!(
        warmed.status.success(),
        "{}",
        String::from_utf8_lossy(&warmed.stderr)
    );
    let warm_go = fs::read_to_string(root.join("target/support/lib.go")).unwrap();
    assert!(warm_go.contains("Get_"), "{warm_go}");
    assert_cold_build_matches(
        root,
        &["lisette.toml", "src/main.lis", "src/support/lib.lis"],
        &["build"],
        "target/support/lib.go",
    );
}

#[test]
fn consumer_comment_preserves_dependency_cache_and_modes_build() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    fs::create_dir_all(root.join("src/support")).unwrap();
    fs::write(
        root.join("lisette.toml"),
        "[project]\nname = \"cache_reuse\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/support/lib.lis"),
        "pub fn answer() -> int { 42 }\n",
    )
    .unwrap();
    let main =
        "import \"go:fmt\"\nimport \"support\"\nfn main() { fmt.Println(support.answer()) }\n";
    fs::write(root.join("src/main.lis"), main).unwrap();
    let build = lis(root, "build");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let cache = fs::read_dir(root.join("target/.lisette/cache"))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("support.cache"))
        .find(|path| path.exists())
        .expect("dependency semantic cache");
    let original_stamp = fs::metadata(&cache).unwrap().modified().unwrap();
    let original_bytes = fs::read(&cache).unwrap();
    fs::write(
        root.join("src/main.lis"),
        format!("{main}\n// consumer-only edit\n"),
    )
    .unwrap();
    let output = lis(root, "build");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fs::metadata(&cache).unwrap().modified().unwrap(),
        original_stamp,
        "consumer comment rewrote the dependency's semantic cache"
    );
    assert_eq!(fs::read(&cache).unwrap(), original_bytes);

    for mode in ["test", "build", "test", "build"] {
        let output = lis(root, mode);
        assert!(
            output.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_cold_build_matches(
        root,
        &["lisette.toml", "src/main.lis", "src/support/lib.lis"],
        &["test", "build"],
        "target/support/lib.go",
    );
}

#[test]
fn promoted_method_participates_in_adapter() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
struct Thing { n: int }
interface Opt { #[go(comma_ok)] fn find() -> Option<Ref<Thing>>; fn name() -> string }
struct Base {}
impl Base { fn name(self) -> string { "base" } }
struct Bar { embed Base, x: Option<Ref<Thing>> }
impl Bar { fn find(self) -> Option<Ref<Thing>> { self.x } }
fn show(o: Opt) -> string {
    match o.find() { Some(t) => fmt.Sprintf("%s %d", o.name(), t.n), None => o.name() }
}
fn main() {
    let b = Bar { Base: Base {}, x: Some(&Thing { n: 1 }) }
    fmt.Println(show(b))
}
"#,
        "base 1",
    );
}

#[test]
fn select_orders_arms_and_channel_propagation() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
fn channel(label: string, ch: Channel<int>, ok: bool) -> Option<Channel<int>> {
  fmt.Println(label)
  if ok { Some(ch) } else { None }
}
fn value() -> Option<int> { fmt.Println("value"); Some(7) }
fn run(ok: bool) -> Option<int> {
  let a = Channel.buffered<int>(1)
  let b = Channel.buffered<int>(1)
  let c = Channel.buffered<int>(1)
  select {
    channel("A", a, true)?.receive() => {},
    let Some(_) = channel("B", b, ok)?.receive() => {},
    channel("C", c, true)?.send(value()?) => { fmt.Println("sent") },
  }
  Some(0)
}
fn main() { fmt.Println(run(true)); fmt.Println(run(false)) }
"#,
        "A\nB\nC\nvalue\nsent\nSome(0)\nA\nB\nNone",
    );
}

#[test]
fn select_retry_evaluates_operands_once() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
fn channel(label: string, ch: Channel<int>) -> Channel<int> { fmt.Println(label); ch }
fn value() -> Option<int> { fmt.Println("value"); Some(7) }
fn run() -> Option<int> {
  let closed = Channel.buffered<int>(1)
  closed.close()
  let blocked = Channel.new<int>()
  select {
    let Some(_) = channel("closed", closed).receive() => { panic("closed matched Some") },
    channel("blocked", blocked).send(value()?) => { panic("unbuffered send") },
    _ => { fmt.Println("default") },
  }
  Some(0)
}
fn main() { fmt.Println(run()) }
"#,
        "closed\nblocked\nvalue\ndefault\nSome(0)",
    );
}

#[test]
fn callbacks_keep_their_propagation_regions() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    fs::create_dir_all(scratch.path().join("src")).unwrap();
    fs::write(
        scratch.path().join("lisette.toml"),
        "[project]\nname = \"callback_regions\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        scratch.path().join("src/main.lis"),
        r#"
import "go:fmt"
fn check(f: fn() -> Option<int>) -> bool { f().is_some() }
fn deferred(f: fn() -> Option<int>) { fmt.Println("defer", check(f)) }
fn shadow(panic: fn() -> int) { let g = panic; fmt.Println(panic(), g()) }
fn main() {
  let bound: fn() -> Option<int> = || { let n = Some(1)?; Some(n) }
  let a = true && check(|| { let n = Some(1)?; Some(n) })
  let b = false || check(|| { let n = Some(1)?; Some(n) })
  let c = true && check(bound)
  let d = false || check(bound)
  let mut count = 0
  while count < 1 && check(|| { let n = Some(1)?; Some(n) }) { count += 1 }
  while count < 2 && check(bound) { count += 1 }
  defer deferred(|| { let n = Some(1)?; Some(n) })
  defer deferred(bound)
  fmt.Println(a, b, c, d, count)
  shadow(|| 7)
}
"#,
    )
    .unwrap();
    fs::write(
        scratch.path().join("src/callbacks.test.lis"),
        r#"
#[test]
fn assertions() {
  let bound: fn() -> Option<int> = || { let n = Some(1)?; Some(n) }
  assert check(|| { let n = Some(1)?; Some(n) })
  assert check(bound)
}
"#,
    )
    .unwrap();
    let run = lis(scratch.path(), "run");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&run.stdout).trim(),
        "true true true true 2\n7 7\ndefer true\ndefer true"
    );
    let test = lis(scratch.path(), "test");
    assert!(
        test.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&test.stdout),
        String::from_utf8_lossy(&test.stderr)
    );
}

#[test]
fn adapter_keys_preserve_packages_and_erase_permissions() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    for package in ["a", "b"] {
        fs::create_dir_all(root.join(format!("src/{package}"))).unwrap();
        fs::write(
            root.join(format!("src/{package}/lib.lis")),
            "pub struct Item { pub n: int }\n",
        )
        .unwrap();
    }
    fs::write(
        root.join("lisette.toml"),
        "[project]\nname = \"adapter_identity\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.lis"),
        r#"
import "go:fmt"
import "a"
import "b"
struct Thing { n: int }
interface View { #[go(comma_ok)] fn find() -> Option<Ref<Thing>> }
struct Bar<T> { x: Option<Ref<Thing>>, items: Slice<T> }
impl<T> Bar<T> { fn find(self) -> Option<Ref<Thing>> { self.x } }
fn show(v: View) -> int { match v.find() { Some(thing) => thing.n, None => 0 } }
fn main() {
  let mut one: Bar<a.Item> = Bar { x: Some(&Thing { n: 1 }), items: [] }
  let two: Bar<b.Item> = Bar { x: Some(&Thing { n: 2 }), items: [] }
  let writable: mut Ref<Bar<a.Item>> = &one
  fmt.Println(show(&one), show(writable), show(&two))
}
"#,
    )
    .unwrap();
    let run = lis(root, "run");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "1 1 2");
    let source = fs::read_to_string(root.join("target/main.go")).unwrap();
    let adapters = source
        .lines()
        .filter(|line| line.starts_with("type ") && line.contains("barViewAdapter"))
        .count();
    assert_eq!(
        adapters, 2,
        "same package types share across permissions, different packages do not:\n{source}"
    );
}

#[test]
fn ref_alias_interface_witness() {
    assert_generic_program_runs(
        r#"import "go:fmt"
interface Named { fn name() -> string }
struct P { n: string }
impl P { fn name(self) -> string { self.n } }
type RP = Ref<P>
fn show(n: Named) -> string { n.name() }
fn get(p: RP) -> Named { p }
fn main() {
  let p = P { n: "x" }
  let r: RP = &p
  fmt.Println(show(r), get(&p).name())
}
"#,
        "x x",
    );
}

#[test]
fn nested_ref_alias_interface_witness() {
    assert_generic_program_runs(
        r#"import "go:fmt"
struct Thing { n: int }
type RThing = Ref<Thing>
interface Opt2<T> { fn find() -> Option<T> }
struct Bar<T> { x: Option<T> }
impl<T> Bar<T> { fn find(self) -> Option<T> { self.x } }
struct Hold { o: Opt2<RThing> }
fn show(o: Opt2<RThing>) -> int { match o.find() { Some(t) => t.n, None => -1 } }
fn mk(b: Bar<RThing>) -> Opt2<RThing> { b }
fn main() {
  let b: Bar<RThing> = Bar { x: Some(&Thing { n: 4 }) }
  let h = Hold { o: b }
  fmt.Println(show(b), show(mk(b)), show(h.o))
}
"#,
        "4 4 4",
    );
}

#[test]
fn ref_alias_pointer_receiver_witness() {
    assert_generic_program_runs(
        r#"import "go:fmt"
import "go:strings"
type SB = Ref<strings.Builder>
fn as_stringer(b: SB) -> fmt.Stringer { b }
fn main() {
  let mut b = strings.Builder{}
  b.WriteString("hey")
  fmt.Println(as_stringer(&b).String())
}
"#,
        "hey",
    );
}

#[test]
fn writable_argument_scalar_copies() {
    assert_generic_program_runs(
        r#"import "go:fmt"
struct Counter { n: int, items: mut Slice<int> }
impl Counter {
  fn add(self: mut Ref<Counter>, k: int) { self.n += k }
  fn put(self: mut Ref<Counter>, k: int) { self.items[0] = k }
}
fn grow(xs: mut Slice<int>, n: int) { xs[0] = n }
fn bump(c: mut Ref<Counter>, k: int) { c.n += k }
fn main() {
  let mut c = Counter { n: 1, items: [0] }
  c.add(c.n)
  c.put(c.items[0])
  grow(c.items, c.items[0])
  let mut xs = [5, 6]
  grow(xs, xs[1])
  bump(&c, c.n)
  fmt.Println(c.n, c.items, xs)
}
"#,
        "4 [0] [6 6]",
    );
}

#[test]
fn synthesized_equals_invalidates_sibling_artifact() {
    if !go_available() {
        return;
    }
    for lint in [false, true] {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        for dir in ["src/p", "src/s"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"equals_cache\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            root.join("src/p/lib.lis"),
            r#"pub struct X { pub v: int }
impl X { fn equals(self, other: X) -> bool { self.v == other.v } }
pub fn same(a: X, b: X) -> bool { a.equals(b) }
"#,
        )
        .unwrap();
        let consumer = r#"import "go:fmt"
import "p"
import "s"
fn main() { fmt.Println(p.same(p.X { v: 1 }, p.X { v: 1 }), s.s()) }
"#;
        fs::write(root.join("src/main.lis"), consumer).unwrap();
        let sibling = if lint {
            "pub fn s() -> int { let unused = 1; 1 }\n"
        } else {
            "pub fn s() -> int { 1 }\n"
        };
        fs::write(root.join("src/s/lib.lis"), sibling).unwrap();
        let first = lis(root, "build");
        assert!(
            first.status.success(),
            "{}",
            String::from_utf8_lossy(&first.stderr)
        );
        let initial_go = fs::read_to_string(root.join("target/p/lib.go")).unwrap();
        assert!(initial_go.contains("func (x X) equals("), "{initial_go}");
        for derived in [true, false] {
            let source = if derived {
                format!("#[equality]\npub struct Y {{ pub v: int }}\n{sibling}")
            } else {
                sibling.to_string()
            };
            fs::write(root.join("src/s/lib.lis"), source).unwrap();

            for _ in 0..2 {
                let warm = lis(root, "build");
                assert!(
                    warm.status.success(),
                    "lint={lint}, derived={derived}: {}",
                    String::from_utf8_lossy(&warm.stderr)
                );
            }
            let warm_go = fs::read_to_string(root.join("target/p/lib.go")).unwrap();
            let selector = if derived { "Equals" } else { "equals" };
            assert!(
                warm_go.contains(&format!("func (x X) {selector}(")),
                "{warm_go}"
            );
            assert_cold_build_matches(
                root,
                &[
                    "lisette.toml",
                    "src/main.lis",
                    "src/p/lib.lis",
                    "src/s/lib.lis",
                ],
                &["build"],
                "target/p/lib.go",
            );
        }
    }
}

#[test]
fn contains_preserves_plain_and_custom_evaluation() {
    assert_generic_program_runs(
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
"#,
        "1 true\n9\n1 false\n7",
    );
}

#[test]
fn read_only_reference_before_value_copy_and_mutation() {
    assert_generic_program_runs(
        r#"import "go:fmt"
struct Data { n: int }
fn inspect(value: Ref<Data>) -> int { value.n }
fn bump(value: mut Ref<Data>) -> int { value.n += 1; value.n }
fn main() {
    let mut data = Data { n: 1 }
    let triple = (inspect(&data), data, bump(&data))
    fmt.Println(triple.0, triple.1.n, triple.2)
}
"#,
        "1 1 2",
    );
}

#[test]
fn identity_alias_in_recursive_interface() {
    assert_generic_program_runs(
        r#"import "go:fmt"
type Id<T> = T
interface Stream<T> { fn next() -> Option<T>; fn rest() -> Stream<Id<T>> }
fn main() { fmt.Println("ok") }
"#,
        "ok",
    );
}

#[test]
fn ref_aliases_use_concrete_interface_adapter_methods() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Foo<T> { fn get() -> T }
struct Bar { n: int }
impl Bar { fn get(self: Ref<Bar>) -> Result<int, error> { Ok(self.n) } }
type RB = Ref<Bar>
type R<T> = Ref<T>
type RR = R<Bar>
type MB = mut Ref<Bar>
fn show(foo: Foo<Result<int, error>>) { fmt.Println(foo.get()) }
fn converted(r: RB) -> Foo<Result<int, error>> { r }
fn main() {
  let mut b = Bar { n: 1 }
  let r: RB = &b
  let rr: RR = &b
  let m: MB = &b
  show(r)
  show(rr)
  show(m)
  show(converted(r))
  let xs: Slice<Foo<Result<int, error>>> = [r]
  show(xs[0])
  let opt: Option<Foo<Result<int, error>>> = Some(r)
  if let Some(foo) = opt { show(foo) }
  let pair: (Foo<Result<int, error>>, int) = (r, 0)
  show(pair.0)
}
"#,
        "Ok(1)\nOk(1)\nOk(1)\nOk(1)\nOk(1)\nOk(1)\nOk(1)",
    );
}

#[test]
fn ref_aliases_instantiate_generic_impl_receivers() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Show { fn show() -> string }
struct Box<T> { v: T }
impl<T> Box<T> { fn show(self) -> string { fmt.Sprint(self.v) } }
type RB = Ref<Box<int>>
fn show(s: Show) { fmt.Println(s.show()) }
fn main() {
  let b = Box { v: 4 }
  let r: RB = &b
  show(r)
  let direct: Ref<Box<int>> = &b
  show(direct)
}
"#,
        "4\n4",
    );
}

#[test]
fn dispatched_bound_converts_to_parent_interface() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
import "go:io"
interface Base { fn fetch(fail: bool) -> Partial<int, error> }
interface Child {
  embed Base
  fn name() -> string
}
struct Source {}
impl Source {
  fn fetch(self, fail: bool) -> Partial<int, error> {
    if fail { Partial.Err(io.EOF) } else { Partial.Both(0, io.EOF) }
  }
  fn name(self) -> string { "s" }
}
fn take(b: Base) -> Base { b }
fn widen<T: Child>(source: T) -> Base { take(source as Base) }
fn main() {
  let b = widen(Source {})
  fmt.Println(b.fetch(false).is_both())
}
"#,
        "true",
    );
}

#[test]
fn channel_send_converts_value_to_interface_element() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Named { fn name() -> string }
struct P { n: string }
impl P { fn name(self) -> string { self.n } }
struct S {}
impl S { fn String(self) -> string { "s" } }
fn main() {
  let ch = Channel.buffered<Named>(2)
  ch.send(P { n: "x" })
  ch.send(P { n: "y" } as Named)
  if let Some(first) = ch.receive() { fmt.Println(first.name()) }
  if let Some(second) = ch.receive() { fmt.Println(second.name()) }
  let stringers = Channel.buffered<fmt.Stringer>(1)
  stringers.send(S {})
  if let Some(s) = stringers.receive() { fmt.Println(s.String()) }
}
"#,
        "x\ny\ns",
    );
}

#[test]
fn generic_argument_converts_value_to_interface_type_argument() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
interface Named { fn name() -> string }
struct P { n: string }
impl P { fn name(self) -> string { self.n } }
fn second<T>(_first: T, value: T) -> T { value }
fn show(x: Named) { fmt.Println(x.name()) }
fn main() {
  let q: Named = P { n: "q" }
  show(second(q, P { n: "x" }))
  show(second(P { n: "y" } as Named, P { n: "z" }))
}
"#,
        "x\nz",
    );
}

#[test]
fn tuple_binding_return_wraps_interface_adapter() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
struct Thing { n: int }
interface Opt { #[go(comma_ok)] fn find() -> Option<Ref<Thing>> }
struct Bar { x: Option<Ref<Thing>> }
impl Bar { fn find(self) -> Option<Ref<Thing>> { self.x } }
fn pair(b: Bar) -> (Opt, int) {
  let t = (b, 1)
  t
}
fn main() {
  let b = Bar { x: Some(&Thing { n: 1 }) }
  let (opt, n) = pair(b)
  fmt.Println(opt.find().is_some(), n)
}
"#,
        "true 1",
    );
}

fn assert_cold_build_matches(root: &Path, sources: &[&str], commands: &[&str], generated: &str) {
    let cold = tempfile::tempdir().unwrap();
    for name in sources {
        let destination = cold.path().join(name);
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        fs::copy(root.join(name), destination).unwrap();
    }
    for command in commands {
        let output = lis(cold.path(), command);
        assert!(
            output.status.success(),
            "cold {command}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(
        fs::read_to_string(root.join(generated)).unwrap(),
        fs::read_to_string(cold.path().join(generated)).unwrap()
    );
}

fn run_script(name: &str, source: &str) -> String {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join(name);
    fs::write(&path, source).unwrap();
    let output = lis(&path, "run");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    stdout
}

#[test]
fn go_interface_value_goes_into_option_slots() {
    if !go_available() {
        return;
    }
    let stdout = run_script(
        "fileserver.lis",
        r#"
import "go:fmt"
import "go:net"
import "go:net/http"

fn serve(root: string) -> Result<(), error> {
  let listener = net.Listen("tcp", "127.0.0.1:0")?
  listener.Close()
  http.Serve(listener, http.FileServer(http.Dir(root)))
}

fn has_handler(handler: Option<http.Handler>) -> bool {
  handler.is_some()
}

fn tail() -> Option<http.Handler> {
  http.FileServer(http.Dir("."))
}

fn pair() -> (Option<http.Handler>, int) {
  (http.FileServer(http.Dir(".")), 1)
}

fn main() {
  let reader: Option<http.Handler> = http.FileServer(http.Dir("."))
  let server = http.Server { Addr: ":0", Handler: http.FileServer(http.Dir(".")), .. }
  fmt.Println(serve(".").is_err(), reader.is_some(), server.Addr)
  fmt.Println(has_handler(http.FileServer(http.Dir("."))))
  let (handler, n) = pair()
  fmt.Println(tail().is_some(), handler.is_some(), n)
}
"#,
    );
    assert_eq!(stdout.trim(), "true true :0\ntrue\ntrue true 1");
}

const ADAPTED_BAR: &str = r#"
import "go:fmt"
struct Thing { n: int }
interface Opt { #[go(comma_ok)] fn find() -> Option<Ref<Thing>> }
struct Bar { x: Option<Ref<Thing>> }
impl Bar { fn find(self) -> Option<Ref<Thing>> { self.x } }
"#;

fn assert_adapted_bar_runs(source: &str, expected: &str) {
    assert_generic_program_runs(&format!("{ADAPTED_BAR}{source}"), expected);
}

#[test]
fn tail_binding_in_if_arm_converts_to_interface() {
    assert_adapted_bar_runs(
        r#"
fn pick(b: Bar, c: bool, d: bool) -> Opt {
  if d {
    let t = if c { b } else { b }
    t
  } else {
    let u = match c { true => b, false => b }
    u
  }
}
fn main() {
  let b = Bar { x: Some(&Thing { n: 1 }) }
  fmt.Println(pick(b, true, false).find().is_some(), pick(b, false, true).find().is_some())
}
"#,
        "true true",
    );
}

#[test]
fn tail_binding_in_if_arm_converts_tuple_element() {
    assert_adapted_bar_runs(
        r#"
fn pick(b: Bar, c: bool, d: bool) -> (Opt, int) {
  if d {
    let t = if c { (b, 1) } else { (b, 2) }
    t
  } else {
    (b, 3)
  }
}
fn main() {
  let b = Bar { x: Some(&Thing { n: 1 }) }
  let (o, n) = pick(b, true, true)
  fmt.Println(o.find().is_some(), n)
}
"#,
        "true 1",
    );
}

#[test]
fn tail_binding_in_match_arm_converts_to_interface() {
    assert_adapted_bar_runs(
        r#"
fn pick(b: Bar, c: int) -> Opt {
  match c {
    0 => {
      let t = if c == 0 { b } else { b }
      t
    },
    _ => b,
  }
}
fn main() {
  let b = Bar { x: Some(&Thing { n: 1 }) }
  fmt.Println(pick(b, 0).find().is_some())
}
"#,
        "true",
    );
}

#[test]
fn tail_binding_in_if_let_arm_converts_to_interface() {
    assert_adapted_bar_runs(
        r#"
fn pick(o: Option<int>, b: Bar) -> Opt {
  if let Some(n) = o {
    let t = match n { 0 => b, _ => b }
    t
  } else {
    b
  }
}
fn main() {
  let b = Bar { x: Some(&Thing { n: 1 }) }
  fmt.Println(pick(Some(0), b).find().is_some())
}
"#,
        "true",
    );
}

#[test]
fn tail_binding_in_closure_arm_converts_to_interface() {
    assert_adapted_bar_runs(
        r#"
fn main() {
  let b = Bar { x: Some(&Thing { n: 1 }) }
  let f = |c: bool| -> Opt {
    if c {
      let t = if c { b } else { b }
      t
    } else { b }
  }
  fmt.Println(f(true).find().is_some())
}
"#,
        "true",
    );
}

#[test]
fn tail_binding_in_if_arm_wraps_implicit_some() {
    assert_generic_program_runs(
        r#"
import "go:fmt"
import "go:io"
import "go:os"
fn pick(c: bool, d: bool) -> Option<io.Writer> {
  let w: io.Writer = os.Stdout
  if d {
    let t = if c { w } else { w }
    t
  } else {
    None
  }
}
fn main() {
  fmt.Println(pick(true, true).is_some(), pick(true, false).is_some())
}
"#,
        "true false",
    );
}

#[test]
fn const_from_another_package_folds_in_each_package() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/a")).unwrap();
    fs::create_dir_all(project.join("src/b")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"consts\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/a/a.lis"),
        r#"
pub const K: int = 4
pub const B: bool = K == 4
pub const J: int = K * 2 + 1
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/b/b.lis"),
        r#"
import "a"

pub const C = a.B
pub const Q = a.J << 1
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"
import "go:fmt"
import "b"
fn main() {
  fmt.Println(b.C, b.Q)
}
"#,
    )
    .unwrap();
    let output = lis_run(&project, scratch.path(), &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "lis run failed:\nstdout: {stdout}\nstderr: {stderr}"
    );
    assert_eq!(stdout.trim(), "true 18", "stderr: {stderr}");
}

#[test]
fn shift_of_untyped_constant_by_variable_prints_count_type_value() {
    if !go_available() {
        return;
    }
    let stdout = run_script(
        "shift.lis",
        r#"
import "go:fmt"

struct Tiny(int8)

fn grow(n: Tiny) -> Tiny {
  let x: Tiny = 1 << n
  x
}

fn main() {
  let n: uint = 63
  let v = 1 << n
  let w: uint = v
  let c: uint64 = 1 << 63
  fmt.Println(w, w / 2, c, grow(Tiny(3)))
}
"#,
    );
    assert_eq!(
        stdout.trim(),
        "9223372036854775808 4611686018427387904 9223372036854775808 8"
    );
}

#[test]
fn shift_of_constant_min_call_in_float_cast_builds() {
    if !go_available() {
        return;
    }
    let stdout = run_script(
        "shift.lis",
        r#"
import "go:fmt"

struct N(uint)

const B: N = 64

fn main() {
  let _ = (1 << (64 as uint)) - 1
  let wide: uint = (1 << B.0) - 1
  fmt.Println(wide, (1 << (('a' as string).length() + 62)) - 1)
  let n: uint = 3
  fmt.Println((min(1, 2) << n) as float64, ((1) << n) as float64)
  let max: uint = (1 << (64 as uint)) - 1
  fmt.Println((1 << ("".length() + 63)) - 1, max)
}
"#,
    );
    assert_eq!(
        stdout.trim(),
        "18446744073709551615 9223372036854775807\n8 8\n9223372036854775807 18446744073709551615"
    );
}

#[test]
fn method_called_through_type_of_another_package_runs() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/shapes")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"ufcs\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/shapes/shapes.lis"),
        r#"pub struct Rect { pub w: int, pub h: int }

impl Rect {
  pub fn new(w: int, h: int) -> Rect { Rect { w, h } }
  pub fn area(self) -> int { self.w * self.h }
}

pub interface Shape {
  fn area() -> int
}
"#,
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:fmt"
import "shapes"

fn main() {
  let r = shapes.Rect.new(2, 3)
  fmt.Println(shapes.Rect.area(r))
  let f = shapes.Rect.area
  fmt.Println(f(r))
  let s: shapes.Shape = r
  fmt.Println(shapes.Shape.area(s))
}
"#,
    )
    .unwrap();
    let output = lis(&project, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "6\n6\n6");
}

#[test]
fn interface_method_value_takes_receiver_and_runs() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("shape.lis");
    fs::write(
        &source,
        r#"import "go:fmt"

interface Shape {
  fn area() -> int
}

struct Sq { s: int }
impl Sq { fn area(self) -> int { self.s * self.s } }

fn main() {
  let s: Shape = Sq { s: 3 }
  let f = Shape.area
  fmt.Println(f(s))
  fmt.Println(Shape.area(s))
  fmt.Println(error.Error(fmt.Errorf("boom")))
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "9\n9\nboom");
}

fn toolchain_env() -> Vec<(String, String)> {
    let real_home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let mut vars: Vec<(String, String)> = [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")]
        .into_iter()
        .map(|(key, default)| {
            let value = env::var_os(key)
                .map(PathBuf::from)
                .unwrap_or_else(|| real_home.join(default));
            (key.to_string(), value.display().to_string())
        })
        .collect();
    if let Ok(output) = Command::new("go")
        .args(["env", "GOCACHE", "GOMODCACHE", "GOPATH"])
        .output()
    {
        vars.extend(
            ["GOCACHE", "GOMODCACHE", "GOPATH"]
                .into_iter()
                .zip(String::from_utf8_lossy(&output.stdout).lines())
                .map(|(key, value)| (key.to_string(), value.to_string())),
        );
    }
    vars
}

fn lis_with_home(home: &Path, project: &Path, args: &[&str]) -> Output {
    Command::new("cargo")
        .args(["run", "--quiet", "--manifest-path"])
        .arg(repo().join("Cargo.toml"))
        .args(["-p", "lisette", "--"])
        .args(args)
        .arg(project)
        .envs(toolchain_env())
        .env("HOME", home)
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to invoke lisette")
}

fn cache_project(root: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let project = root.join("proj");
    fs::create_dir_all(&project).unwrap();
    fs::write(
        project.join("lisette.toml"),
        format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
    )
    .unwrap();
    for (relative, source) in files {
        let path = project.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    project
}

fn report(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn cached_go_variable_stays_assignable() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let project = cache_project(
        scratch.path(),
        "govar",
        &[(
            "src/main.lis",
            "import \"go:bufio\"\nimport \"go:fmt\"\n\nfn main() {\n  bufio.ErrAdvanceTooFar = fmt.Errorf(\"x\")\n}\n",
        )],
    );
    for run in ["cold", "warm"] {
        let output = lis_with_home(&home, &project, &["check"]);
        assert!(output.status.success(), "{run}: {}", report(&output));
    }
}

#[test]
fn cached_private_function_stays_private() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let project = cache_project(
        scratch.path(),
        "privatecache",
        &[
            (
                "src/dep/dep.lis",
                "pub fn shown() -> int { hidden() }\nfn hidden() -> int { 2 }\n",
            ),
            (
                "src/main.lis",
                "import \"dep\"\n\nfn main() {\n  let _ = dep.shown()\n}\n",
            ),
        ],
    );
    let first = lis_with_home(&home, &project, &["check"]);
    assert!(first.status.success(), "{}", report(&first));
    fs::write(
        project.join("src/main.lis"),
        "import \"dep\"\n\nfn main() {\n  let _ = dep.hidden()\n}\n",
    )
    .unwrap();
    let second = lis_with_home(&home, &project, &["check"]);
    assert!(!second.status.success(), "{}", report(&second));
    assert!(report(&second).contains("hidden"), "{}", report(&second));
}

#[test]
fn cached_diagnostics_keep_their_display_paths() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let project = cache_project(
        scratch.path(),
        "displaypaths",
        &[
            (
                "src/geometry/geometry.lis",
                "pub fn area(side: int) -> int {\n  let mut unused = side\n  side * side\n}\n",
            ),
            (
                "tests/api.test.lis",
                "import \"geometry\"\n\n#[test]\nfn area_is_square() {\n  let mut unused = geometry.area(2)\n}\n",
            ),
            (
                "src/main.lis",
                "import \"geometry\"\n\nfn main() {\n  let _ = geometry.area(2)\n}\n",
            ),
        ],
    );
    let diagnostics = || {
        let output = lis_with_home(&home, &project, &["check"]);
        report(&output)
            .lines()
            .filter(|line| !line.contains(" warnings · "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let cold = diagnostics();
    assert!(
        cold.contains("src/geometry/geometry.lis") && cold.contains("tests/api.test.lis"),
        "{cold}"
    );
    assert_eq!(diagnostics(), cold);
}

#[test]
fn renamed_module_reemits_import_paths() {
    if !go_available() {
        eprintln!("skipping renamed_module_reemits_import_paths: `go` not found");
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let project = cache_project(
        scratch.path(),
        "example.com/old",
        &[
            ("src/b/b.lis", "pub fn one() -> int { 1 }\n"),
            (
                "src/a/a.lis",
                "import \"b\"\n\npub fn two() -> int { b.one() + 1 }\n",
            ),
            (
                "src/main.lis",
                "import \"go:fmt\"\nimport \"a\"\n\nfn main() {\n  fmt.Println(a.two())\n}\n",
            ),
        ],
    );
    let first = lis_with_home(&home, &project, &["emit"]);
    assert!(first.status.success(), "{}", report(&first));
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"example.com/new\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let renamed = lis_with_home(&home, &project, &["emit"]);
    assert!(renamed.status.success(), "{}", report(&renamed));
    let go = fs::read_to_string(project.join("target/a/a.go")).unwrap();
    assert!(go.contains("\"example.com/new/b\""), "{go}");
}

#[test]
fn sourcemap_emit_is_not_reused_by_a_plain_emit() {
    if !go_available() {
        eprintln!("skipping sourcemap_emit_is_not_reused_by_a_plain_emit: `go` not found");
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let project = cache_project(
        scratch.path(),
        "sourcemaps",
        &[
            (
                "src/util/util.lis",
                "pub fn twice(n: int) -> int { n * 2 }\n",
            ),
            (
                "src/main.lis",
                "import \"go:fmt\"\nimport \"util\"\n\nfn main() {\n  fmt.Println(util.twice(21))\n}\n",
            ),
        ],
    );
    let go = project.join("target/util/util.go");
    for args in [&["emit"][..], &["emit", "--sourcemap"]] {
        let output = lis_with_home(&home, &project, args);
        assert!(output.status.success(), "{}", report(&output));
    }
    assert!(fs::read_to_string(&go).unwrap().contains("//line "));
    let plain = lis_with_home(&home, &project, &["emit"]);
    assert!(plain.status.success(), "{}", report(&plain));
    let source = fs::read_to_string(&go).unwrap();
    assert!(!source.contains("//line "), "{source}");
}

#[test]
fn global_caches_use_stable_names_and_prune_hashed_ones() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let global = home.join(".lisette/cache");
    fs::create_dir_all(&global).unwrap();
    let legacy_prelude = global.join("prelude_defs_4330e9_compiler_f709f8.bin");
    let legacy_stdlib = global.join("stdlib_defs_151b6b_compiler_f709f8_darwin_arm64.bin");
    let other_target = global.join("stdlib_defs_windows_amd64.bin");
    for path in [&legacy_prelude, &legacy_stdlib, &other_target] {
        fs::write(path, b"x").unwrap();
    }
    let project = cache_project(
        scratch.path(),
        "globalcache",
        &[(
            "src/main.lis",
            "import \"go:strings\"\n\nfn main() {\n  let _ = strings.TrimSpace(\" x \")\n}\n",
        )],
    );
    let host = lis_with_home(&home, &project, &["check"]);
    assert!(host.status.success(), "{}", report(&host));
    let linux = lis_with_home(&home, &project, &["check", "--target", "linux/amd64"]);
    assert!(linux.status.success(), "{}", report(&linux));
    let host_file = format!("stdlib_defs_{}.bin", stdlib::Target::host().cache_segment());
    assert_eq!(
        [
            global.join("prelude_defs.bin").is_file(),
            global.join(host_file).is_file(),
            global.join("stdlib_defs_linux_amd64.bin").is_file(),
            legacy_prelude.exists(),
            legacy_stdlib.exists(),
            fs::read(&other_target).unwrap() == b"x",
        ],
        [true, true, true, false, false, true]
    );
}

#[test]
fn cached_go_stdlib_keeps_unsupported_symbol_hints() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let project = cache_project(
        scratch.path(),
        "unsupportedhint",
        &[(
            "src/main.lis",
            "import \"go:errors\"\n\nfn main() {\n  let _ = errors.As\n}\n",
        )],
    );
    for run in ["cold", "warm"] {
        let output = lis_with_home(&home, &project, &["check"]);
        assert!(!output.status.success(), "{run}: {}", report(&output));
        assert!(
            report(&output).contains("errors.AsType"),
            "{run}: {}",
            report(&output)
        );
    }
}

fn write_mistyped_script(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "fn main() {\n  let _x: int = \"s\"\n}\n").unwrap();
}

#[cfg(unix)]
fn lis_from_deleted_cwd(args: &[&str]) -> Output {
    let scratch = tempfile::tempdir().unwrap();
    let gone = scratch.path().join("gone");
    fs::create_dir(&gone).unwrap();
    Command::new("sh")
        .arg("-c")
        .arg("cd \"$1\" && rmdir \"$1\" && shift && exec \"$@\"")
        .arg("sh")
        .arg(&gone)
        .arg(_harness::lis_binary())
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .expect("failed to invoke lisette")
}

#[test]
fn script_diagnostics_name_the_file_relative_to_the_cwd() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    write_mistyped_script(&dir.join("scripts/bad.lis"));
    write_mistyped_script(&dir.join("bad.lis"));

    for (script, shown) in [
        (dir.join("scripts/bad.lis"), "[scripts/bad.lis:"),
        (dir.join("bad.lis"), "[bad.lis:"),
    ] {
        let out = combined(&lis_in(dir, &["check", script.to_str().unwrap()]));
        assert!(out.contains(shown), "expected `{shown}`: {out}");
    }
}

#[test]
fn script_diagnostics_outside_the_cwd_name_the_file_as_given() {
    let scratch = tempfile::tempdir().unwrap();
    let script = scratch.path().join("scripts/bad.lis");
    write_mistyped_script(&script);
    let elsewhere = tempfile::tempdir().unwrap();

    let out = combined(&lis_in(
        elsewhere.path(),
        &["check", script.to_str().unwrap()],
    ));
    assert!(out.contains(&format!("[{}:", script.display())), "{out}");
}

#[cfg(unix)]
#[test]
fn script_diagnostics_through_a_symlink_name_the_file_relative_to_the_cwd() {
    let scratch = tempfile::tempdir().unwrap();
    let real = scratch.path().join("real");
    write_mistyped_script(&real.join("scripts/bad.lis"));
    let link = scratch.path().join("link");
    symlink(&real, &link).unwrap();

    let script = link.join("scripts/bad.lis");
    let out = combined(&lis_in(&real, &["check", script.to_str().unwrap()]));
    assert!(out.contains("[scripts/bad.lis:"), "{out}");
}

#[cfg(unix)]
#[test]
fn script_diagnostics_from_a_deleted_cwd_name_the_file_as_given() {
    let scratch = tempfile::tempdir().unwrap();
    let script = scratch.path().join("bad.lis");
    write_mistyped_script(&script);

    let out = combined(&lis_from_deleted_cwd(&["check", script.to_str().unwrap()]));
    assert!(out.contains(&format!("[{}:", script.display())), "{out}");
}

fn scaffold_display_project(root: &Path) -> PathBuf {
    let project = root.join("proj");
    fs::create_dir_all(project.join("src/package_x")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"paths\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"package_x\"\n\nfn main() {\n  helper()\n  package_x.run()\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/helpers.lis"),
        "fn helper() {\n  let _x: int = \"s\"\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/package_x/lib.lis"),
        "pub fn run() {\n  let _y: int = \"s\"\n}\n",
    )
    .unwrap();
    project
}

#[test]
fn project_diagnostics_name_files_relative_to_the_cwd() {
    let scratch = tempfile::tempdir().unwrap();
    let project = scaffold_display_project(scratch.path());

    let from_project = combined(&lis_in(&project, &["check", "."]));
    for shown in ["[src/helpers.lis:", "[src/package_x/lib.lis:"] {
        assert!(
            from_project.contains(shown),
            "expected `{shown}`: {from_project}"
        );
    }

    let from_parent = combined(&lis_in(scratch.path(), &["check", "proj"]));
    for shown in ["[proj/src/helpers.lis:", "[proj/src/package_x/lib.lis:"] {
        assert!(
            from_parent.contains(shown),
            "expected `{shown}`: {from_parent}"
        );
    }
}

#[test]
fn external_test_diagnostics_name_files_relative_to_the_cwd() {
    let scratch = tempfile::tempdir().unwrap();
    let project = scaffold_display_project(scratch.path());
    fs::create_dir_all(project.join("tests")).unwrap();
    fs::write(
        project.join("tests/api.test.lis"),
        "#[test]\nfn t() {\n  let _z: int = \"s\"\n}\n",
    )
    .unwrap();

    let out = combined(&lis_in(&project, &["check", "."]));
    assert!(out.contains("[tests/api.test.lis:"), "{out}");
}

#[test]
fn project_diagnostics_outside_the_cwd_name_files_by_absolute_path() {
    let scratch = tempfile::tempdir().unwrap();
    let project = scaffold_display_project(scratch.path());
    let elsewhere = tempfile::tempdir().unwrap();

    let out = combined(&lis_in(
        elsewhere.path(),
        &["check", project.to_str().unwrap()],
    ));
    let canonical = project.canonicalize().unwrap();
    for file in ["src/helpers.lis", "src/package_x/lib.lis"] {
        let shown = format!("[{}:", canonical.join(file).display());
        assert!(out.contains(&shown), "expected `{shown}`: {out}");
    }
}

#[cfg(unix)]
#[test]
fn project_diagnostics_through_a_symlink_name_files_relative_to_the_cwd() {
    let scratch = tempfile::tempdir().unwrap();
    let real = scratch.path().join("real");
    scaffold_display_project(&real);
    let link = scratch.path().join("link");
    symlink(&real, &link).unwrap();

    let project = link.join("proj");
    let out = combined(&lis_in(&real, &["check", project.to_str().unwrap()]));
    for shown in ["[proj/src/helpers.lis:", "[proj/src/package_x/lib.lis:"] {
        assert!(out.contains(shown), "expected `{shown}`: {out}");
    }
}

#[cfg(unix)]
#[test]
fn project_diagnostics_from_a_deleted_cwd_name_files_by_file_name() {
    let scratch = tempfile::tempdir().unwrap();
    let project = scaffold_display_project(scratch.path());

    let out = combined(&lis_from_deleted_cwd(&["check", project.to_str().unwrap()]));
    for shown in ["[helpers.lis:", "[lib.lis:"] {
        assert!(out.contains(shown), "expected `{shown}`: {out}");
    }
}

#[test]
fn an_advisory_alone_neither_fails_check_nor_blocks_run() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    let negated = "  if !(a == b) {\n    fmt.Println(\"differ\")\n  }\n";
    fs::write(
        dir.join("advice.lis"),
        format!("import \"go:fmt\"\n\nfn main() {{\n  let a = 1\n  let b = 2\n{negated}}}\n"),
    )
    .unwrap();
    fs::write(
        dir.join("mixed.lis"),
        format!(
            "import \"go:fmt\"\n\nfn main() {{\n  let a = 1\n  let b = 2\n  let unused = 3\n{negated}  let _x: int = \"s\"\n}}\n"
        ),
    )
    .unwrap();

    let advice = lis_in(dir, &["check", "advice.lis"]);
    let out = combined(&advice);
    assert!(advice.status.success(), "{out}");
    assert!(out.contains("1 advisory · 1 file"), "{out}");

    let mixed = lis_in(dir, &["check", "mixed.lis"]);
    let out = combined(&mixed);
    assert!(!mixed.status.success(), "{out}");
    assert!(out.contains("1 error · 1 warning · 1 advisory"), "{out}");

    if !go_available() {
        return;
    }
    let run = lis_in(dir, &["run", "advice.lis"]);
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "differ");
}

#[test]
fn a_script_with_a_parse_error_reports_only_the_parse_error() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    fs::write(
        dir.join("broken.lis"),
        "fn main() {\n  let _x: int = \"s\"\n}\nfn incomplete(\n",
    )
    .unwrap();

    let out = combined(&lis_in(dir, &["check", "broken.lis"]));
    assert!(out.contains("parse.unexpected_token"), "{out}");
    assert!(!out.contains("infer.type_mismatch"), "{out}");
    assert!(out.contains("1 error · 1 file"), "{out}");
}

#[test]
fn loose_directory_check_skips_typedef_files() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    write_mistyped_script(&dir.join("a.lis"));
    fs::write(dir.join("types.d.lis"), "pub fn helper() -> int\n").unwrap();

    let out = combined(&lis_in(dir, &["check", "."]));
    assert!(out.contains("[a.lis:"), "{out}");
    assert!(!out.contains("types.d.lis"), "{out}");
}

#[test]
fn cached_serialized_struct_keeps_its_exported_field_names() {
    if !go_available() {
        eprintln!(
            "skipping cached_serialized_struct_keeps_its_exported_field_names: `go` not found"
        );
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/dep")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"sercache\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/dep/dep.lis"),
        "#[json]\npub struct FieldSide { get_item: string }\n\npub fn make_field_side() -> FieldSide {\n  FieldSide { get_item: \"f\" }\n}\n\npub struct MethodSide {}\n\nimpl MethodSide {\n  #[allow(non_snake_case_function)]\n  pub fn getItem(self) -> string {\n    \"m\"\n  }\n}\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        "import \"dep\"\n\nfn main() {\n  let _ = dep.make_field_side()\n  let _ = dep.MethodSide {}\n}\n",
    )
    .unwrap();
    let first = lis(&project, "build");
    assert!(first.status.success(), "{}", combined(&first));

    fs::write(
        project.join("src/main.lis"),
        "import \"dep\"\n\nstruct Outer { embed dep.FieldSide, embed dep.MethodSide }\n\npub interface Getter {\n  #[allow(non_snake_case_function)]\n  fn GetItem() -> string\n}\n\nfn use_it(_g: Getter) {}\n\nfn main() {\n  use_it(Outer { FieldSide: dep.make_field_side(), MethodSide: dep.MethodSide {} })\n}\n",
    )
    .unwrap();
    let out = combined(&lis(&project, "build"));
    assert!(out.contains("infer.interface_not_implemented"), "{out}");
}

#[test]
fn corrupt_package_cache_is_rebuilt() {
    if !go_available() {
        eprintln!("skipping corrupt_package_cache_is_rebuilt: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().unwrap();
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/dep")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"corruptcache\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/dep/dep.lis"),
        "pub fn answer() -> int {\n  42\n}\n",
    )
    .unwrap();
    let main = |n: u8| {
        format!(
            "import \"dep\"\nimport \"go:fmt\"\n\nfn main() {{\n  fmt.Println(dep.answer() + {n})\n}}\n"
        )
    };
    fs::write(project.join("src/main.lis"), main(0)).unwrap();
    let first = lis(&project, "build");
    assert!(first.status.success(), "{}", combined(&first));

    let cache = fs::read_dir(project.join("target/.lisette/cache"))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("dep.cache"))
        .find(|path| path.exists())
        .expect("first build should cache `dep`");
    fs::write(&cache, b"not a cache file").unwrap();

    fs::write(project.join("src/main.lis"), main(1)).unwrap();
    let run = lis(&project, "run");
    assert!(run.status.success(), "{}", combined(&run));
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "43");
}

#[test]
fn public_method_implements_private_interface() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("private_interface.lis");
    fs::write(
        &source,
        r#"import "go:fmt"

interface Shape {
  fn area() -> float64
  fn perimeter() -> float64
}

struct Square {
  side: float64,
}

impl Square {
  pub fn area(self) -> float64 {
    self.side * self.side
  }

  fn perimeter(self) -> float64 {
    self.side * 4.0
  }
}

struct Circle {
  r: float64,
}

impl Circle {
  fn area(self) -> float64 {
    self.r * self.r * 3.0
  }

  fn perimeter(self) -> float64 {
    self.r * 6.0
  }
}

fn total(shape: Shape) -> float64 {
  shape.area() + shape.perimeter()
}

fn main() {
  fmt.Println(total(Square { side: 1.0 }), total(Circle { r: 1.0 }))
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "5 9");
}

#[test]
fn public_method_shares_name_with_private_interface_method() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("shared_method_name.lis");
    fs::write(
        &source,
        r#"import "go:fmt"

interface Shape {
  fn area() -> float64
  fn perimeter() -> float64
}

struct Square {
  side: float64,
}

impl Square {
  fn area(self) -> float64 {
    self.side * self.side
  }

  fn perimeter(self) -> float64 {
    self.side * 4.0
  }
}

struct Room {
  width: float64,
}

impl Room {
  pub fn area(self) -> float64 {
    self.width * self.width
  }
}

fn total(shape: Shape) -> float64 {
  shape.area() + shape.perimeter()
}

fn main() {
  let room = Room { width: 2.0 }
  let square = Square { side: 1.0 }
  fmt.Println(room.area(), total(square))
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "4 5");
}

#[test]
fn promoted_method_of_impl_with_renamed_param_runs() {
    if !go_available() {
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let source = scratch.path().join("promoted_method.lis");
    fs::write(
        &source,
        r#"import "go:fmt"
struct Box<T> { pub value: T }
impl<V> Box<V> { pub fn get(self) -> V { self.value } }
struct Outer { embed Box<int> }
fn main() {
  let o = Outer { Box: Box { value: 5 } }
  let g = Outer.get
  fmt.Println(o.get(), g(o), Outer.get(o))
}
"#,
    )
    .unwrap();
    let output = lis(&source, "run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}\n{stderr}");
    assert_eq!(stdout.trim(), "5 5 5");
}

fn check_member_of_missing_package(siblings: &[&str]) -> Output {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    let mut main = String::from("import \"fmt\"\n");
    let mut sum = Vec::new();
    for name in siblings {
        fs::create_dir_all(project.join("src").join(name)).unwrap();
        fs::write(
            project.join("src").join(name).join(format!("{name}.lis")),
            format!("pub fn {name}() -> int {{ 1 }}\n"),
        )
        .unwrap();
        main.push_str(&format!("import \"{name}\"\n"));
        sum.push(format!("{name}.{name}()"));
    }
    main.push_str(&format!(
        "fn main() {{\n  let _ = {}\n  let _ = fmt.Println\n}}\n",
        sum.join(" + ")
    ));
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"missing\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), main).unwrap();
    lis(&project, "check")
}

fn assert_only_missing_package(output: &Output) {
    assert_rejected_at_check(output, "Package not found");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!combined.contains("Internal compiler error"), "{combined}");
}

#[test]
fn member_of_missing_package_reports_only_the_missing_package() {
    assert_only_missing_package(&check_member_of_missing_package(&["aa"]));
}

#[test]
fn member_of_missing_package_beside_three_packages_reports_only_the_missing_package() {
    assert_only_missing_package(&check_member_of_missing_package(&["aa", "bb", "cc"]));
}

#[test]
fn check_warns_about_a_package_that_nothing_imports() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src/orphan")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"orphancheck\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(project.join("src/main.lis"), "fn main() {}\n").unwrap();
    fs::write(
        project.join("src/orphan/orphan.lis"),
        "pub fn ping() -> int { 1 }\n",
    )
    .unwrap();

    let output = lis(&project, "check");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{combined}");
    assert!(
        combined.contains("resolve.unreachable_package"),
        "{combined}"
    );
}

#[test]
fn check_fix_applies_fixes_that_need_several_passes() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"fixpasses\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:crypto/x509"
import "go:fmt"
import "go:math"
import "go:strings"
import "go:os"

import "go:sort"

fn main() {
  let a = true
  let b = !!(!!a)
  let n = 3
  let d = n + 0 + 0
  let _ = b
  let _ = d
}
"#,
    )
    .unwrap();

    let first = lis_check_fix(&project, &[]);
    let stderr = String::from_utf8_lossy(&first.stderr);
    assert!(first.status.success(), "{stderr}");
    assert!(stderr.contains("Applied 10 fixes in 1 file"), "{stderr}");
    assert_eq!(
        fs::read_to_string(project.join("src/main.lis")).unwrap(),
        r#"

fn main() {
  let a = true
  let b = a
  let n = 3
  let d = n
  let _ = b
  let _ = d
}
"#
    );

    let second = lis_check_fix(&project, &[]);
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert!(stderr.contains("No fixes applied"), "{stderr}");
}

#[test]
fn check_fix_reports_remaining_errors() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = scratch.path().join("proj");
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(
        project.join("lisette.toml"),
        "[project]\nname = \"fixremaining\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        project.join("src/main.lis"),
        r#"import "go:sort"

fn main() {
  let x: int = "no"
  let _ = x
}
"#,
    )
    .unwrap();

    let output = lis_check_fix(&project, &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Applied 1 fix in 1 file"), "{stderr}");
    assert!(stderr.contains("Type mismatch"), "{stderr}");
    assert!(stderr.contains("1 error · 1 file"), "{stderr}");
}

#[test]
fn check_fix_with_deny_warnings_fails_on_remaining_warnings() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = cache_project(
        scratch.path(),
        "fixdeny",
        &[(
            "src/main.lis",
            r#"import "go:sort"

fn helper() {}

fn main() {}
"#,
        )],
    );

    let output = lis_check_fix(&project, &["--deny", "warnings"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("Applied 1 fix in 1 file"), "{stderr}");
    assert!(stderr.contains("Unused function"), "{stderr}");
}

#[test]
fn check_fix_with_unix_output_prints_remaining_diagnostics() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = cache_project(
        scratch.path(),
        "fixunix",
        &[(
            "src/main.lis",
            r#"import "go:sort"

fn main() {
  let x: int = "no"
  let _ = x
}
"#,
        )],
    );

    let output = lis_check_fix(&project, &["--output", "unix"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}\n{stderr}");
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(stdout.contains("infer.type_mismatch"), "{stdout}");
    assert!(
        !fs::read_to_string(project.join("src/main.lis"))
            .unwrap()
            .contains("go:sort")
    );
}

#[test]
fn check_fix_rewrites_every_rest_capture_without_as() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = cache_project(
        scratch.path(),
        "restfix",
        &[(
            "src/main.lis",
            r#"fn count(xs: Slice<int>) -> int {
  match xs {
    [_, ..rest] => 1 + rest.length(),
    [] => 0,
  }
}

fn total([first, ..others]: Array<int, 3>) -> int {
  first + others[0] + others[1]
}

fn main() {
  let numbers: Array<int, 3> = [1, 2, 3]
  let [_, ..tail] = numbers
  let _ = tail
  let _ = count([1, 2])
  let _ = total([1, 2, 3])
}
"#,
        )],
    );

    let check = lis(&project, "check");
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert_eq!(check.status.code(), Some(1), "{stderr}");
    assert_eq!(
        stderr.matches("Rest pattern capture without `as`").count(),
        3,
        "{stderr}"
    );

    let fixed = lis_check_fix(&project, &[]);
    let stderr = String::from_utf8_lossy(&fixed.stderr);
    assert!(fixed.status.success(), "{stderr}");
    assert!(stderr.contains("Applied 3 fixes in 1 file"), "{stderr}");
    assert_eq!(
        fs::read_to_string(project.join("src/main.lis")).unwrap(),
        r#"fn count(xs: Slice<int>) -> int {
  match xs {
    [_, .. as rest] => 1 + rest.length(),
    [] => 0,
  }
}

fn total([first, .. as others]: Array<int, 3>) -> int {
  first + others[0] + others[1]
}

fn main() {
  let numbers: Array<int, 3> = [1, 2, 3]
  let [_, .. as tail] = numbers
  let _ = tail
  let _ = count([1, 2])
  let _ = total([1, 2, 3])
}
"#
    );
}

#[test]
fn check_fix_removes_names_after_rest_in_struct_and_variant_patterns() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let source = |struct_rest: &str, variant_rest: &str| {
        format!(
            r#"struct Point {{ x: int, y: int }}

enum Shape {{ Rect(int, int) }}

fn f(p: Point, s: Shape) -> int {{
  let Point {{ x, {struct_rest} }} = p
  match s {{
    Shape.Rect(w, {variant_rest}) => x + w,
  }}
}}

fn main() {{
  let _ = f(Point {{ x: 1, y: 2 }}, Shape.Rect(3, 4))
}}
"#
        )
    };
    let project = cache_project(
        scratch.path(),
        "namedrest",
        &[("src/main.lis", &source("..rest", ".. as r"))],
    );

    let fixed = lis_check_fix(&project, &[]);
    let stderr = String::from_utf8_lossy(&fixed.stderr);
    assert!(fixed.status.success(), "{stderr}");
    assert!(stderr.contains("Applied 2 fixes in 1 file"), "{stderr}");
    assert_eq!(
        fs::read_to_string(project.join("src/main.lis")).unwrap(),
        source("..", "..")
    );
}

#[test]
fn check_fix_rewrites_rest_captures_past_the_parse_error_limit() {
    let scratch = tempfile::tempdir().expect("create temp dir");
    let functions = |rest: &str| {
        (0..60)
            .map(|index| format!("fn f{index}([_, {rest}]: Array<int, 2>) -> int {{ r[0] }}\n"))
            .collect::<String>()
    };
    let project = cache_project(
        scratch.path(),
        "restfixmany",
        &[("src/main.lis", &(functions("..r") + "\nfn main() {}\n"))],
    );

    let check = lis(&project, "check");
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert_eq!(
        stderr.matches("Rest pattern capture without `as`").count(),
        60,
        "{stderr}"
    );
    assert!(stderr.contains("60 errors · 1 file"), "{stderr}");

    let fixed = lis_check_fix(&project, &[]);
    let stderr = String::from_utf8_lossy(&fixed.stderr);
    assert!(stderr.contains("Applied 60 fixes in 1 file"), "{stderr}");
    assert_eq!(
        fs::read_to_string(project.join("src/main.lis")).unwrap(),
        functions(".. as r") + "\nfn main() {}\n",
    );
}

#[test]
fn check_and_build_agree_on_omitted_make_functions() {
    if !go_available() {
        eprintln!("skipping check_and_build_agree_on_omitted_make_functions: `go` not found");
        return;
    }

    let scratch = tempfile::tempdir().expect("create temp dir");
    let project = cache_project(
        scratch.path(),
        "makeagree",
        &[
            (
                "src/tokens/tokens.lis",
                r#"enum Token { Word(string) }

pub fn make_token_word(s: string) -> int {
  match ({ Token.Word })(s) {
    Token.Word(w) => w.length(),
  }
}
"#,
            ),
            (
                "src/main.lis",
                "import \"go:fmt\"\nimport \"tokens\"\n\nfn main() {\n  fmt.Println(tokens.make_token_word(\"abc\"))\n}\n",
            ),
        ],
    );

    for subcommand in ["check", "build", "check"] {
        let output = lis(&project, subcommand);
        assert!(
            output.status.success(),
            "{subcommand}:\n{}",
            report(&output)
        );
    }
}
