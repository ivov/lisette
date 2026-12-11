use diagnostics::resolve;
mod analyze;
pub(super) mod cache;
mod entry;
mod entry_function;
pub(super) mod package_graph;
mod packages;
pub(super) mod path;
pub(super) mod prelude;
pub(super) mod run;

use rustc_hash::FxHashSet;

use entry::{
    EntryDeclaration, compute_roots, declare_entry_file, find_unreachable_packages,
    load_sibling_files,
};
use packages::{PackageInferenceInput, infer_all_packages};

pub use analyze::{Analysis, CacheWriteFailure, analyze};
pub use entry::UnreachablePackage;

use std::mem;
use std::path::{Path, PathBuf};

use diagnostics::{LisetteDiagnostic, LocalSink};
use syntax::FileParseStatus;
use syntax::package_id::strip_go_prefix;
use syntax::program::{File, Package};

use deps::TypedefLocator;

use crate::input::loader::ParseMode;
use crate::input::{
    AnalysisScope, AnalyzeInput, CompilePhase, EntryFile, GoTypedef, ProjectKind, RecoverTarget,
    ScriptUnit,
};

use crate::declare::go_imports::{GoImportSite, report_unless_found};
use crate::declare::{DeclaredPackage, GoPackageLoader, PredeclaredPackage};
use crate::driver::cache::{
    CompiledPackage, PackageInterface, PackageSourceHashes, build_cached_package,
    compute_package_hash, get_dependency_package_hashes,
    go_stdlib::{self, load_cached_go_package},
    is_cache_disabled, package_source_hashes, prelude as prelude_cache, try_load_cache,
};
use crate::driver::package_graph::{
    DependencyGraph, PackageGraphOptions, PackageGraphResult, Roots, ScannedFile,
    build_package_graph,
};
use crate::driver::prelude::{parse_and_declare_prelude, parse_and_declare_test_prelude};
use crate::input::loader::{DiscoveredPackages, Loader};
use crate::model::store::{ENTRY_FILE_ID, Store};
use crate::model::{PARALLEL_THRESHOLD, map_above_threshold};
use crate::settle::freeze::{FrozenFacts, ObligationReport, report_obligations_and_split_facts};
use crate::task::{TaskOutput, TaskState};
use syntax::ENTRY_PACKAGE_ID;

enum LazyGoStdlibCache {
    Unloaded,
    Missing,
    Loaded(go_stdlib::GoStdlibCache),
}

impl LazyGoStdlibCache {
    fn new() -> Self {
        Self::Unloaded
    }

    fn get_or_load(&mut self, target: stdlib::Target) -> Option<&go_stdlib::GoStdlibCache> {
        if matches!(self, Self::Unloaded) {
            *self = match go_stdlib::try_load_go_stdlib_cache(target) {
                Some(cache) => Self::Loaded(cache),
                None => Self::Missing,
            };
        }
        match self {
            Self::Loaded(cache) => Some(cache),
            Self::Unloaded | Self::Missing => None,
        }
    }

    fn take_loaded(&mut self) -> Option<go_stdlib::GoStdlibCache> {
        match mem::replace(self, Self::Missing) {
            Self::Loaded(cache) => Some(cache),
            Self::Unloaded | Self::Missing => None,
        }
    }

    fn package_ids(&self) -> Option<FxHashSet<String>> {
        match self {
            Self::Loaded(cache) => Some(cache.package_ids().cloned().collect()),
            Self::Unloaded | Self::Missing => None,
        }
    }
}

pub struct GoPackageSources<'a> {
    locator: &'a TypedefLocator,
    stdlib_cache: Option<&'a mut LazyGoStdlibCache>,
}

impl<'a> GoPackageSources<'a> {
    pub fn new(locator: &'a TypedefLocator) -> Self {
        Self {
            locator,
            stdlib_cache: None,
        }
    }
}

impl<'a> GoPackageLoader<'a> for GoPackageSources<'a> {
    fn locator(&self) -> &'a TypedefLocator {
        self.locator
    }

    fn load_cached(&mut self, store: &mut Store, package_id: &str) -> bool {
        let go_pkg = strip_go_prefix(package_id).unwrap_or(package_id);
        if !deps::is_stdlib(go_pkg) {
            return false;
        }
        let target = self.locator.target();
        let Some(cache) = self
            .stdlib_cache
            .as_deref_mut()
            .and_then(|cache| cache.get_or_load(target))
        else {
            return false;
        };
        load_cached_go_package(store, package_id, cache, target);
        store.has(package_id)
    }
}

pub struct InferenceOutput {
    dependencies: Option<DependencyGraph>,
    store: Store,
    facts: FrozenFacts,
    sink: LocalSink,
    has_pre_check_errors: bool,
    compiled_packages: Vec<CompiledPackage>,
    reused_packages: Vec<CompiledPackage>,
    cached_packages: FxHashSet<String>,
    cached_diagnostics: Vec<LisetteDiagnostic>,
    cache_root: Option<PathBuf>,
    unreachable_packages: Vec<UnreachablePackage>,
    entry_parse_errors: Vec<syntax::ParseError>,
    stale_packages: FxHashSet<String>,
}

#[derive(Clone, Copy)]
enum PreludeCacheState {
    Hit,
    Miss,
}

enum CacheState<'a> {
    Disabled,
    Enabled {
        project_root: Option<&'a Path>,
        prelude: PreludeCacheState,
        go_stdlib: LazyGoStdlibCache,
    },
}

impl<'a> CacheState<'a> {
    fn is_disabled(&self) -> bool {
        matches!(self, Self::Disabled)
    }

    fn project_root(&self) -> Option<&'a Path> {
        match self {
            Self::Disabled => None,
            Self::Enabled { project_root, .. } => *project_root,
        }
    }

    fn should_save_prelude(&self) -> bool {
        matches!(
            self,
            Self::Enabled {
                prelude: PreludeCacheState::Miss,
                ..
            }
        )
    }

    fn go_stdlib_mut(&mut self) -> Option<&mut LazyGoStdlibCache> {
        match self {
            Self::Disabled => None,
            Self::Enabled { go_stdlib, .. } => Some(go_stdlib),
        }
    }

    fn go_package_ids(&self) -> Option<FxHashSet<String>> {
        match self {
            Self::Disabled => None,
            Self::Enabled { go_stdlib, .. } => go_stdlib.package_ids(),
        }
    }
}

fn load_prelude_and_cache_state<'a>(
    store: &mut Store,
    sink: &LocalSink,
    cache_disabled: bool,
    project_root: Option<&'a Path>,
) -> CacheState<'a> {
    if cache_disabled {
        parse_and_declare_prelude(store, sink);
        return CacheState::Disabled;
    }

    let hit = prelude_cache::try_load_prelude_cache().is_some_and(|cached| {
        prelude_cache::declare_cached_prelude(store, cached);
        true
    });
    let prelude = if hit {
        PreludeCacheState::Hit
    } else {
        parse_and_declare_prelude(store, sink);
        PreludeCacheState::Miss
    };

    CacheState::Enabled {
        project_root,
        prelude,
        go_stdlib: LazyGoStdlibCache::new(),
    }
}

pub fn run_inference(input: &AnalyzeInput, stale_packages: &FxHashSet<String>) -> InferenceOutput {
    let mut store = Store::new();
    let sink = LocalSink::new();
    let include_tests = input.compile_phase.includes_tests();

    store.add_package(ENTRY_PACKAGE_ID);
    let entry = declare_entry_file(&mut store, &sink, input.entry.clone(), include_tests);
    if store
        .get_file(ENTRY_FILE_ID)
        .is_some_and(|file| file.parse_status == FileParseStatus::Failed)
    {
        return failed_entry_output(
            store,
            sink,
            input.project_kind,
            input.scope.script_unit(),
            entry,
        );
    }
    if input.load_siblings {
        load_sibling_files(
            &mut store,
            &sink,
            input.loader,
            entry.filename(),
            include_tests,
            input.recover_target.parse_mode(ENTRY_PACKAGE_ID),
        );
    }

    let (graph_result, unreachable_packages) =
        build_project_graph(&mut store, &sink, input, include_tests);

    let has_graph_errors = sink.has_errors();

    let cache_disabled = input.disable_cache || is_cache_disabled();
    let cache = load_prelude_and_cache_state(
        &mut store,
        &sink,
        cache_disabled,
        input.scope.project_root(),
    );

    parse_and_declare_test_prelude(&mut store, &sink);

    let cache_root = cache.project_root().map(Path::to_path_buf);
    let PackageGraphResult {
        order,
        files,
        dependencies,
        ..
    } = graph_result;

    let package_output = infer_all_packages(
        &mut store,
        PackageInferenceInput {
            order: order
                .into_iter()
                .map(|package_id| package_id.to_string())
                .collect(),
            files: files
                .into_iter()
                .map(|(package_id, files)| (package_id.to_string(), files))
                .collect(),
            dependencies,
            sink,
            compile_phase: input.compile_phase,
            go_module: input.go_module,
            cache,
            locator: input.locator,
            scope: &input.scope,
            project_kind: input.project_kind,
            recover_target: &input.recover_target,
            cancellation: &input.cancellation,
            stale_packages,
        },
    );

    check_binary_entry_function(input, &store, &package_output.sink);

    let entry_parse_errors = entry.into_errors();
    let dependencies_complete =
        !has_graph_errors && !package_output.has_parse_errors && entry_parse_errors.is_empty();
    let has_pre_check_errors = has_graph_errors || package_output.has_parse_errors;
    let facts = report_obligations_and_split_facts(
        package_output.facts,
        &store,
        &package_output.sink,
        if has_pre_check_errors {
            ObligationReport::Skip
        } else {
            ObligationReport::Report
        },
    );

    InferenceOutput {
        dependencies: dependencies_complete.then_some(package_output.dependencies),
        store,
        facts,
        sink: package_output.sink,
        has_pre_check_errors,
        compiled_packages: package_output.compiled_packages,
        reused_packages: package_output.reused_packages,
        cached_packages: package_output.cached_packages,
        cached_diagnostics: package_output.cached_diagnostics,
        cache_root,
        unreachable_packages,
        entry_parse_errors,
        stale_packages: package_output.stale_packages,
    }
}

fn check_binary_entry_function(input: &AnalyzeInput, store: &Store, sink: &LocalSink) {
    if input.project_kind == ProjectKind::Binary {
        let requires_main = !matches!(input.compile_phase, CompilePhase::Test { .. })
            && !matches!(input.scope, AnalysisScope::Directory);
        entry_function::check_entry_function(store, requires_main, sink);
    }
}

fn failed_entry_output(
    store: Store,
    sink: LocalSink,
    project_kind: ProjectKind,
    script: Option<ScriptUnit>,
    entry: EntryDeclaration,
) -> InferenceOutput {
    let state = TaskState::with_sink(sink, project_kind, script, true);
    let facts = report_obligations_and_split_facts(
        state.facts,
        &store,
        &state.sink,
        ObligationReport::Skip,
    );

    InferenceOutput {
        dependencies: None,
        store,
        facts,
        sink: state.sink,
        has_pre_check_errors: true,
        compiled_packages: Vec::new(),
        reused_packages: Vec::new(),
        cached_packages: FxHashSet::default(),
        cached_diagnostics: Vec::new(),
        cache_root: None,
        unreachable_packages: Vec::new(),
        entry_parse_errors: entry.into_errors(),
        stale_packages: FxHashSet::default(),
    }
}

fn build_project_graph(
    store: &mut Store,
    sink: &LocalSink,
    input: &AnalyzeInput,
    include_tests: bool,
) -> (PackageGraphResult, Vec<UnreachablePackage>) {
    let discovered = if input.scope.has_project_root() {
        input.loader.discover_packages()
    } else {
        DiscoveredPackages::default()
    };

    let roots = compute_roots(input.project_kind, input.compile_phase, &discovered);

    let graph_result = build_package_graph(
        store,
        roots,
        PackageGraphOptions {
            loader: input.loader,
            sink,
            scope: &input.scope,
            project_kind: input.project_kind,
            locator: input.locator,
            include_tests,
        },
    );

    for cycle in &graph_result.cycles {
        let hops: Vec<resolve::CycleHop<'_>> = cycle
            .iter()
            .map(|hop| resolve::CycleHop {
                package: &hop.package,
                span: hop.span,
            })
            .collect();
        sink.push(resolve::import_cycle(&hops));
    }
    let unreachable_packages = find_unreachable_packages(&discovered, &graph_result);
    (graph_result, unreachable_packages)
}
