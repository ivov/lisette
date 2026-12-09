use std::fs;
use std::path::Path;

use deps::TypedefLocator;
use semantics::MemoryLoader;
use semantics::{Analysis, analyze, write_emit_stamps};
use semantics::{
    AnalysisScope, AnalyzeInput, Cancellation, CompilePhase, EntryFile, ProjectKind, RecoverTarget,
};
use serde_json::Value;

fn analyze_project(
    root: &Path,
    loader: &MemoryLoader,
    source: &str,
    phase: CompilePhase,
    recover: RecoverTarget,
) -> Analysis {
    analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: false,
        scope: AnalysisScope::Project(root.to_path_buf()),
        loader,
        entry: Some(EntryFile::recovering(
            source.into(),
            "main.lis".into(),
            "main.lis".into(),
        )),
        compile_phase: phase,
        project_kind: ProjectKind::Binary,
        locator: &TypedefLocator::default(),
        go_module: "example.com/cache",
        disable_cache: false,
        recover_target: recover,
    })
}

fn diagnostics(analysis: &Analysis) -> Vec<Value> {
    fn resolve_files(value: &mut Value, analysis: &Analysis) {
        match value {
            Value::Object(fields) => {
                if let Some(file_id) = fields.get_mut("file_id") {
                    let file = &analysis.emit_input.files[&(file_id.as_u64().unwrap() as u32)];
                    *file_id = Value::String(format!("{}/{}", file.package_id, file.name));
                }
                for value in fields.values_mut() {
                    resolve_files(value, analysis);
                }
            }
            Value::Array(values) => {
                for value in values {
                    resolve_files(value, analysis);
                }
            }
            _ => {}
        }
    }
    let mut values: Vec<_> = analysis
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let mut value = serde_json::to_value(diagnostic).unwrap();
            resolve_files(&mut value, analysis);
            value
        })
        .collect();
    values.sort_by_key(Value::to_string);
    values
}

const MAIN: &str = "import \"dependency\"\nfn main() { let _ = dependency.value(2) }\n";
const WARNING: &str =
    "pub fn value(input: int) -> int {\n  let mut unused = \"héllo\"\n  input + 0\n}\n";

#[test]
fn cached_diagnostics_preserve_messages_labels_severity_help_and_fixes() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "value.lis", WARNING);
    loader.add_file(
        "dependency",
        "other.lis",
        "pub fn other() { let unused = 1 }\n",
    );
    let cold = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    assert!(cold.lints().len() >= 4, "{:?}", cold.lints());
    assert!(
        cold.lints()
            .iter()
            .any(|diagnostic| diagnostic.suggested_fix().is_some())
    );
    for _ in 0..2 {
        let warm = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(warm.emit_input.cached_packages.contains("dependency"));
        assert_eq!(diagnostics(&cold), diagnostics(&warm));
    }
    let with_go = MAIN
        .replacen("fn main()", "import \"go:strings\"\nfn main()", 1)
        .replace(
            "let _ = dependency",
            "let _ = strings.TrimSpace(\"x\"); let _ = dependency",
        );
    let shifted = analyze_project(
        root.path(),
        &loader,
        &with_go,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(shifted.emit_input.cached_packages.contains("dependency"));
    assert_eq!(diagnostics(&cold), diagnostics(&shifted));
}

#[test]
fn cached_diagnostics_replay_redundant_pipeline_placeholder() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int {\n  input |> add(_, 1)\n}\n\nfn add(a: int, b: int) -> int { a + b }\n",
    );
    let has_lint = |analysis: &Analysis| {
        analysis.lints().iter().any(|diagnostic| {
            diagnostic.code_str() == Some("lint.redundant_pipeline_placeholder")
                && diagnostic.suggested_fix().is_some()
        })
    };
    let cold = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    assert!(has_lint(&cold), "{:?}", cold.lints());
    let warm = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(warm.emit_input.cached_packages.contains("dependency"));
    assert!(has_lint(&warm), "{:?}", warm.lints());
    assert_eq!(diagnostics(&cold), diagnostics(&warm));
}

#[test]
fn source_changes_and_allow_attributes_invalidate_cached_diagnostics() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "value.lis", WARNING);
    analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    for source in [
        "pub fn value(input: int) -> int { input + 0 }\n",
        "#[allow(redundant_operation)]\npub fn value(input: int) -> int { input + 0 }\n",
        "pub fn value(input: int) -> int { input + 1 }\n",
    ] {
        loader.add_file("dependency", "value.lis", source);
        let cold = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(!cold.emit_input.cached_packages.contains("dependency"));
        let warm = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(warm.emit_input.cached_packages.contains("dependency"));
        assert_eq!(diagnostics(&cold), diagnostics(&warm));
        assert_eq!(
            warm.lints().is_empty(),
            source.contains("#[allow") || source.contains("+ 1")
        );
    }
}

#[test]
fn cached_diagnostics_follow_compilation_mode_and_unused_item_policy() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input + 0 }\nfn unused() {}\n",
    );
    let emit = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Emit {
            emit_build: emit::BUILD_HASH,
        },
        RecoverTarget::None,
    );
    assert!(
        emit.lints()
            .iter()
            .all(|diagnostic| diagnostic.code_str() != Some("lint.unused_function"))
    );
    let check = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(check.emit_input.cached_packages.contains("dependency"));
    assert!(
        check
            .lints()
            .iter()
            .any(|diagnostic| diagnostic.code_str() == Some("lint.unused_function"))
    );
    let repeated = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(repeated.emit_input.cached_packages.contains("dependency"));
    assert_eq!(diagnostics(&check), diagnostics(&repeated));
}

#[test]
fn cached_diagnostics_obey_parse_and_permission_error_suppression() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "value.lis", WARNING);
    analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    for source in [
        "import \"dependency\"\nfn main() { let n = 1; n = dependency.value(2) }\n",
        "import \"dependency\"\nfn main() { let _ = dependency.value(2) }\nfn broken(\n",
        "import \"dependency\"\nimport \"missing\"\nfn main() { let _ = dependency.value(2) }\n",
    ] {
        let warm = analyze_project(
            root.path(),
            &loader,
            source,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        let uncached_root = tempfile::tempdir().unwrap();
        let cold = analyze_project(
            uncached_root.path(),
            &loader,
            source,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(!cold.errors().is_empty());
        assert!(warm.emit_input.cached_packages.contains("dependency"));
        assert_eq!(diagnostics(&cold), diagnostics(&warm));
    }
}

#[test]
fn diagnostic_cache_keeps_focused_package_syntax_trees() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "value.lis", WARNING);
    analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    let focused = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::Package("dependency".into()),
    );
    assert!(!focused.emit_input.cached_packages.contains("dependency"));
    assert!(
        focused
            .emit_input
            .files
            .values()
            .any(|file| file.package_id == "dependency" && !file.items.is_empty())
    );
    assert!(
        focused
            .bindings()
            .values()
            .any(|binding| binding.name == "unused")
    );
}

#[test]
fn dependency_changes_invalidate_replayed_diagnostics_transitively() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("base", "base.lis", "pub fn amount() -> int { 1 }\n");
    loader.add_file(
        "dependency",
        "value.lis",
        "import \"base\"\npub fn value(input: int) -> int { input + base.amount() + 0 }\n",
    );
    analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    let warm = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(warm.emit_input.cached_packages.contains("dependency"));
    loader.add_file(
        "base",
        "base.lis",
        "pub fn amount() -> string { \"changed\" }\n",
    );
    let changed = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(!changed.emit_input.cached_packages.contains("dependency"));
    assert!(!changed.errors().is_empty());
}

#[test]
fn type_leak_and_conversion_warnings_replay_from_the_cache() {
    for source in [
        "struct Hidden {}\npub fn hidden(_: Hidden) {}\npub fn value(input: int) -> int { input }\n",
        "pub fn value(input: int) -> int { input as int }\n",
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut loader = MemoryLoader::new();
        loader.add_file("dependency", "value.lis", source);
        let cold = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(!cold.lints().is_empty(), "{:?}", cold.errors());
        let warm = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(warm.emit_input.cached_packages.contains("dependency"));
        assert_eq!(diagnostics(&cold), diagnostics(&warm));
    }
}

#[test]
fn type_leak_warnings_through_imported_members_leave_the_cache_after_a_fix() {
    for (base, exposing) in [
        (
            "pub interface Parent<T> {\n  fn read() -> T\n}\n",
            "pub interface Child {\n  embed base.Parent<Leaf>\n}\n",
        ),
        (
            "pub struct Holder<T> {\n  pub item: T,\n}\n\nimpl<T> Holder<T> {\n  pub fn get(self) -> T {\n    self.item\n  }\n}\n",
            "pub struct Api {\n  embed base.Holder<Leaf>\n}\n",
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut loader = MemoryLoader::new();
        loader.add_file("base", "base.lis", base);
        let dependency = |leaf: &str| {
            format!(
                "import \"base\"\n\n{leaf}struct Leaf {{\n  pub n: int,\n}}\n\n{exposing}\npub fn value(input: int) -> int {{\n  input\n}}\n"
            )
        };
        loader.add_file("dependency", "value.lis", &dependency(""));
        let cold = check_project(root.path(), &loader, MAIN);
        let leaks: Vec<_> = diagnostics(&cold)
            .into_iter()
            .filter(|value| value.to_string().contains("lint.internal_type_leak"))
            .collect();
        assert!(!leaks.is_empty(), "{:?}", cold.lints());
        for leak in &leaks {
            let leak = leak.to_string();
            assert!(leak.contains("dependency/value.lis"), "{leak}");
            assert!(!leak.contains("base/base.lis"), "{leak}");
        }

        loader.add_file("dependency", "value.lis", &dependency("pub "));
        let fixed = check_project(root.path(), &loader, MAIN);
        assert!(
            fixed
                .lints()
                .iter()
                .all(|d| d.code_str() != Some("lint.internal_type_leak")),
            "{:?}",
            fixed.lints()
        );
    }
}

#[test]
fn diagnostic_cache_preserves_internal_test_warnings_and_test_discovery() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input }\n",
    );
    for source in [
        "#[test]\nfn check_value() { let unused = value(1) }\n",
        "#[test]\nfn check_value() { let _ = value(1) }\n",
    ] {
        loader.add_file("dependency", "value.test.lis", source);
        let cold = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        let warm = analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Check,
            RecoverTarget::None,
        );
        assert!(warm.errors().is_empty(), "{:?}", warm.errors());
        assert!(!cold.emit_input.cached_packages.contains("dependency"));
        assert!(warm.emit_input.cached_packages.contains("dependency"));
        assert_eq!(diagnostics(&cold), diagnostics(&warm));
        assert_eq!(warm.lints().len(), usize::from(source.contains("unused")));
        assert!(
            warm.emit_input
                .test_index
                .contains_qualified("dependency.check_value")
        );
        assert_eq!(
            warm.emit_input.test_index.tests().len(),
            cold.emit_input.test_index.tests().len()
        );
    }
}

#[test]
fn third_party_typedefs_give_the_same_dependency_warnings_warm_and_cold() {
    use deps::GoDependency;
    use std::collections::BTreeMap;
    use std::fs;

    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "value.lis", WARNING);
    analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    let typedef = deps::typedef_cache_dir(root.path())
        .join(stdlib::Target::host().cache_segment())
        .join("example.com/native@v1.0.0");
    fs::create_dir_all(&typedef).unwrap();
    fs::write(typedef.join("native.d.lis"), "pub const VERSION: string\n").unwrap();
    let locator = TypedefLocator::new(
        BTreeMap::from([(
            "example.com/native".into(),
            GoDependency::Remote {
                version: "v1.0.0".into(),
                via: None,
            },
        )]),
        Some(root.path().to_path_buf()),
        stdlib::Target::host(),
    );
    let source = MAIN
        .replace("fn main()", "import \"go:example.com/native\"\nfn main()")
        .replace(
            "let _ = dependency",
            "let _ = native.VERSION; let _ = dependency",
        );
    let run = || {
        analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: false,
            scope: AnalysisScope::Project(root.path().to_path_buf()),
            loader: &loader,
            entry: Some(EntryFile::new(
                source.clone(),
                "main.lis".into(),
                "main.lis".into(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &locator,
            go_module: "example.com/cache",
            disable_cache: false,
            recover_target: RecoverTarget::None,
        })
    };
    let warm = run();
    assert!(warm.errors().is_empty(), "{:?}", warm.errors());
    let cache = root.path().join("target/.lisette/cache");
    fs::remove_dir_all(&cache).unwrap();
    let cold = run();
    assert_eq!(diagnostics(&cold), diagnostics(&warm));
    fs::write(typedef.join("native.d.lis"), "pub const VERSION: int\n").unwrap();
    let edited_warm = run();
    fs::remove_dir_all(&cache).unwrap();
    let edited_cold = run();
    assert_eq!(diagnostics(&edited_cold), diagnostics(&edited_warm));
}

#[test]
fn importer_dependent_method_warnings_are_not_hidden_by_the_diagnostic_cache() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "item.lis", "pub struct Item { pub value: int }\nimpl Item {\n  fn equals(self, other: Item) -> bool { self.value == other.value }\n}\npub interface Eq { fn equals(other: Item) -> bool }\npub fn value(input: int) -> int { input + 0 }\n");
    let use_method = "import \"dependency\"\nfn accept(_item: dependency.Eq) {}\nfn main() { accept(dependency.Item { value: 1 }); let _ = dependency.value(1) }\n";
    let first = analyze_project(
        root.path(),
        &loader,
        use_method,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(first.errors().is_empty(), "{:?}", first.errors());
    assert!(
        first
            .lints()
            .iter()
            .all(|diagnostic| diagnostic.code_str() != Some("lint.unused_function")),
        "{:?}",
        first.lints()
    );
    let changed = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    let cold_root = tempfile::tempdir().unwrap();
    let cold = analyze_project(
        cold_root.path(),
        &loader,
        MAIN,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(
        cold.lints()
            .iter()
            .any(|diagnostic| diagnostic.code_str() == Some("lint.unused_function"))
    );
    assert_eq!(diagnostics(&cold), diagnostics(&changed));
}

fn analyze_with_cancellation(
    root: &Path,
    loader: &MemoryLoader,
    cancellation: Cancellation,
) -> Analysis {
    analyze(AnalyzeInput {
        cancellation,
        load_siblings: false,
        scope: AnalysisScope::Project(root.to_path_buf()),
        loader,
        entry: Some(EntryFile::recovering(
            MAIN.into(),
            "main.lis".into(),
            "main.lis".into(),
        )),
        compile_phase: CompilePhase::Check,
        project_kind: ProjectKind::Binary,
        locator: &TypedefLocator::default(),
        go_module: "example.com/cache",
        disable_cache: false,
        recover_target: RecoverTarget::None,
    })
}

fn has_dependency_cache(root: &Path) -> bool {
    fs::read_dir(root.join("target/.lisette/cache"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|target| target.path().join("dependency.cache").exists())
}

#[test]
fn cancelled_analysis_checks_no_bodies_and_saves_no_cache() {
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input + \"text\" }\n",
    );
    let root = tempfile::tempdir().unwrap();
    let body_error = |analysis: &Analysis| {
        analysis
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.code_str() == Some("infer.type_mismatch"))
    };
    let checked = analyze_with_cancellation(root.path(), &loader, Cancellation::default());
    assert!(body_error(&checked), "{:?}", checked.errors());

    let cancellation = Cancellation::new();
    cancellation.cancel();
    let cancelled = analyze_with_cancellation(root.path(), &loader, cancellation);
    assert!(!body_error(&cancelled), "{:?}", cancelled.errors());

    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input + 1 }\n",
    );
    let cancellation = Cancellation::new();
    cancellation.cancel();
    analyze_with_cancellation(root.path(), &loader, cancellation);
    assert!(!has_dependency_cache(root.path()));

    let clean = analyze_with_cancellation(root.path(), &loader, Cancellation::default());
    assert!(clean.errors().is_empty(), "{:?}", clean.errors());
    assert!(has_dependency_cache(root.path()));
}

fn check_project(root: &Path, loader: &MemoryLoader, source: &str) -> Analysis {
    analyze_project(
        root,
        loader,
        source,
        CompilePhase::Check,
        RecoverTarget::None,
    )
}

#[test]
fn dependency_test_file_edits_keep_dependents_cached() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("base", "base.lis", "pub fn amount() -> int { 1 }\n");
    loader.add_file(
        "base",
        "base.test.lis",
        "#[test]\nfn check_amount() { let _ = amount() }\n",
    );
    loader.add_file(
        "dependency",
        "value.lis",
        "import \"base\"\npub fn value(input: int) -> int { input + base.amount() }\n",
    );
    check_project(root.path(), &loader, MAIN);
    loader.add_file(
        "base",
        "base.test.lis",
        "#[test]\nfn check_amount() { let _ = amount() + 1 }\n",
    );
    let edited = check_project(root.path(), &loader, MAIN);
    assert!(edited.errors().is_empty(), "{:?}", edited.errors());
    assert!(!edited.emit_input.cached_packages.contains("base"));
    assert!(edited.emit_input.cached_packages.contains("dependency"));
}

#[test]
fn indirect_dependency_changes_invalidate_cached_packages() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "base",
        "base.lis",
        "pub struct Box { pub v: int }\npub fn new() -> Box { Box { v: 1 } }\n",
    );
    loader.add_file(
        "middle",
        "middle.lis",
        "import \"base\"\npub fn make() -> base.Box { base.new() }\n",
    );
    loader.add_file(
        "dependency",
        "value.lis",
        "import \"middle\"\npub fn value(input: int) -> int { input + middle.make().v }\n",
    );
    let cold = check_project(root.path(), &loader, MAIN);
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    loader.add_file(
        "base",
        "base.lis",
        "pub struct Box { pub v: string }\npub fn new() -> Box { Box { v: \"x\" } }\n",
    );
    let changed = check_project(root.path(), &loader, MAIN);
    assert!(!changed.emit_input.cached_packages.contains("dependency"));
    assert!(
        changed
            .errors()
            .iter()
            .any(|diagnostic| diagnostic.code_str() == Some("infer.type_mismatch")),
        "{:?}",
        changed.errors()
    );
}

#[test]
fn public_package_cache_serves_every_compilation_mode() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input + 1 }\n",
    );
    let emit = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Emit {
            emit_build: emit::BUILD_HASH,
        },
        RecoverTarget::None,
    );
    assert!(emit.errors().is_empty(), "{:?}", emit.errors());
    let check = check_project(root.path(), &loader, MAIN);
    assert!(check.emit_input.cached_packages.contains("dependency"));
}

#[test]
fn a_cache_written_in_another_mode_keeps_the_unused_warnings_of_this_mode() {
    let cases = [
        (
            "lint.unused_function",
            "pub struct Total { pub value: int }\nimpl Total {\n  fn helper(self) -> int { self.value }\n}\npub fn value(input: int) -> int { input }\n",
        ),
        (
            "lint.unused_import",
            "import \"other\"\npub fn value(input: int) -> int { input }\n",
        ),
    ];
    for (code, source) in cases {
        let mut loader = MemoryLoader::new();
        loader.add_file("dependency", "value.lis", source);
        loader.add_file("other", "other.lis", "pub fn other() -> int { 1 }\n");
        let analyze_in =
            |root: &Path, phase| analyze_project(root, &loader, MAIN, phase, RecoverTarget::None);
        for (first, second) in [
            (
                CompilePhase::Emit {
                    emit_build: emit::BUILD_HASH,
                },
                CompilePhase::Check,
            ),
            (
                CompilePhase::Check,
                CompilePhase::Emit {
                    emit_build: emit::BUILD_HASH,
                },
            ),
        ] {
            let root = tempfile::tempdir().unwrap();
            analyze_in(root.path(), first);
            let warm = analyze_in(root.path(), second);
            assert_eq!(
                warm.emit_input.cached_packages.contains("dependency"),
                second == CompilePhase::Check,
                "{code}: {first:?} then {second:?}"
            );
            let cold_root = tempfile::tempdir().unwrap();
            let cold = analyze_in(cold_root.path(), second);
            assert_eq!(
                cold.lints()
                    .iter()
                    .any(|diagnostic| diagnostic.code_str() == Some(code)),
                second == CompilePhase::Check,
                "{code}: {:?}",
                cold.lints()
            );
            assert_eq!(
                diagnostics(&cold),
                diagnostics(&warm),
                "{code}: {first:?} then {second:?}"
            );
        }
    }
}

#[test]
fn a_new_emit_build_emits_a_cached_package_again() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input + 1 }\n",
    );
    let emit_with = |emit_build| {
        analyze_project(
            root.path(),
            &loader,
            MAIN,
            CompilePhase::Emit { emit_build },
            RecoverTarget::None,
        )
    };
    let first = emit_with(1);
    assert!(first.errors().is_empty(), "{:?}", first.errors());
    write_emit_stamps(root.path(), first.emit_stamps.iter()).unwrap();
    let output_dir = root.path().join("target").join("dependency");
    fs::create_dir_all(&output_dir).unwrap();
    fs::write(output_dir.join("value.go"), "").unwrap();

    let same_build = emit_with(1);
    assert!(same_build.emit_input.cached_packages.contains("dependency"));
    let new_build = emit_with(2);
    assert!(!new_build.emit_input.cached_packages.contains("dependency"));
}

#[test]
fn source_changes_invalidate_a_cache_written_in_another_mode() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> int { input + 1 }\n",
    );
    let emit = analyze_project(
        root.path(),
        &loader,
        MAIN,
        CompilePhase::Emit {
            emit_build: emit::BUILD_HASH,
        },
        RecoverTarget::None,
    );
    assert!(emit.errors().is_empty(), "{:?}", emit.errors());
    loader.add_file(
        "dependency",
        "value.lis",
        "pub fn value(input: int) -> string { input + 1 }\n",
    );
    let check = check_project(root.path(), &loader, MAIN);
    assert!(!check.emit_input.cached_packages.contains("dependency"));
    assert!(!check.errors().is_empty());
}

#[test]
fn go_dependency_version_changes_invalidate_cached_importers() {
    use deps::GoDependency;
    use std::collections::BTreeMap;

    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "value.lis",
        "import \"go:example.com/native\"\npub fn value(input: int) -> int { input }\npub fn version() -> string { native.VERSION }\n",
    );
    let locator_at = |version: &str, declaration: &str| {
        let typedef = deps::typedef_cache_dir(root.path())
            .join(stdlib::Target::host().cache_segment())
            .join(format!("example.com/native@{version}"));
        fs::create_dir_all(&typedef).unwrap();
        fs::write(typedef.join("native.d.lis"), declaration).unwrap();
        TypedefLocator::new(
            BTreeMap::from([(
                "example.com/native".into(),
                GoDependency::Remote {
                    version: version.into(),
                    via: None,
                },
            )]),
            Some(root.path().to_path_buf()),
            stdlib::Target::host(),
        )
    };
    let run = |locator: &TypedefLocator| {
        analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: false,
            scope: AnalysisScope::Project(root.path().to_path_buf()),
            loader: &loader,
            entry: Some(EntryFile::new(
                MAIN.into(),
                "main.lis".into(),
                "main.lis".into(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator,
            go_module: "example.com/cache",
            disable_cache: false,
            recover_target: RecoverTarget::None,
        })
    };
    let first = run(&locator_at("v1.0.0", "pub const VERSION: string\n"));
    assert!(first.errors().is_empty(), "{:?}", first.errors());
    let upgraded = run(&locator_at("v1.1.0", "pub const VERSION: int\n"));
    assert!(!upgraded.emit_input.cached_packages.contains("dependency"));
    assert!(!upgraded.errors().is_empty());
}

#[test]
fn display_paths_do_not_invalidate_the_package_cache() {
    let root = tempfile::tempdir().unwrap();
    let source = "pub fn value(input: int) -> int { input }\n";
    let mut cli = MemoryLoader::new();
    cli.add_file_with_display(
        "dependency",
        "value.lis",
        "src/dependency/value.lis",
        source,
    );
    let mut editor = MemoryLoader::new();
    editor.add_file_with_display("dependency", "value.lis", "value.lis", source);
    check_project(root.path(), &cli, MAIN);
    let warm = check_project(root.path(), &editor, MAIN);
    assert!(warm.emit_input.cached_packages.contains("dependency"));
}

#[test]
fn nested_and_underscored_packages_get_separate_cache_files() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("foo/bar", "bar.lis", "pub fn value() -> int { 1 }\n");
    loader.add_file("foo_bar", "bar.lis", "pub fn value() -> string { \"x\" }\n");
    let main = "import \"foo/bar\"\nimport \"foo_bar\"\nfn main() { let _: int = bar.value(); let _: string = foo_bar.value() }\n";
    let cold = check_project(root.path(), &loader, main);
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    let cache = root
        .path()
        .join("target/.lisette/cache")
        .join(stdlib::Target::host().cache_segment());
    assert!(cache.join("foo_sbar.cache").is_file());
    assert!(cache.join("foo__bar.cache").is_file());
    let warm = check_project(root.path(), &loader, main);
    assert!(warm.errors().is_empty(), "{:?}", warm.errors());
    assert!(warm.emit_input.cached_packages.contains("foo/bar"));
    assert!(warm.emit_input.cached_packages.contains("foo_bar"));
}

const PUBLIC_METHODS_WITH_LINTS: &str = "pub struct Total { pub value: int }\nimpl Total {\n  pub fn add(self, amount: int) -> Total {\n    let mut value = self.value\n    value = value + amount\n    Total { value }\n  }\n}\nfn helper() -> int { 1 }\npub fn value(input: int) -> int { input }\n";

#[test]
fn every_lint_replays_from_the_cache() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "dependency",
        "total.lis",
        &PUBLIC_METHODS_WITH_LINTS.replace("  pub fn add(", "  pub fn add_public(self) -> int { self.double() }\n  fn double(self) -> int { self.value * 2 }\n  pub fn add("),
    );
    let cold = check_project(root.path(), &loader, MAIN);
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    for code in ["lint.manual_compound_assignment", "lint.unused_function"] {
        assert!(
            cold.lints()
                .iter()
                .any(|diagnostic| diagnostic.code_str() == Some(code)),
            "{code}: {:?}",
            cold.lints()
        );
    }
    let warm = check_project(root.path(), &loader, MAIN);
    assert!(warm.emit_input.cached_packages.contains("dependency"));
    assert_eq!(diagnostics(&cold), diagnostics(&warm));
}

const INTERFACE_DEPENDENCY: &str = "pub struct Item { pub value: int }\nimpl Item {\n  fn equals(self, other: Item) -> bool { self.value == other.value }\n  pub fn fooBar(self) -> int { self.value }\n}\npub interface Eq { fn equals(other: Item) -> bool }\npub fn value(input: int) -> int { input }\n";

#[test]
fn cached_importers_keep_dependency_methods_used_through_an_interface() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "item.lis", INTERFACE_DEPENDENCY);
    loader.add_file("middle", "middle.lis", "import \"dependency\"\nfn accept(_item: dependency.Eq) {}\ninterface Named { fn fooBar() -> int }\nfn take(_named: Named) {}\npub fn run() -> int {\n  accept(dependency.Item { value: 1 })\n  take(dependency.Item { value: 2 })\n  dependency.value(1)\n}\n");
    let main = "import \"middle\"\nfn main() { let _ = middle.run() }\n";
    let cold = analyze_project(
        root.path(),
        &loader,
        main,
        CompilePhase::Check,
        RecoverTarget::None,
    );
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    let dependency_lints = |analysis: &Analysis| {
        diagnostics(analysis)
            .into_iter()
            .filter(|diagnostic| diagnostic.to_string().contains("dependency/item.lis"))
            .count()
    };
    assert_eq!(dependency_lints(&cold), 0, "{:?}", cold.lints());
    let recovered = analyze_project(
        root.path(),
        &loader,
        main,
        CompilePhase::Check,
        RecoverTarget::Package("dependency".into()),
    );
    assert!(recovered.emit_input.cached_packages.contains("middle"));
    assert!(!recovered.emit_input.cached_packages.contains("dependency"));
    assert_eq!(diagnostics(&cold), diagnostics(&recovered));
}

#[test]
fn importer_changes_refresh_cached_warnings_about_dependency_methods() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file("dependency", "item.lis", INTERFACE_DEPENDENCY);
    let uses_methods = "import \"dependency\"\nfn accept(_item: dependency.Eq) {}\ninterface Named { fn fooBar() -> int }\nfn take(_named: Named) {}\nfn main() {\n  accept(dependency.Item { value: 1 })\n  take(dependency.Item { value: 2 })\n  let _ = dependency.value(1)\n}\n";
    let first = check_project(root.path(), &loader, uses_methods);
    assert!(first.errors().is_empty(), "{:?}", first.errors());
    let changed = check_project(root.path(), &loader, MAIN);
    assert!(!changed.emit_input.cached_packages.contains("dependency"));
    let cold_root = tempfile::tempdir().unwrap();
    let cold = check_project(cold_root.path(), &loader, MAIN);
    for code in ["lint.unused_function", "lint.non_snake_case_function"] {
        assert!(
            cold.lints()
                .iter()
                .any(|diagnostic| diagnostic.code_str() == Some(code)),
            "{code}: {:?}",
            cold.lints()
        );
    }
    assert_eq!(diagnostics(&cold), diagnostics(&changed));
    let warm = check_project(root.path(), &loader, MAIN);
    assert!(warm.emit_input.cached_packages.contains("dependency"));
    assert_eq!(diagnostics(&cold), diagnostics(&warm));
}

#[test]
fn warm_and_cold_checks_list_diagnostics_in_the_same_order() {
    let root = tempfile::tempdir().unwrap();
    let mut loader = MemoryLoader::new();
    loader.add_file(
        "alpha",
        "total.lis",
        &format!("import \"zeta\"\n{PUBLIC_METHODS_WITH_LINTS}pub fn chained() -> int {{ zeta.value(1) }}\n"),
    );
    loader.add_file("zeta", "total.lis", PUBLIC_METHODS_WITH_LINTS);
    let main = "import \"alpha\"\nfn main() {\n  let mut n = alpha.value(1)\n  n = n + alpha.chained()\n  let _ = n\n}\n";
    let order = |analysis: &Analysis| -> Vec<String> {
        analysis
            .diagnostics()
            .iter()
            .map(|diagnostic| {
                let file = diagnostic
                    .file_id()
                    .map(|id| &analysis.emit_input.files[&id])
                    .map(|file| format!("{}/{}", file.package_id, file.name));
                format!("{file:?} {:?}", diagnostic.code_str())
            })
            .collect()
    };
    let cold = check_project(root.path(), &loader, main);
    assert!(cold.errors().is_empty(), "{:?}", cold.errors());
    let warm = check_project(root.path(), &loader, main);
    assert!(warm.emit_input.cached_packages.contains("alpha"));
    assert!(warm.emit_input.cached_packages.contains("zeta"));
    assert_eq!(order(&cold), order(&warm));
}
