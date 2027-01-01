use diagnostics::resolve;
use std::env;
use std::mem;
use std::path::Path;
use std::thread;

use rustc_hash::FxHashMap;

use deps::TypedefLocator;
use diagnostics::LisetteDiagnostic;
use emit::{EmitOptions, OutputFile, Planner, SourcePaths};

use semantics::analyze;
use semantics::{AnalyzeInput, EntryFile, RecoverTarget};
use semantics::{EmitStamp, discard_package_cache};

use semantics::CompilePhase;
use semantics::Loader;
pub use semantics::{AnalysisScope as CompileScope, ProjectKind};
use syntax::program::EmitInput;
pub use syntax::program::TestIndex;

#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub source: String,
    pub filename: String,
}

/// Per-file source, with key as file_id, for mapping diagnostics back to source text.
pub type Sources = FxHashMap<u32, SourceInfo>;

#[derive(Debug)]
pub struct CompileConfig<'a> {
    pub mode: CompileMode,
    pub go_module: &'a str,
    pub entry_package_name: &'a str,
    pub scope: CompileScope,
    pub locator: &'a TypedefLocator,
    pub trimmed_source_root: Option<&'a Path>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileMode {
    Check,
    Emit { sourcemap: bool },
    Test,
}

impl CompileMode {
    fn phase(self) -> CompilePhase {
        match self {
            Self::Check => CompilePhase::Check,
            Self::Emit { .. } => CompilePhase::Emit {
                emit_build: emit::BUILD_HASH,
            },
            Self::Test => CompilePhase::Test {
                emit_build: emit::BUILD_HASH,
            },
        }
    }

    fn emit_options(self, trimmed_source_root: Option<&Path>, go_module: &str) -> EmitOptions {
        match self {
            Self::Check => EmitOptions {
                sourcemap: false,
                source_paths: None,
                emit_tests: false,
            },
            Self::Emit { sourcemap } => EmitOptions {
                sourcemap,
                source_paths: sourcemap
                    .then(|| source_paths(trimmed_source_root, go_module))
                    .flatten(),
                emit_tests: false,
            },
            Self::Test => EmitOptions {
                sourcemap: true,
                source_paths: source_paths(trimmed_source_root, go_module),
                emit_tests: true,
            },
        }
    }

    fn keeps_go_files(self) -> bool {
        !matches!(self, Self::Check)
    }

    pub fn sourcemap(self) -> bool {
        matches!(self, Self::Emit { sourcemap: true } | Self::Test)
    }

    fn disables_cache(self) -> bool {
        matches!(self, Self::Emit { sourcemap: true } | Self::Test)
    }
}

fn source_paths(trimmed_source_root: Option<&Path>, go_module: &str) -> Option<SourcePaths> {
    let working_dir = env::current_dir().ok()?;
    let Some(root) = trimmed_source_root else {
        return Some(SourcePaths::absolute(working_dir));
    };
    Some(SourcePaths::trimmed(
        working_dir.canonicalize().ok()?,
        root.canonicalize().ok()?,
        go_module,
    ))
}

pub struct CompileEntry<'a> {
    pub source: &'a str,
    pub filename: &'a str,
    pub display_path: &'a str,
}

pub enum CompileInput<'a> {
    Binary(CompileEntry<'a>),
    Library,
}

#[derive(Debug)]
pub struct CompileResult {
    pub output: Vec<OutputFile>,
    pub diagnostics: Vec<LisetteDiagnostic>,
    pub sources: Sources,
    pub user_file_count: usize,
    pub live_packages: Vec<String>,
    pub emit_stamps: Vec<EmitStamp>,
    pub test_index: TestIndex,
    pub source_paths: Option<SourcePaths>,
}

impl CompileResult {
    pub fn errors(&self) -> &[LisetteDiagnostic] {
        &self.diagnostics[..self.error_count()]
    }

    pub fn lints(&self) -> &[LisetteDiagnostic] {
        &self.diagnostics[self.error_count()..]
    }

    fn error_count(&self) -> usize {
        self.diagnostics
            .partition_point(LisetteDiagnostic::is_error)
    }
}

pub fn compile(
    input: CompileInput<'_>,
    config: CompileConfig<'_>,
    fs: &dyn Loader,
) -> CompileResult {
    let CompileConfig {
        mode,
        go_module,
        entry_package_name,
        scope,
        locator,
        trimmed_source_root,
    } = config;
    let (entry_file, project_kind) = match input {
        CompileInput::Binary(entry) => (
            Some(EntryFile::new(
                entry.source.to_string(),
                entry.filename.to_string(),
                entry.display_path.to_string(),
            )),
            ProjectKind::Binary,
        ),
        CompileInput::Library => (None, ProjectKind::Library),
    };

    let disable_cache = mode.disables_cache();
    let emit_options = mode.emit_options(trimmed_source_root, go_module);
    let project_root = match &scope {
        CompileScope::Project(root) if !disable_cache => Some(root.clone()),
        _ => None,
    };
    let emit_tests = emit_options.emit_tests;
    let source_paths = emit_options.source_paths.clone();

    let mut analysis = analyze(AnalyzeInput {
        cancellation: Default::default(),
        load_siblings: !matches!(&scope, CompileScope::Script { .. }),
        scope,
        loader: fs,
        entry: entry_file,
        compile_phase: mode.phase(),
        project_kind,
        locator,
        go_module,
        disable_cache,
        recover_target: RecoverTarget::None,
    });
    for failure in &analysis.cache_write_failures {
        eprintln!(
            "warning: failed to write cache for {}: {}",
            failure.package_id, failure.error
        );
    }
    let failed = analysis.failed();
    let emit_result = (!failed).then(|| match mode {
        CompileMode::Check => {
            Planner::check(&mut analysis.emit_input, go_module, entry_package_name)
                .map(|()| Vec::new())
        }
        CompileMode::Emit { .. } | CompileMode::Test => Planner::emit(
            &mut analysis.emit_input,
            go_module,
            entry_package_name,
            emit_options,
        ),
    });

    if let (Some(root), Some(Err(rejections))) = (&project_root, &emit_result) {
        discard_rejected_caches(root, locator.target(), &analysis.emit_input, rejections);
    }

    let mut diagnostics = analysis.take_diagnostics();
    if !emit_tests {
        for package in &analysis.unreachable_packages {
            diagnostics.push(resolve::unreachable_package(
                &package.id,
                &package.importers,
            ));
        }
    }

    let mut sources = Sources::default();
    let mut live_packages = Vec::new();
    let mut user_file_count = 0;
    let files = mem::take(&mut analysis.emit_input.files);
    let mut spent_files = Vec::with_capacity(files.len());
    #[expect(clippy::iter_over_hash_type)]
    for (file_id, mut file) in files {
        if !file.is_d_lis() {
            user_file_count += 1;
            live_packages.push(mem::take(&mut file.package_id));
        }
        sources.insert(
            file_id,
            SourceInfo {
                source: mem::take(&mut file.source),
                filename: mem::take(&mut file.display_path),
            },
        );
        spent_files.push(file);
    }
    live_packages.sort_unstable();
    live_packages.dedup();
    let test_index = mem::take(&mut analysis.emit_input.test_index);

    let output = match emit_result {
        Some(Ok(output)) if mode.keeps_go_files() => output,
        Some(Ok(_)) | None => Vec::new(),
        Some(Err(emit_diagnostics)) => {
            let mut error_count = diagnostics.partition_point(LisetteDiagnostic::is_error);
            for diagnostic in emit_diagnostics {
                if diagnostic.is_error() {
                    diagnostics.insert(error_count, diagnostic);
                    error_count += 1;
                } else {
                    diagnostics.push(diagnostic);
                }
            }
            Vec::new()
        }
    };

    let emit_stamps = mem::take(&mut analysis.emit_stamps);
    thread::spawn(move || drop((analysis, spent_files)));

    CompileResult {
        output,
        diagnostics,
        sources,
        user_file_count,
        live_packages,
        emit_stamps,
        test_index,
        source_paths,
    }
}

/// A rejected package loses its cache, so that the next run compiles it and reports the rejection again.
fn discard_rejected_caches(
    root: &Path,
    target: stdlib::Target,
    input: &EmitInput,
    rejections: &[LisetteDiagnostic],
) {
    let mut packages: Vec<&str> = rejections
        .iter()
        .filter_map(LisetteDiagnostic::file_id)
        .filter_map(|file_id| input.files.get(&file_id))
        .map(|file| file.package_id.as_str())
        .collect();
    packages.sort_unstable();
    packages.dedup();
    for package_id in packages {
        let _ = discard_package_cache(root, package_id, target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::LocalFileSystem;
    use semantics::PARALLEL_THRESHOLD;
    use std::fs as stdfs;
    use std::path::{Path, PathBuf};
    use tempfile::tempdir;

    fn cache_file(root: &Path, package_id: &str) -> PathBuf {
        root.join("target")
            .join(".lisette")
            .join("cache")
            .join(stdlib::Target::host().cache_segment())
            .join(format!("{package_id}.cache"))
    }

    fn check_diagnostics(project_dir: &Path) -> Vec<(bool, Option<String>)> {
        let (_, locator) =
            TypedefLocator::from_project_with_manifest(project_dir, stdlib::Target::host())
                .unwrap();
        let src_main = project_dir.join("src").join("main.lis");
        let source = stdfs::read_to_string(&src_main).unwrap();
        let config = CompileConfig {
            mode: CompileMode::Check,
            go_module: "test",
            entry_package_name: "main",
            scope: CompileScope::Project(project_dir.to_path_buf()),
            locator: &locator,
            trimmed_source_root: None,
        };
        let working_dir = src_main
            .parent()
            .and_then(|p| p.to_str())
            .expect("temp project path is valid utf-8");
        let fs_loader = LocalFileSystem::new(working_dir, Some(project_dir));
        let result = compile(
            CompileInput::Binary(CompileEntry {
                source: &source,
                filename: "main.lis",
                display_path: "src/main.lis",
            }),
            config,
            &fs_loader,
        );

        let mut diags: Vec<(bool, Option<String>)> = result
            .diagnostics
            .iter()
            .map(|d| (d.is_error(), d.code_str().map(|s| s.to_string())))
            .collect();
        diags.sort();
        diags
    }

    fn compile_project_source(
        source: &str,
        project_kind: ProjectKind,
        mode: CompileMode,
        entry_package_name: &str,
    ) -> CompileResult {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::create_dir_all(root.join("src")).unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"test\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let filename = match project_kind {
            ProjectKind::Binary => "main.lis",
            ProjectKind::Library => "lib.lis",
        };
        stdfs::write(root.join("src").join(filename), source).unwrap();

        let (_, locator) =
            TypedefLocator::from_project_with_manifest(root, stdlib::Target::host()).unwrap();
        let source_path = root.join("src").join(filename);
        let config = CompileConfig {
            mode,
            go_module: "test",
            entry_package_name,
            scope: CompileScope::Project(root.to_path_buf()),
            locator: &locator,
            trimmed_source_root: None,
        };
        let fs_loader =
            LocalFileSystem::new(source_path.parent().unwrap().to_str().unwrap(), Some(root));
        let input = match project_kind {
            ProjectKind::Binary => CompileInput::Binary(CompileEntry {
                source,
                filename,
                display_path: "src/main.lis",
            }),
            ProjectKind::Library => CompileInput::Library,
        };
        compile(input, config, &fs_loader)
    }

    #[test]
    fn entry_package_name_fact_reaches_emitted_output() {
        let result = compile_project_source(
            "fn main() {}\n",
            ProjectKind::Binary,
            CompileMode::Emit { sourcemap: false },
            "widget",
        );
        assert!(result.errors().is_empty(), "{:?}", result.errors());
        assert!(
            result.output.iter().any(|f| f.package_name == "widget"),
            "the entry-package-name fact should reach emitted output, got: {:?}",
            result
                .output
                .iter()
                .map(|f| f.package_name.clone())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn check_reports_what_emit_rejects_and_keeps_no_go_files() {
        let source = "#[display]\nstruct A {\n  x: int,\n}\n\nimpl A {\n  fn to_string(self) -> int {\n    0\n  }\n}\n\nfn main() {\n  let a = A { x: 1 }\n  let _ = a.to_string()\n}\n";
        let codes = |phase| {
            let result = compile_project_source(source, ProjectKind::Binary, phase, "main");
            let codes: Vec<String> = result
                .errors()
                .iter()
                .filter_map(|d| d.code_str().map(str::to_string))
                .collect();
            (codes, result.output.is_empty())
        };
        let build = codes(CompileMode::Emit { sourcemap: false });
        assert!(build.0.contains(&"emit.go_name_collision".to_string()));
        assert_eq!(codes(CompileMode::Check), build);

        let clean = compile_project_source(
            "fn main() {}\n",
            ProjectKind::Binary,
            CompileMode::Check,
            "main",
        );
        assert!(clean.errors().is_empty() && clean.output.is_empty());
    }

    #[test]
    fn library_main_function_skips_binary_signature_check() {
        let binary = compile_project_source(
            "fn main(x: int) {}\n",
            ProjectKind::Binary,
            CompileMode::Check,
            "main",
        );
        assert!(
            binary
                .errors()
                .iter()
                .any(|d| d.code_str() == Some("infer.invalid_main_signature")),
            "a binary `main` with parameters must be rejected"
        );

        let library = compile_project_source(
            "fn main(x: int) {}\n",
            ProjectKind::Library,
            CompileMode::Check,
            "main",
        );
        assert!(
            !library
                .errors()
                .iter()
                .any(|d| d.code_str() == Some("infer.invalid_main_signature")),
            "a library `main` is an ordinary function, not a binary entrypoint"
        );
    }

    #[test]
    fn syntax_error_stops_batch_analysis_but_retains_entry_source() {
        let result =
            compile_project_source("fn main(", ProjectKind::Binary, CompileMode::Check, "main");

        assert_eq!(
            (
                result
                    .errors()
                    .first()
                    .and_then(LisetteDiagnostic::code_str),
                result.user_file_count,
                result.sources.get(&0).map(|source| source.source.as_str()),
                result.output.is_empty(),
            ),
            (Some("parse.unexpected_token"), 1, Some("fn main("), true)
        );
    }

    #[test]
    fn warm_check_keeps_reporting_what_emit_rejects_in_a_package() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::create_dir_all(root.join("src").join("shapes")).unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"github.com/test/cache\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("main.lis"),
            "import \"shapes\"\n\nfn main() {\n  let _ = shapes.make()\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("shapes").join("shapes.lis"),
            "#[display]\npub struct A {\n  x: int,\n}\n\nimpl A {\n  pub fn to_string(self) -> int {\n    0\n  }\n}\n\npub fn make() -> A {\n  A { x: 1 }\n}\n",
        )
        .unwrap();

        let collision = (true, Some("emit.go_name_collision".to_string()));
        for run in ["cold", "warm", "warm again"] {
            assert!(
                check_diagnostics(root).contains(&collision),
                "{run} check must report the emit rejection"
            );
        }
    }

    #[test]
    fn warm_diagnostics_match_cold_for_param_position_leak() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::create_dir_all(root.join("src").join("leaky")).unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"github.com/test/cache\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("main.lis"),
            "import \"leaky\"\n\nfn main() {\n  let _ = leaky.make_item(42)\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("leaky").join("leaky.lis"),
            "struct Item {\n  pub id: int,\n}\n\n\
             pub fn extract_id(it: Item) -> int {\n  it.id\n}\n\n\
             pub fn make_item(id: int) -> int {\n  let it = Item { id: id }\n  it.id\n}\n",
        )
        .unwrap();

        let cold = check_diagnostics(root);
        let warm = check_diagnostics(root);
        let warm_again = check_diagnostics(root);

        assert!(
            cold.iter()
                .any(|(_, code)| code.as_deref() == Some("lint.internal_type_leak")),
            "cold run must produce internal_type_leak; otherwise the test is not exercising the bug. got: {:?}",
            cold
        );
        assert_eq!(
            cold, warm,
            "diagnostics diverge between cold and first warm build"
        );
        assert_eq!(
            cold, warm_again,
            "diagnostics diverge between cold and second warm build"
        );
        assert!(
            cache_file(root, "leaky").exists(),
            "leaky has only cacheable warnings; cache must write it"
        );
    }

    #[test]
    fn a_dependency_edit_invalidates_its_dependents_on_a_warm_build() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::create_dir_all(root.join("src").join("top")).unwrap();
        stdfs::create_dir_all(root.join("src").join("dep")).unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"github.com/test/edges\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("main.lis"),
            "import \"top\"\n\nfn main() {\n  let _ = top.value()\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("top").join("top.lis"),
            "import \"dep\"\n\npub fn value() -> int {\n  dep.number()\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("dep").join("dep.lis"),
            "pub fn number() -> int { 1 }\n",
        )
        .unwrap();

        let cold = check_diagnostics(root);
        assert!(cold.is_empty(), "fixture must be clean; got: {cold:?}");
        assert!(
            cache_file(root, "top").exists(),
            "top must be cached for this test to be meaningful"
        );

        stdfs::write(
            root.join("src").join("dep").join("dep.lis"),
            "pub fn number() -> string { \"one\" }\n",
        )
        .unwrap();

        let warm = check_diagnostics(root);
        assert!(
            warm.iter().any(|(is_error, _)| *is_error),
            "editing `dep` must invalidate `top`, whose edge comes from the scanner; got: {warm:?}"
        );
    }

    #[test]
    fn a_third_party_typedef_edit_gives_the_same_diagnostics_warm_and_cold() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("proj");
        stdfs::create_dir_all(root.join("src").join("util")).unwrap();
        stdfs::create_dir_all(tmp.path().join("gomod")).unwrap();
        stdfs::write(
            tmp.path().join("gomod").join("go.mod"),
            "module example.com/gomod\n\ngo 1.22\n",
        )
        .unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"proj\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n\"example.com/gomod\" = { path = \"../gomod\" }\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("main.lis"),
            "import \"util\"\n\nfn main() {\n  let _ = util.value()\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("util").join("util.lis"),
            "import \"go:example.com/gomod\"\n\npub fn value() -> int {\n  gomod.Get()\n}\n",
        )
        .unwrap();
        let typedef = deps::typedef_cache_dir(&root)
            .join(stdlib::Target::host().cache_segment())
            .join("replaced/example.com/gomod/local/gomod.d.lis");
        stdfs::create_dir_all(typedef.parent().unwrap()).unwrap();
        let (_, locator) =
            TypedefLocator::from_project_with_manifest(&root, stdlib::Target::host()).unwrap();
        stdfs::write(&typedef, "pub fn Get() -> int\n").unwrap();
        locator.stamp_local_typedef(&typedef);

        let first = check_diagnostics(&root);
        assert!(first.is_empty(), "fixture must be clean; got: {first:?}");
        assert!(
            cache_file(&root, "util").exists(),
            "util must be cached for this test to be meaningful"
        );

        stdfs::write(
            tmp.path().join("gomod").join("gomod.go"),
            "package gomod\n\nfunc Get() string { return \"x\" }\n",
        )
        .unwrap();
        stdfs::write(&typedef, "pub fn Get() -> string\n").unwrap();
        let (_, locator) =
            TypedefLocator::from_project_with_manifest(&root, stdlib::Target::host()).unwrap();
        locator.stamp_local_typedef(&typedef);
        let warm = check_diagnostics(&root);
        stdfs::remove_dir_all(root.join("target").join(".lisette").join("cache")).unwrap();
        let cold = check_diagnostics(&root);
        assert!(!cold.is_empty(), "the edited typedef must reject `util`");
        assert_eq!(warm, cold, "a warm check must match a cold check");
    }

    #[test]
    fn a_package_whose_body_fails_to_parse_still_reports_its_syntax_error() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::create_dir_all(root.join("src").join("broken")).unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"github.com/test/broken\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("main.lis"),
            "import \"broken\"\n\nfn main() {\n  let _ = broken.value()\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("broken").join("broken.lis"),
            "import \"go:fmt\"\n\npub fn value() -> int {\n",
        )
        .unwrap();

        let diagnostics = check_diagnostics(root);

        assert!(
            diagnostics.iter().any(
                |(is_error, code)| *is_error && code.as_deref() == Some("parse.unclosed_block")
            ),
            "a readable prologue must not hide a broken body; got: {diagnostics:?}"
        );
    }

    fn analyze_cache_state(project_dir: &Path) -> (Vec<String>, Vec<(bool, Option<String>)>) {
        let (_, locator) =
            TypedefLocator::from_project_with_manifest(project_dir, stdlib::Target::host())
                .unwrap();
        let src_main = project_dir.join("src").join("main.lis");
        let source = stdfs::read_to_string(&src_main).unwrap();
        let working_dir = src_main
            .parent()
            .and_then(|p| p.to_str())
            .expect("temp project path is valid utf-8");
        let fs_loader = LocalFileSystem::new(working_dir, Some(project_dir));
        let result = analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: true,
            scope: CompileScope::Project(project_dir.to_path_buf()),
            loader: &fs_loader,
            entry: Some(EntryFile::new(
                source,
                "main.lis".to_string(),
                "src/main.lis".to_string(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &locator,
            go_module: "test",
            disable_cache: false,
            recover_target: RecoverTarget::None,
        });

        let mut cached: Vec<String> = result.emit_input.cached_packages.iter().cloned().collect();
        cached.sort();
        let mut diags: Vec<(bool, Option<String>)> = result
            .diagnostics()
            .iter()
            .map(|d| (d.is_error(), d.code_str().map(|s| s.to_string())))
            .collect();
        diags.sort();
        (cached, diags)
    }

    #[test]
    fn warm_build_parallel_cache_load_matches_cold() {
        const N: usize = PARALLEL_THRESHOLD + 1;
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"github.com/test/parcache\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();

        let mut main = String::new();
        for i in 0..N {
            stdfs::create_dir_all(root.join("src").join(format!("m{i}"))).unwrap();
            stdfs::write(
                root.join("src")
                    .join(format!("m{i}"))
                    .join(format!("m{i}.lis")),
                format!("pub fn val() -> int {{ {i} }}\n"),
            )
            .unwrap();
            main.push_str(&format!("import \"m{i}\"\n"));
        }
        let sum = (0..N)
            .map(|i| format!("m{i}.val()"))
            .collect::<Vec<_>>()
            .join(" + ");
        main.push_str(&format!("\nfn main() {{\n  let _ = {sum}\n}}\n"));
        stdfs::write(root.join("src").join("main.lis"), main).unwrap();

        let mut expected: Vec<String> = (0..N).map(|i| format!("m{i}")).collect();
        expected.sort();

        let (cold_cached, cold_diags) = analyze_cache_state(root);
        assert!(
            cold_cached.is_empty(),
            "cold run must load nothing from cache; got: {cold_cached:?}"
        );
        assert!(
            cold_diags.is_empty(),
            "fixture must be clean; got: {cold_diags:?}"
        );
        for i in 0..N {
            assert!(
                cache_file(root, &format!("m{i}")).exists(),
                "m{i} must be cached after the cold run"
            );
        }

        let (warm_cached, warm_diags) = analyze_cache_state(root);
        assert_eq!(
            warm_cached, expected,
            "warm run must serve every package from cache via the parallel path"
        );
        assert_eq!(
            warm_diags, cold_diags,
            "warm cross-package resolution must match cold"
        );
    }

    fn test_index_names(project_dir: &Path) -> Vec<String> {
        let (_, locator) =
            TypedefLocator::from_project_with_manifest(project_dir, stdlib::Target::host())
                .unwrap();
        let src_main = project_dir.join("src").join("main.lis");
        let source = stdfs::read_to_string(&src_main).unwrap();
        let working_dir = src_main
            .parent()
            .and_then(|p| p.to_str())
            .expect("temp project path is valid utf-8");
        let fs_loader = LocalFileSystem::new(working_dir, Some(project_dir));
        let output = analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: true,
            scope: CompileScope::Project(project_dir.to_path_buf()),
            loader: &fs_loader,
            entry: Some(EntryFile::new(
                source,
                "main.lis".to_string(),
                "src/main.lis".to_string(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &locator,
            go_module: "test",
            disable_cache: false,
            recover_target: RecoverTarget::None,
        });
        let mut names: Vec<String> = output
            .emit_input
            .test_index
            .tests()
            .iter()
            .map(|test| test.qualified_name().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn test_index_retains_cached_package_tests_on_warm_build() {
        let tmp = tempdir().unwrap();
        let root = tmp.path();
        stdfs::create_dir_all(root.join("src").join("math")).unwrap();
        stdfs::write(
            root.join("lisette.toml"),
            "[project]\nname = \"github.com/test/tests\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("main.lis"),
            "import \"math\"\n\nfn main() {\n  let _ = math.add(1, 2)\n}\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("math").join("math.lis"),
            "pub fn add(a: int, b: int) -> int { a + b }\n",
        )
        .unwrap();
        stdfs::write(
            root.join("src").join("math").join("math.test.lis"),
            "#[test]\npub fn alpha() {}\n",
        )
        .unwrap();

        let cold = test_index_names(root);
        assert!(
            cold.contains(&"math.alpha".to_string()),
            "cold run must record math.alpha, got: {cold:?}"
        );

        assert!(
            cache_file(root, "math").exists(),
            "math must be cached after the cold run for this test to be meaningful"
        );

        let warm = test_index_names(root);
        assert_eq!(
            cold, warm,
            "tests in a cached package must survive a warm build"
        );
    }
}
