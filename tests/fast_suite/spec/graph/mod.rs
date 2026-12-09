mod diagnostic_cache;

use rustc_hash::{FxHashMap, FxHashSet};

use diagnostics::LocalSink;
use semantics::AnalysisScope;
use semantics::Store;
use semantics::topological_sort;
use semantics::{DependencyGraph, PackageGraphOptions, Roots, build_package_graph};

use crate::_harness::filesystem::MockFileSystem;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use syntax::ast::Span;
use syntax::ast::StructFields;
use syntax::package_id::strip_go_prefix;
use syntax::program::Definition;
use syntax::program::DefinitionBody;
use syntax::program::Visibility;
use syntax::types::Symbol;
use syntax::types::TypeKind;
use syntax::types::TypeList;
use syntax::types::TypeScheme;

const PROJECT_SCOPE: AnalysisScope = AnalysisScope::Project(PathBuf::new());
const SCRIPT_SCOPE: AnalysisScope = AnalysisScope::Script {
    inside_project: false,
};

fn default_resolver() -> deps::TypedefLocator {
    deps::TypedefLocator::default()
}

fn roots(entry: &str) -> Roots {
    Roots {
        primary: vec![entry.into()],
        additional: vec![],
    }
}

fn graph_options<'a>(
    loader: &'a MockFileSystem,
    sink: &'a LocalSink,
    locator: &'a deps::TypedefLocator,
    scope: &'a AnalysisScope,
) -> PackageGraphOptions<'a> {
    PackageGraphOptions {
        loader,
        sink,
        scope,
        locator,
        include_tests: true,
        project_kind: semantics::ProjectKind::Binary,
    }
}

fn host_module_cache_dir(project_root: &Path, module: &str) -> PathBuf {
    deps::typedef_cache_dir(project_root)
        .join(stdlib::Target::host().cache_segment())
        .join(module)
}

fn has_diagnostic_code(sink: &LocalSink, code: &str) -> bool {
    sink.any(|diagnostic| diagnostic.code_str() == Some(code))
}

#[test]
fn kahn_simple_dependency_chain() {
    let mut edges = FxHashMap::default();
    edges.insert("a".to_string(), FxHashSet::from_iter(["b".to_string()]));
    edges.insert("b".to_string(), FxHashSet::from_iter(["c".to_string()]));
    edges.insert("c".to_string(), FxHashSet::default());

    let (order, cycles) = topological_sort(&DependencyGraph::from(edges));

    assert!(cycles.is_empty());
    let pos_a = order.iter().position(|x| x == "a").unwrap();
    let pos_b = order.iter().position(|x| x == "b").unwrap();
    let pos_c = order.iter().position(|x| x == "c").unwrap();
    assert!(pos_c < pos_b);
    assert!(pos_b < pos_a);
}

#[test]
fn kahn_diamond_dependency() {
    let mut edges = FxHashMap::default();
    edges.insert(
        "a".to_string(),
        FxHashSet::from_iter(["b".to_string(), "c".to_string()]),
    );
    edges.insert("b".to_string(), FxHashSet::from_iter(["d".to_string()]));
    edges.insert("c".to_string(), FxHashSet::from_iter(["d".to_string()]));
    edges.insert("d".to_string(), FxHashSet::default());

    let (order, cycles) = topological_sort(&DependencyGraph::from(edges));

    assert!(cycles.is_empty());
    let pos_a = order.iter().position(|x| x == "a").unwrap();
    let pos_b = order.iter().position(|x| x == "b").unwrap();
    let pos_c = order.iter().position(|x| x == "c").unwrap();
    let pos_d = order.iter().position(|x| x == "d").unwrap();
    assert!(pos_d < pos_b);
    assert!(pos_d < pos_c);
    assert!(pos_b < pos_a);
    assert!(pos_c < pos_a);
}

#[test]
fn kahn_ready_package_order_is_stable() {
    let mut edges = FxHashMap::default();
    edges.insert(
        "a".to_string(),
        FxHashSet::from_iter(["b".to_string(), "c".to_string()]),
    );
    edges.insert("b".to_string(), FxHashSet::from_iter(["d".to_string()]));
    edges.insert("c".to_string(), FxHashSet::from_iter(["d".to_string()]));
    edges.insert("d".to_string(), FxHashSet::default());

    let (order, _) = topological_sort(&DependencyGraph::from(edges));

    assert_eq!(order, ["d", "b", "c", "a"]);
}

#[test]
fn kahn_simple_cycle() {
    let mut edges = FxHashMap::default();
    edges.insert("a".to_string(), FxHashSet::from_iter(["b".to_string()]));
    edges.insert("b".to_string(), FxHashSet::from_iter(["c".to_string()]));
    edges.insert("c".to_string(), FxHashSet::from_iter(["a".to_string()]));

    let (_, cycles) = topological_sort(&DependencyGraph::from(edges));

    assert!(!cycles.is_empty());
}

#[test]
fn kahn_no_dependencies() {
    let mut edges = FxHashMap::default();
    edges.insert("a".to_string(), FxHashSet::default());
    edges.insert("b".to_string(), FxHashSet::default());
    edges.insert("c".to_string(), FxHashSet::default());

    let (order, cycles) = topological_sort(&DependencyGraph::from(edges));

    assert!(cycles.is_empty());
    assert_eq!(order.len(), 3);
}

#[test]
fn test_only_imports_excluded_from_production_edges() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "math""#);
    fs.add_file("math", "core.lis", "pub fn add() -> int { 1 }");
    fs.add_file("math", "core.test.lis", r#"import "fixture""#);
    fs.add_file("fixture", "fixture.lis", "pub fn sample() -> int { 2 }");

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(
        result.dependencies.contains_dependency("math", "fixture"),
        "a test-file import must still be a graph edge for reachability"
    );
    assert!(
        !result
            .dependencies
            .contains_production_dependency("math", "fixture"),
        "a test-only import must not enter production edges that importers key on"
    );
    assert!(
        !result
            .dependencies
            .contains_production_dependency("main", "fixture"),
        "the test-only dependency must not propagate to production importers"
    );
}

#[test]
fn production_import_classification_wins_when_tests_import_the_same_package() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "fixture""#);
    fs.add_file("main", "main.test.lis", r#"import "fixture""#);
    fs.add_file("fixture", "fixture.lis", "pub fn sample() -> int { 2 }");

    let mut store = Store::new();
    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(
        result
            .dependencies
            .contains_production_dependency("main", "fixture")
    );
}

#[test]
fn graph_simple_dependency() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "lib""#);
    fs.add_file("lib", "lib.lis", "fn foo() { 1 }");

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(result.cycles.is_empty());
    assert!(!sink.has_errors());

    let pos_main = result.order.iter().position(|x| x == "main");
    let pos_lib = result.order.iter().position(|x| x == "lib");

    assert!(pos_lib.is_some());
    assert!(pos_main.is_some());
    assert!(pos_lib.unwrap() < pos_main.unwrap());
}

#[test]
fn graph_missing_package() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "missing""#);

    let mut store = Store::new();

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(sink.has_errors());
}

#[test]
fn graph_cycle_detection() {
    let mut fs = MockFileSystem::new();
    fs.add_file("a", "a.lis", r#"import "b""#);
    fs.add_file("b", "b.lis", r#"import "c""#);
    fs.add_file("c", "c.lis", r#"import "a""#);

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        roots("a"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(!result.cycles.is_empty());
}

#[test]
fn graph_cycle_carries_the_span_of_every_hop() {
    let mut fs = MockFileSystem::new();
    fs.add_file("a", "a.lis", "import \"b\"\n");
    fs.add_file("b", "b.lis", "import \"a\"\n");

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        roots("a"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    let cycle = result.cycles.first().expect("the cycle must be detected");
    let packages: Vec<&str> = cycle.iter().map(|hop| hop.package.as_str()).collect();
    assert_eq!(
        packages,
        vec!["a", "b"],
        "a cycle starts at its first package"
    );
    for hop in cycle {
        assert_eq!(
            hop.span.byte_offset, 7,
            "each hop points at the name of its own `import`"
        );
    }
    assert_ne!(
        cycle[0].span.file_id, cycle[1].span.file_id,
        "each hop belongs to the file that declares its import"
    );
}

/// Every way an importer can name something in a package the cycle dropped.
fn analyze_importer_of_cycle(entry_source: &str) -> semantics::Analysis {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();

    let mut fs = MemoryLoader::new();
    fs.add_file(
        "alpha",
        "alpha.lis",
        "import \"beta\"\n\
         pub struct Node { pub id: int }\n\
         pub enum Color { Red, Green }\n\
         pub enum Shape { Circle(int), Square(int) }\n\
         pub const LIMIT: int = 10\n\
         pub fn describe(n: Node) -> string { beta.render(n.id) }\n\
         pub fn mk() -> Node { Node { id: 1 } }\n",
    );
    fs.add_file(
        "beta",
        "beta.lis",
        "import \"alpha\"\npub fn render(_id: int) -> string { \"node\" }\n",
    );

    analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Project(tmp.path().to_path_buf()),
        loader: &fs,
        entry: Some(EntryFile::new(
            entry_source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &deps::TypedefLocator::default(),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    })
}

fn error_codes(analysis: &semantics::Analysis) -> Vec<&str> {
    analysis
        .errors()
        .iter()
        .filter_map(|error| error.code_str())
        .collect()
}

#[test]
fn cycle_suppresses_the_name_errors_it_causes_in_importers() {
    let output = analyze_importer_of_cycle(
        "import \"alpha\"\n\
         \n\
         fn main() {\n\
         \x20 let a = alpha.Node { id: 1 }\n\
         \x20 let b: alpha.Node = alpha.mk()\n\
         \x20 let c = alpha.describe(a)\n\
         \x20 let d = alpha.LIMIT\n\
         \x20 let e = alpha.Color.Red\n\
         \x20 let f: Slice<alpha.Node> = []\n\
         \x20 let g = alpha.Node { ..a }\n\
         \x20 match alpha.mk() {\n\
         \x20   alpha.Node { id } => { let _ = id },\n\
         \x20 }\n\
         \x20 match e {\n\
         \x20   alpha.Color.Red => {},\n\
         \x20   alpha.Color.Green => {},\n\
         \x20 }\n\
         \x20 match alpha.Shape.Circle(1) {\n\
         \x20   alpha.Shape.Circle(r) => { let _ = r },\n\
         \x20   alpha.Shape.Square(s) => { let _ = s },\n\
         \x20 }\n\
         }\n",
    );

    assert_eq!(
        error_codes(&output),
        vec!["resolve.import_cycle"],
        "every one of those names is declared and `pub` in `alpha`, and unresolvable \
         only because the cycle dropped it"
    );
}

/// A name the dropped package never declared is the caller's own mistake.
#[test]
fn cycle_still_reports_names_the_dropped_package_never_declared() {
    let output = analyze_importer_of_cycle(
        "import \"alpha\"\n\
         \n\
         fn main() {\n\
         \x20 let _ = alpha.missing()\n\
         \x20 let _ = alpha.LIMITT\n\
         \x20 let _ = alpha.Nope { x: 1 }\n\
         \x20 let _: alpha.NoType = 1\n\
         \x20 match alpha.Shape.Circle(1) {\n\
         \x20   alpha.Shape.Triangle(r) => { let _ = r },\n\
         \x20   _ => {},\n\
         \x20 }\n\
         }\n",
    );

    let mut codes = error_codes(&output);
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(
        codes,
        vec![
            "resolve.import_cycle",
            "resolve.not_found_in_package",
            "resolve.struct_not_found",
            "resolve.type_not_found",
            "resolve.variant_not_found",
        ],
    );
}

/// Suppression follows the reference, not the file.
#[test]
fn cycle_keeps_the_unrelated_errors_of_an_importer() {
    let output = analyze_importer_of_cycle(
        "import \"alpha\"\n\
         import \"alpha\"\n\
         \n\
         fn main() {\n\
         \x20 let _ = alpha.mk()\n\
         \x20 let _ = undefined_local\n\
         \x20 let _: Undeclared = 1\n\
         \x20 let _ = Nonexistent { x: 1 }\n\
         }\n",
    );

    let mut codes = error_codes(&output);
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(
        codes,
        vec![
            "resolve.duplicate_import",
            "resolve.import_cycle",
            "resolve.name_not_found",
            "resolve.struct_not_found",
            "resolve.type_not_found",
        ],
    );
}

/// An unregistered `go:` package would reach the shared stdlib cache empty.
#[test]
fn cycle_keeps_unregistered_go_modules_out_of_the_store() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();

    let mut fs = MemoryLoader::new();
    fs.add_file(
        "alpha",
        "alpha.lis",
        "import \"beta\"\nimport \"go:fmt\"\npub fn f() -> string { fmt.Sprintf(\"%d\", beta.g()) }\n",
    );
    fs.add_file(
        "beta",
        "beta.lis",
        "import \"alpha\"\npub fn g() -> int { 2 }\n",
    );

    let source = "import \"alpha\"\n\nfn main() {\n  let _ = alpha.f()\n}\n";
    let output = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Project(tmp.path().to_path_buf()),
        loader: &fs,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &deps::TypedefLocator::default(),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    });

    assert!(
        output.emit_input.go_package_ids.is_empty(),
        "`go:fmt` is imported only by a package the cycle dropped, so it is never \
         registered and must not reach the store: {:?}",
        output.emit_input.go_package_ids,
    );
    assert!(
        output
            .errors()
            .iter()
            .any(|error| error.code_str() == Some("resolve.import_cycle")),
    );
}

#[test]
fn additional_roots_widen_graph_but_not_reachable_set() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "lib""#);
    fs.add_file("lib", "lib.lis", "pub fn f() -> int { 1 }");
    fs.add_file("orphan", "orphan.lis", "pub fn g() -> int { 2 }");

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        Roots {
            primary: vec!["main".into()],
            additional: vec!["orphan".into()],
        },
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(result.order.iter().any(|m| m == "orphan"));
    assert!(result.dependencies.contains_package("orphan"));
    assert!(result.files.contains_key("orphan"));
    assert!(
        !result.primary_reachable.contains("orphan"),
        "orphan is outside the primary reachable set"
    );
    assert!(result.primary_reachable.contains("main"));
    assert!(result.primary_reachable.contains("lib"));
}

#[test]
fn empty_additional_leaves_orphan_out_of_graph() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "lib""#);
    fs.add_file("lib", "lib.lis", "pub fn f() -> int { 1 }");
    fs.add_file("orphan", "orphan.lis", "pub fn g() -> int { 2 }");

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(!result.order.iter().any(|m| m == "orphan"));
}

#[test]
fn zero_primary_roots_begins_with_additional() {
    let mut fs = MockFileSystem::new();
    fs.add_file("lib", "lib.lis", "pub fn f() -> int { 1 }");

    let mut store = Store::new();

    let sink = LocalSink::new();
    let result = build_package_graph(
        &mut store,
        Roots {
            primary: vec![],
            additional: vec!["lib".into()],
        },
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(result.primary_reachable.is_empty());
    assert!(result.order.iter().any(|m| m == "lib"));
}

#[test]
fn check_analyzes_orphan_and_surfaces_its_error() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();

    let mut fs = MemoryLoader::new();
    fs.add_file("lib", "lib.lis", "pub fn f() -> int { 1 }");
    fs.add_file(
        "orphan",
        "orphan.lis",
        "pub fn broken(x: int) -> int { x + \"boom\" }",
    );

    let source = "import \"lib\"\n\nfn main() {\n  let _ = lib.f()\n}\n";
    let output = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Project(tmp.path().to_path_buf()),
        loader: &fs,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &deps::TypedefLocator::default(),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    });

    assert!(
        output.unreachable_packages.iter().any(|m| m.id == "orphan"),
        "orphan must be reported as unreachable, got: {:?}",
        output.unreachable_packages
    );
    assert!(
        output
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("infer.type_mismatch")),
        "check must analyze the orphan and surface its error: {:?}",
        output.errors()
    );
}

#[test]
fn unreachable_package_lists_its_unreachable_importers() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();

    let mut fs = MemoryLoader::new();
    fs.add_file(
        "helper",
        "helper.lis",
        "import \"util\"\n\npub fn run() -> int {\n  util.one()\n}\n",
    );
    fs.add_file("util", "util.lis", "pub fn one() -> int {\n  1\n}\n");

    let output = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Project(tmp.path().to_path_buf()),
        loader: &fs,
        entry: Some(EntryFile::new(
            "fn main() {}\n".to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &deps::TypedefLocator::default(),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    });

    let importers: Vec<(&str, &[String])> = output
        .unreachable_packages
        .iter()
        .map(|package| (package.id.as_str(), package.importers.as_slice()))
        .collect();
    assert_eq!(
        importers,
        [("helper", &[][..]), ("util", &["helper".to_string()][..])]
    );
}

#[test]
fn typedef_file_in_project_package_is_rejected() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();

    let mut fs = MemoryLoader::new();
    fs.add_file("decl", "decl.d.lis", "pub fn ext() -> int\n");
    fs.add_file("decl", "real.lis", "pub fn real() -> int { 1 }\n");

    let source = "import \"decl\"\n\nfn main() {\n  let _ = decl.real()\n}\n";
    let output = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Project(tmp.path().to_path_buf()),
        loader: &fs,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &deps::TypedefLocator::default(),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    });

    assert_eq!(
        error_codes(&output),
        vec!["resolve.typedef_file_in_project"]
    );
}

#[test]
fn typedef_file_next_to_entry_file_is_rejected() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};
    use syntax::ENTRY_PACKAGE_ID;

    let tmp = tempfile::tempdir().unwrap();

    let mut fs = MemoryLoader::new();
    fs.add_file(ENTRY_PACKAGE_ID, "root.d.lis", "pub fn rootdecl() -> int\n");

    let source = "fn main() {}\n";
    let output = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: true,
        scope: AnalysisScope::Project(tmp.path().to_path_buf()),
        loader: &fs,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &deps::TypedefLocator::default(),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    });

    assert_eq!(
        error_codes(&output),
        vec!["resolve.typedef_file_in_project"]
    );
}

#[test]
fn graph_script_third_party_go_import_is_undeclared() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:github.com/gorilla/mux""#);

    let mut store = Store::new();

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &SCRIPT_SCOPE),
    );

    assert!(sink.has_errors());
    assert!(has_diagnostic_code(
        &sink,
        "resolve.script_undeclared_dependency"
    ));
}

#[test]
fn graph_project_third_party_go_import_undeclared() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:github.com/gorilla/mux""#);

    let mut store = Store::new();

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(sink.has_errors());
    assert!(has_diagnostic_code(&sink, "resolve.undeclared_go_import"));
}

#[test]
fn graph_project_go_import_of_prelude_is_rejected_as_prelude() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"import "go:github.com/ivov/lisette/prelude""#,
    );

    let mut store = Store::new();

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(has_diagnostic_code(&sink, "resolve.cannot_import_prelude"));
    assert!(!has_diagnostic_code(&sink, "resolve.undeclared_go_import"));
}

#[test]
fn graph_import_of_entry_package_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "_entry_""#);

    let mut store = Store::new();

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(has_diagnostic_code(&sink, "resolve.cannot_import_entry"));
}

fn graph_sink(
    fs: &MockFileSystem,
    locator: &deps::TypedefLocator,
    scope: &AnalysisScope,
) -> LocalSink {
    let mut store = Store::new();
    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(fs, &sink, locator, scope),
    );
    sink
}

fn remote_locator(module: &str, project_root: Option<&Path>) -> deps::TypedefLocator {
    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        module.to_string(),
        deps::GoDependency::Remote {
            version: "v1.0.0".to_string(),
            via: None,
        },
    );
    deps::TypedefLocator::new(
        go_deps,
        project_root.map(Path::to_path_buf),
        stdlib::Target::host(),
    )
}

#[test]
fn graph_empty_go_import_path_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:""#);

    let sink = graph_sink(&fs, &default_resolver(), &PROJECT_SCOPE);

    assert!(has_diagnostic_code(&sink, "resolve.empty_import_path"));
}

#[test]
fn graph_invalid_go_package_path_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:example.com/../a""#);

    let sink = graph_sink(&fs, &default_resolver(), &PROJECT_SCOPE);

    assert!(has_diagnostic_code(
        &sink,
        "resolve.invalid_go_package_path"
    ));
}

#[test]
fn graph_dependency_table_in_project_file_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        "// [dependencies.go]\n// \"example.com/lib\" = \"v1.0.0\"\n\nfn main() {}\n",
    );

    let sink = graph_sink(&fs, &default_resolver(), &PROJECT_SCOPE);

    assert!(has_diagnostic_code(
        &sink,
        "resolve.dependency_table_in_project"
    ));
}

#[test]
fn graph_second_dependency_table_in_script_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        "// [dependencies.go]\n// \"example.com/a\" = \"v1.0.0\"\n\n// [dependencies.go]\n// \"example.com/b\" = \"v1.0.0\"\n\nfn main() {}\n",
    );

    let sink = graph_sink(&fs, &default_resolver(), &SCRIPT_SCOPE);

    assert!(has_diagnostic_code(
        &sink,
        "resolve.duplicate_dependency_table"
    ));
}

#[test]
fn graph_malformed_dependency_table_in_script_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        "// [dependencies.go]\n// \"example.com/a\" = \n\nfn main() {}\n",
    );

    let sink = graph_sink(&fs, &default_resolver(), &SCRIPT_SCOPE);

    assert!(has_diagnostic_code(
        &sink,
        "resolve.invalid_dependency_table"
    ));
}

#[test]
fn graph_project_import_of_external_tests_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", "import \"tests\"\n\nfn main() {}\n");
    fs.add_file("tests", "math.test.lis", "#[test]\nfn t() {}\n");

    let sink = graph_sink(&fs, &default_resolver(), &PROJECT_SCOPE);

    assert!(has_diagnostic_code(
        &sink,
        "resolve.cannot_import_external_tests"
    ));
}

#[test]
fn graph_non_test_file_under_external_tests_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", "fn main() {}\n");
    fs.add_file("tests", "helper.lis", "pub fn shared() {}\n");
    let mut store = Store::new();
    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        Roots {
            primary: vec!["main".into()],
            additional: vec!["tests".into()],
        },
        graph_options(&fs, &sink, &default_resolver(), &PROJECT_SCOPE),
    );

    assert!(has_diagnostic_code(
        &sink,
        "resolve.non_test_file_under_tests"
    ));
}

#[test]
fn graph_internal_package_of_declared_module_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file(
        "main",
        "main.lis",
        r#"import "go:example.com/lib/internal/core""#,
    );

    let sink = graph_sink(
        &fs,
        &remote_locator("example.com/lib", None),
        &PROJECT_SCOPE,
    );

    assert!(has_diagnostic_code(&sink, "resolve.internal_go_package"));
}

#[test]
fn graph_stdlib_package_missing_on_target_is_rejected() {
    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:log/syslog""#);
    let locator = deps::TypedefLocator::new(
        BTreeMap::new(),
        None,
        stdlib::Target::new("windows", "amd64"),
    );

    let sink = graph_sink(&fs, &locator, &PROJECT_SCOPE);

    assert!(has_diagnostic_code(
        &sink,
        "resolve.go_stdlib_unavailable_on_target"
    ));
}

#[test]
fn script_go_dependency_of_declared_module_is_undeclared() {
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = host_module_cache_dir(tmp.path(), "example.com/lib@v1.0.0");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(
        cache_dir.join("lib.d.lis"),
        "import \"go:example.com/other\"\n\npub fn Make() -> other.Thing\n",
    )
    .unwrap();
    let fs = MockFileSystem::new();
    let source = "import \"go:example.com/lib\"\n\nfn main() {\n  let _ = lib.Make()\n}\n";

    let output = semantics::analyze(semantics::AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: SCRIPT_SCOPE,
        loader: &fs,
        entry: Some(semantics::EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: semantics::CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &remote_locator("example.com/lib", Some(tmp.path())),
        go_module: "",
        disable_cache: true,
        recover_target: semantics::RecoverTarget::None,
    });

    assert!(
        output
            .errors()
            .iter()
            .any(|e| e.code_str() == Some("resolve.script_transitive_go_dependency")),
        "{:?}",
        output.errors()
    );
}

#[test]
fn graph_declared_dep_missing_typedef() {
    use BTreeMap;

    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:github.com/gorilla/mux""#);

    let mut store = Store::new();

    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "github.com/gorilla/mux".to_string(),
        deps::GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(go_deps, None, stdlib::Target::host());

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &resolver, &PROJECT_SCOPE),
    );

    assert!(sink.has_errors());

    let diags = sink.into_diagnostics();
    let missing = diags
        .iter()
        .find(|d| d.code_str() == Some("resolve.missing_go_typedef"))
        .expect("missing_go_typedef diagnostic");
    let help = missing.plain_help().unwrap_or("");
    assert!(
        help.contains("lis check"),
        "help should suggest `lis check` to regenerate all typedefs, got: {help}",
    );
    assert!(
        help.contains("lis add github.com/gorilla/mux@v1.8.0"),
        "help should suggest `lis add <module>@<version>` for targeted regen, got: {help}",
    );
}

#[test]
fn graph_subpackage_missing_typedef_points_at_add() {
    use BTreeMap;

    let mut fs = MockFileSystem::new();
    fs.add_file("main", "main.lis", r#"import "go:k8s.io/api/core/v1""#);

    let mut store = Store::new();

    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "k8s.io/api".to_string(),
        deps::GoDependency::Remote {
            version: "v0.30.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(go_deps, None, stdlib::Target::host());

    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut store,
        roots("main"),
        graph_options(&fs, &sink, &resolver, &PROJECT_SCOPE),
    );

    assert!(sink.has_errors());

    let diags = sink.into_diagnostics();
    let missing = diags
        .iter()
        .find(|d| d.code_str() == Some("resolve.missing_go_typedef"))
        .expect("missing_go_typedef diagnostic");
    let help = missing.plain_help().unwrap_or("");
    assert!(
        help.contains("Subpackage"),
        "subpackage variant should mention `Subpackage`, got: {help}",
    );
    assert!(
        help.contains("k8s.io/api/core/v1"),
        "subpackage variant should reference the imported package path, got: {help}",
    );
    assert!(
        help.contains("lis add k8s.io/api@v0.30.0"),
        "subpackage variant should suggest `lis add <module>@<version>` (which runs reconcile and writes missing subpackage typedefs), got: {help}",
    );
    assert!(
        !help.contains("lis sync") && !help.contains("lis check"),
        "subpackage variant must not suggest `lis sync` or `lis check`: neither regenerates a missing subpackage typedef when the module dir already contains the root .d.lis, got: {help}",
    );
}

#[test]
fn store_get_definition_domain_style_go_package() {
    let mut store = Store::new();
    store.add_package("go:github.com/gorilla/mux");

    let package = store.edit_package("go:github.com/gorilla/mux").unwrap();
    package.definitions.insert(
        Symbol::from_raw("go:github.com/gorilla/mux.Router"),
        Definition {
            visibility: Visibility::Public,
            ty: TypeScheme::mono(
                TypeKind::Nominal {
                    id: Symbol::from_raw("go:github.com/gorilla/mux.Router"),
                    params: TypeList::new(),
                    writable: false,
                }
                .into(),
            ),
            name_span: Some(Span::dummy()),
            doc: None,
            body: DefinitionBody::Struct {
                generics: vec![],
                fields: StructFields::Record(vec![]),
                methods: Default::default(),
                attributes: Default::default(),
            },
        },
    );

    let def = store.get_definition("go:github.com/gorilla/mux.Router");
    assert!(
        def.is_some(),
        "get_definition must resolve domain-style Go package qualified names"
    );
}

#[test]
fn store_package_for_qualified_name_domain_style() {
    let mut store = Store::new();
    store.add_package("go:github.com/gorilla/mux");
    store.add_package("go:net/http");
    store.add_package("mymod");

    assert_eq!(
        store.package_for_qualified_name("go:github.com/gorilla/mux.Router"),
        Some("go:github.com/gorilla/mux"),
    );
    assert_eq!(
        store.package_for_qualified_name("go:net/http.Request"),
        Some("go:net/http"),
    );
    assert_eq!(
        store.package_for_qualified_name("mymod.MyType"),
        Some("mymod"),
    );
    assert_eq!(
        store.package_for_qualified_name("go:github.com/gorilla/mux.Method.Get"),
        Some("go:github.com/gorilla/mux"),
    );
}

#[test]
fn stdlib_cache_excludes_third_party_packages() {
    // The stdlib cache save filters packages by id.starts_with("go:") and
    // !id.contains('/') after stripping "go:". Third-party packages like
    // "go:github.com/gorilla/mux" contain '/' and must be excluded.
    let third_party = "go:github.com/gorilla/mux";
    let stdlib = "go:net/http";

    let is_stdlib_go = |id: &str| strip_go_prefix(id).is_some_and(deps::is_stdlib);

    assert!(!is_stdlib_go(third_party));
    assert!(is_stdlib_go(stdlib));
    assert!(is_stdlib_go("go:fmt"));
    assert!(is_stdlib_go("go:crypto/tls"));
}

#[test]
fn store_package_for_qualified_name_major_version_suffix() {
    let mut store = Store::new();
    store.add_package("go:github.com/jackc/pgx/v5");

    assert_eq!(
        store.package_for_qualified_name("go:github.com/jackc/pgx/v5.Conn"),
        Some("go:github.com/jackc/pgx/v5"),
    );
    // Must not match a shorter prefix that is not registered
    assert_eq!(
        store.package_for_qualified_name("go:github.com/jackc/pgx.Row"),
        None,
    );
}

#[test]
fn store_package_for_qualified_name_nested_subpackage() {
    let mut store = Store::new();
    store.add_package("go:github.com/gorilla/mux");

    assert_eq!(
        store.package_for_qualified_name("go:github.com/gorilla/mux.Router"),
        Some("go:github.com/gorilla/mux"),
    );
    assert_eq!(
        store.package_for_qualified_name("go:github.com/gorilla/mux.Router.ServeHTTP"),
        Some("go:github.com/gorilla/mux"),
    );
}

#[test]
fn resolver_root_vs_subpackage_typedef_lookup() {
    use BTreeMap;

    let tmp = tempfile::tempdir().unwrap();
    let project_root = tmp.path();

    let root_dir = host_module_cache_dir(project_root, "github.com/gorilla/mux@v1.8.0");
    let sub_dir = root_dir.join("middleware");
    fs::create_dir_all(&sub_dir).unwrap();
    fs::write(root_dir.join("mux.d.lis"), "// root\n").unwrap();
    fs::write(sub_dir.join("middleware.d.lis"), "// sub\n").unwrap();

    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "github.com/gorilla/mux".to_string(),
        deps::GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(
        go_deps,
        Some(project_root.to_path_buf()),
        stdlib::Target::host(),
    );

    match resolver.find_typedef_content("github.com/gorilla/mux") {
        deps::TypedefLocatorResult::Found {
            content: source, ..
        } => {
            assert!(source.contains("root"));
        }
        other => panic!("Root package: expected Found, got {:?}", other),
    }

    match resolver.find_typedef_content("github.com/gorilla/mux/middleware") {
        deps::TypedefLocatorResult::Found {
            content: source, ..
        } => {
            assert!(source.contains("sub"));
        }
        other => panic!("Subpackage: expected Found, got {:?}", other),
    }
}

#[test]
fn typedef_import_error_leads_with_user_import() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();
    let project_root = tmp.path();
    let cache_dir = host_module_cache_dir(project_root, "github.com/gorilla/mux@v1.8.0");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(
        cache_dir.join("mux.d.lis"),
        "import \"go:github.com/ivov/lisette/prelude\"\n\npub fn new_router() -> int\n",
    )
    .unwrap();

    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "github.com/gorilla/mux".to_string(),
        deps::GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(
        go_deps,
        Some(project_root.to_path_buf()),
        stdlib::Target::host(),
    );

    let source =
        "import \"go:github.com/gorilla/mux\"\n\nfn main() {\n    let _ = mux.new_router()\n}\n";
    let no_loader = MemoryLoader::new();
    let result = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Directory,
        loader: &no_loader,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &resolver,
        go_module: "",
        disable_cache: false,
        recover_target: semantics::RecoverTarget::None,
    });

    let errors = result.errors();
    let error = errors
        .iter()
        .find(|e| e.code_str() == Some("resolve.prelude_in_go_api"))
        .unwrap_or_else(|| panic!("expected `resolve.prelude_in_go_api`, got {:?}", errors));

    let (offset, length) = error.first_label_span().unwrap();
    assert_eq!(
        &source[offset..offset + length],
        "\"go:github.com/gorilla/mux\""
    );
    assert_eq!(
        error.located_label(),
        Some("this import needs `github.com/ivov/lisette/prelude`")
    );
    let (typedef_span, _) = error.secondary_labels().next().unwrap();
    assert_ne!(Some(typedef_span.file_id), error.file_id());
}

#[test]
fn failed_import_with_unknown_package_name_reports_only_the_import() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let resolver = deps::TypedefLocator::new(BTreeMap::new(), None, stdlib::Target::host());
    let source = "import \"go:gopkg.in/yaml.v3\"\n\nfn main() {\n    let _ = yaml.Marshal(1)\n}\n\nfn take(node: yaml.Node) {}\n";
    let no_loader = MemoryLoader::new();
    let result = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Directory,
        loader: &no_loader,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &resolver,
        go_module: "",
        disable_cache: false,
        recover_target: semantics::RecoverTarget::None,
    });

    let codes: Vec<_> = result
        .errors()
        .iter()
        .filter_map(|e| e.code_str())
        .collect();
    assert_eq!(codes, ["resolve.undeclared_go_import"]);
}

/// Impl block on a third-party Go struct must not be rejected as foreign.
/// Regression: methods.rs used `find('.')` to extract the package from a
/// qualified name, which broke on `go:github.com/gorilla/mux.Router`.
#[test]
fn third_party_go_struct_impl_methods_registered() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();
    let project_root = tmp.path();
    let cache_dir = host_module_cache_dir(project_root, "github.com/gorilla/mux@v1.8.0");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(
        cache_dir.join("mux.d.lis"),
        "pub struct Router {}\nimpl Router {\n    fn route(self, path: string) -> string\n}\npub fn new_router() -> Router\n",
    )
    .unwrap();

    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "github.com/gorilla/mux".to_string(),
        deps::GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(
        go_deps,
        Some(project_root.to_path_buf()),
        stdlib::Target::host(),
    );

    let source = r#"
import "go:github.com/gorilla/mux"

fn main() {
    let r = mux.new_router()
    r.route("/api")
}
"#;

    let no_loader = MemoryLoader::new();

    let result = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Directory,
        loader: &no_loader,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &resolver,
        go_module: "",
        disable_cache: false,
        recover_target: semantics::RecoverTarget::None,
    });

    let impl_errors: Vec<_> = result
        .errors()
        .iter()
        .filter(|e| {
            e.code_str()
                .is_some_and(|c| c == "infer.impl_on_foreign_type")
        })
        .collect();

    assert!(
        impl_errors.is_empty(),
        "impl block on third-party Go struct must not be rejected as foreign: {:?}",
        impl_errors,
    );

    let method_errors: Vec<_> = result
        .errors()
        .iter()
        .filter(|e| e.code_str().is_some_and(|c| c == "infer.member_not_found"))
        .collect();

    assert!(
        method_errors.is_empty(),
        "method call on third-party Go struct must resolve: {:?}",
        method_errors,
    );
}

/// Third-party Go packages must not be saved into the stdlib definition
/// cache. Regression: analyze.rs filtered by `starts_with("go:")` which
/// included third-party packages, causing stale cache entries to bypass
/// the resolver on subsequent runs.
#[test]
fn stdlib_cache_save_load_excludes_third_party() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalysisScope, AnalyzeInput, CompilePhase, EntryFile};

    let tmp = tempfile::tempdir().unwrap();
    let project_root = tmp.path();
    let cache_dir = host_module_cache_dir(project_root, "github.com/gorilla/mux@v1.8.0");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(cache_dir.join("mux.d.lis"), "pub const VERSION: string\n").unwrap();

    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "github.com/gorilla/mux".to_string(),
        deps::GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(
        go_deps,
        Some(project_root.to_path_buf()),
        stdlib::Target::host(),
    );

    let source = r#"
import "go:github.com/gorilla/mux"

fn main() {
    let _ = mux.VERSION
}

"#;

    let no_loader = MemoryLoader::new();

    let result1 = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Directory,
        loader: &no_loader,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &resolver,
        go_module: "",
        disable_cache: false,
        recover_target: semantics::RecoverTarget::None,
    });

    assert!(
        result1.errors().is_empty(),
        "first run should succeed: {:?}",
        result1.errors(),
    );

    let result2 = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Directory,
        loader: &no_loader,
        entry: Some(EntryFile::new(
            source.to_string(),
            "main.lis".to_string(),
            "main.lis".to_string(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: semantics::ProjectKind::Binary,
        locator: &resolver,
        go_module: "",
        disable_cache: false,
        recover_target: semantics::RecoverTarget::None,
    });

    assert!(
        result2.errors().is_empty(),
        "second run must not fail from stale stdlib cache: {:?}",
        result2.errors(),
    );
}

#[test]
fn analysis_retains_transitive_dependencies_on_package_cache_hits() {
    use semantics::MemoryLoader;
    use semantics::analyze;
    use semantics::{AnalyzeInput, CompilePhase, EntryFile, ProjectKind, RecoverTarget};

    let root = tempfile::tempdir().unwrap();
    let locator = deps::TypedefLocator::default();
    let mut loader = MemoryLoader::new();
    loader.add_file("base", "base.lis", "pub fn value() -> int { 1 }\n");
    loader.add_file(
        "middle",
        "middle.lis",
        "import \"base\"\npub fn value() -> int { base.value() }\n",
    );
    let analyze_source = |source: &str| {
        analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: false,
            scope: AnalysisScope::Project(root.path().to_path_buf()),
            loader: &loader,
            entry: Some(EntryFile::new(
                source.into(),
                "main.lis".into(),
                "main.lis".into(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &locator,
            go_module: "",
            disable_cache: false,
            recover_target: RecoverTarget::Package("_entry_".into()),
        })
    };
    let source = "import \"middle\"\nfn main() { let _ = middle.value() }\n";
    let first = analyze_source(source);
    assert!(first.errors().is_empty(), "{:?}", first.errors());
    assert!(!first.emit_input.cached_packages.contains("middle"));
    let second = analyze_source(source);
    assert!(second.errors().is_empty(), "{:?}", second.errors());
    assert!(second.emit_input.cached_packages.contains("middle"));
    assert!(second.emit_input.cached_packages.contains("base"));
    let dependencies = second.dependencies().unwrap();
    assert!(dependencies.contains_dependency("_entry_", "middle"));
    assert!(dependencies.contains_dependency("middle", "base"));

    let type_error =
        analyze_source("import \"middle\"\nfn main() { let _: string = middle.value() }\n");
    assert!(!type_error.errors().is_empty());
    assert!(type_error.dependencies().is_some());
    for broken in [
        "import \"missing\"\nfn main() {}\n",
        "import \"middle\"\nfn main() { let _ = middle.value() @ }\n",
    ] {
        let analysis = analyze_source(broken);
        assert!(!analysis.errors().is_empty());
        assert!(analysis.dependencies().is_none());
    }
}

#[test]
fn kahn_reports_cycle_when_two_imported_packages_are_missing() {
    let mut edges = FxHashMap::default();
    edges.insert(
        "main".to_string(),
        FxHashSet::from_iter(["a".to_string(), "x".to_string(), "y".to_string()]),
    );
    edges.insert("a".to_string(), FxHashSet::from_iter(["b".to_string()]));
    edges.insert("b".to_string(), FxHashSet::from_iter(["a".to_string()]));

    let (_, cycles) = topological_sort(&DependencyGraph::from(edges));

    assert_eq!(cycles.len(), 1);
}

fn reports_missing_gorilla_mux_typedef(files: &[(&str, &str)]) -> bool {
    let mut fs = MockFileSystem::new();
    for (name, source) in files {
        fs.add_file("main", name, source);
    }
    let mut go_deps = BTreeMap::new();
    go_deps.insert(
        "github.com/gorilla/mux".to_string(),
        deps::GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    let resolver = deps::TypedefLocator::new(go_deps, None, stdlib::Target::host());
    let sink = LocalSink::new();
    let _result = build_package_graph(
        &mut Store::new(),
        roots("main"),
        graph_options(&fs, &sink, &resolver, &PROJECT_SCOPE),
    );
    has_diagnostic_code(&sink, "resolve.missing_go_typedef")
}

#[test]
fn blank_go_import_needs_only_the_module_declaration() {
    assert!(!reports_missing_gorilla_mux_typedef(&[(
        "main.lis",
        "import _ \"go:github.com/gorilla/mux\"\n",
    )]));
}

#[test]
fn referenced_go_import_needs_its_typedef_whatever_the_file_order() {
    let blank = "import _ \"go:github.com/gorilla/mux\"\n";
    let referenced = "import \"go:github.com/gorilla/mux\"\n";
    for files in [
        [("a.lis", blank), ("b.lis", referenced)],
        [("a.lis", referenced), ("b.lis", blank)],
    ] {
        assert!(reports_missing_gorilla_mux_typedef(&files), "{files:?}");
    }
}

#[test]
fn go_package_referenced_by_any_importer_is_declared() {
    use semantics::analyze;
    use semantics::{AnalyzeInput, CompilePhase, EntryFile, ProjectKind, RecoverTarget};

    for (entry, helper) in [
        (
            "import _ \"go:strings\"\nimport \"helper\"\n\nfn main() {\n  let _ = helper.shout(\"a\")\n}\n",
            "import \"go:strings\"\npub fn shout(s: string) -> string { strings.ToUpper(s) }\n",
        ),
        (
            "import \"go:strings\"\nimport \"helper\"\n\nfn main() {\n  let _ = helper.shout(strings.ToLower(\"B\"))\n}\n",
            "import _ \"go:strings\"\npub fn shout(s: string) -> string { s }\n",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut loader = MockFileSystem::new();
        loader.add_file("helper", "helper.lis", helper);
        let analysis = analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: false,
            scope: AnalysisScope::Project(root.path().to_path_buf()),
            loader: &loader,
            entry: Some(EntryFile::new(
                entry.to_string(),
                "main.lis".into(),
                "main.lis".into(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &deps::TypedefLocator::default(),
            go_module: "",
            disable_cache: true,
            recover_target: RecoverTarget::None,
        });
        assert!(analysis.errors().is_empty(), "{:?}", analysis.errors());
    }
}
