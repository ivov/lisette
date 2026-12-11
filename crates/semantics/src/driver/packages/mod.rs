use crate::driver::packages::cache_loading::{
    CacheLoad, CacheablePackage, CachedArtifact, SharedCacheKeyInputs, load_cacheable_packages,
    replay_interface_satisfactions, stale_cached_packages,
};
use crate::driver::packages::go_method_hashes::{GoMethodHashes, go_method_hashes};
use std::sync::Arc;

use crate::declare::{Declarer, PackageSource};
use crate::driver::cache::{CacheKey, CacheKeyInputs, hash_of};
use crate::driver::run::{infer_declared_package, install_inferred_files};
use crate::driver::*;
use crate::input::{Cancellation, loader};
use crate::model::facts::Facts;
use crate::settle::constant_values;
use crate::settle::post_inference_bounds::check_post_inference_bounds;
use crate::task::InferredFile;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use syntax::ParseError;
use syntax::ast::Span;
use syntax::package_id::{is_go_import, strip_go_prefix};
use syntax::program::UninferredExports;

mod cache_loading;
mod go_method_hashes;

struct UnparsedPackage {
    files: Vec<ScannedFile>,
    rewrites_root_import: bool,
    pending: PendingPackage,
}

struct ParsedPackage {
    files: Vec<File>,
    errors: Vec<ParseError>,
    pending: PendingPackage,
}

impl UnparsedPackage {
    fn parse(self, recover_target: &RecoverTarget) -> ParsedPackage {
        let Self {
            files: scanned,
            rewrites_root_import,
            pending,
        } = self;

        let package_id = pending.package_id();
        let mode = recover_target.parse_mode(package_id);
        let mut files = Vec::with_capacity(scanned.len());
        let mut errors = Vec::new();
        for scanned_file in scanned {
            let (mut file, file_errors) = scanned_file.parse(package_id, mode);
            if rewrites_root_import {
                file.rewrite_import(syntax::ROOT_IMPORT, ENTRY_PACKAGE_ID);
            }
            files.push(file);
            errors.extend(file_errors);
        }

        ParsedPackage {
            files,
            errors,
            pending,
        }
    }
}

struct CompiledPendingPackage {
    package: CompiledPackage,
    topo_rank: usize,
}

enum PendingPackage {
    Entry { topo_rank: usize },
    Compiled(CompiledPendingPackage),
}

impl PendingPackage {
    fn package_id(&self) -> &str {
        match self {
            Self::Entry { .. } => ENTRY_PACKAGE_ID,
            Self::Compiled(pending) => &pending.package.package_id,
        }
    }

    fn topo_rank(&self) -> usize {
        match self {
            Self::Entry { topo_rank } => *topo_rank,
            Self::Compiled(pending) => pending.topo_rank,
        }
    }
}

struct CacheBuildJob {
    package_id: String,
    interface: PackageInterface,
    file_id_base: u32,
}

struct DeclarationOutput {
    packages: Vec<Arc<Package>>,
    declared: Vec<DeclaredPackage>,
    task: TaskOutput,
}

pub(super) struct PackageInferenceInput<'a> {
    pub(super) order: Vec<String>,
    pub(super) files: FxHashMap<String, Vec<ScannedFile>>,
    pub(super) dependencies: DependencyGraph,
    pub(super) sink: LocalSink,
    pub(super) compile_phase: CompilePhase,
    pub(super) go_module: &'a str,
    pub(super) cache: CacheState<'a>,
    pub(super) locator: &'a TypedefLocator,
    pub(super) scope: &'a AnalysisScope,
    pub(super) project_kind: ProjectKind,
    pub(super) recover_target: &'a RecoverTarget,
    pub(super) cancellation: &'a Cancellation,
    pub(super) stale_packages: &'a FxHashSet<String>,
}

pub(super) struct PackageInferenceOutput {
    pub(super) dependencies: DependencyGraph,
    pub(super) facts: Facts,
    pub(super) cached_packages: FxHashSet<String>,
    pub(super) cached_diagnostics: Vec<LisetteDiagnostic>,
    pub(super) compiled_packages: Vec<CompiledPackage>,
    pub(super) reused_packages: Vec<CompiledPackage>,
    pub(super) sink: LocalSink,
    pub(super) has_parse_errors: bool,
    pub(super) stale_packages: FxHashSet<String>,
}

pub(super) fn infer_all_packages(
    store: &mut Store,
    mut input: PackageInferenceInput,
) -> PackageInferenceOutput {
    let shared_key_inputs = SharedCacheKeyInputs::of(&input);
    let mut state = TaskState::with_sink(
        input.sink,
        input.project_kind,
        input.scope.script_unit(),
        input.compile_phase != CompilePhase::Check,
    );

    let order = input.order;
    let dependencies = &input.dependencies;
    let mut planner = PackagePlanner {
        shared_key_inputs: &shared_key_inputs,
        dependencies,
        scope: input.scope,
        project_kind: input.project_kind,
        recover_target: input.recover_target,
        stale_packages: input.stale_packages,
        project_root: input.cache.project_root(),
        source_hashes: hash_package_sources(store, &input.files),
        package_hashes: FxHashMap::default(),
        candidates: Vec::new(),
        unparsed: Vec::new(),
    };

    for (topo_rank, package_id) in order.into_iter().enumerate() {
        if !is_go_import(&package_id) {
            let files = input.files.remove(&package_id).unwrap_or_default();
            planner.plan_lisette_package(topo_rank, package_id, files);
        } else if !dependencies.is_link_only_package(&package_id) {
            declare_go_package(
                &mut state,
                store,
                &package_id,
                dependencies.import_span(&package_id),
                input.scope.script_unit(),
                &mut GoPackageSources {
                    locator: input.locator,
                    stdlib_cache: input.cache.go_stdlib_mut(),
                },
            );
        }
    }

    let go_cache_package_ids = input.cache.go_package_ids();
    let (cache_load, unparsed) = planner.load_cached_packages(store, input.locator.target());
    replay_interface_satisfactions(&mut state.facts, &cache_load.interface_satisfactions);
    let mut packages = declare_unparsed_packages(
        &mut state,
        store,
        unparsed,
        input.files,
        input.recover_target,
        dependencies,
    );

    packages.cached_packages.extend(cache_load.cached);

    let stamps = packages.stamp_artifacts(
        store,
        dependencies,
        &cache_load.artifacts,
        shared_key_inputs.go_module,
        input.compile_phase,
    );

    packages.reuse_or_rebuild_artifacts(
        &mut state,
        store,
        cache_load.artifacts,
        &stamps,
        input.recover_target,
    );

    Declarer::new(&mut state).move_tests_to_index(store);
    let inferred_package_ids: Vec<String> = packages
        .declared
        .iter()
        .map(|package| package.id.clone())
        .collect();
    infer_packages(&mut state, store, packages.declared, input.cancellation);
    let stale_packages = stale_cached_packages(&state.facts, cache_load.interface_satisfactions);
    evaluate_constants_in_dependency_order(store, &inferred_package_ids, dependencies);

    save_shared_caches(
        store,
        &mut input.cache,
        go_cache_package_ids,
        input.locator.target(),
    );

    PackageInferenceOutput {
        dependencies: input.dependencies,
        facts: state.facts,
        cached_packages: packages.cached_packages,
        cached_diagnostics: cache_load.diagnostics,
        compiled_packages: packages.compiled_packages,
        reused_packages: packages.reused_packages,
        sink: state.sink,
        has_parse_errors: packages.has_parse_errors,
        stale_packages,
    }
}

fn hash_package_sources(
    store: &Store,
    files: &FxHashMap<String, Vec<ScannedFile>>,
) -> FxHashMap<String, PackageSourceHashes> {
    let mut source_hashes: FxHashMap<String, PackageSourceHashes> =
        map_above_threshold(files.len(), files, |(id, files)| {
            (id.clone(), package_source_hashes(scanned_sources(files)))
        });

    let entry_files: Vec<&File> = store
        .get_package(ENTRY_PACKAGE_ID)
        .map(|package| package.files.values().collect())
        .unwrap_or_default();
    if !entry_files.is_empty() {
        let sources = entry_files
            .iter()
            .map(|file| (file.name.as_str(), file.source.as_str()));
        source_hashes.insert(ENTRY_PACKAGE_ID.to_string(), package_source_hashes(sources));
    }
    source_hashes
}

struct PackagePlanner<'a, 'b> {
    shared_key_inputs: &'a SharedCacheKeyInputs<'b>,
    dependencies: &'a DependencyGraph,
    scope: &'a AnalysisScope,
    project_kind: ProjectKind,
    recover_target: &'a RecoverTarget,
    stale_packages: &'a FxHashSet<String>,
    project_root: Option<&'a Path>,
    source_hashes: FxHashMap<String, PackageSourceHashes>,
    package_hashes: FxHashMap<String, u64>,
    candidates: Vec<CacheablePackage>,
    unparsed: Vec<UnparsedPackage>,
}

impl PackagePlanner<'_, '_> {
    fn plan_lisette_package(
        &mut self,
        topo_rank: usize,
        package_id: String,
        files: Vec<ScannedFile>,
    ) {
        let rewrites_root_import = self.scope.has_project_root()
            && self.project_kind == ProjectKind::Library
            && loader::is_external_test_package(&package_id);
        let compiled = self.hash_lisette_package(&package_id, &files);
        let cache_root = self.project_root.filter(|_| {
            !self.recover_target.covers(&package_id) && !self.stale_packages.contains(&package_id)
        });

        match (cache_root, compiled) {
            (Some(_), Some(compiled)) => self.candidates.push(CacheablePackage {
                pending: CompiledPendingPackage {
                    package: compiled,
                    topo_rank,
                },
                files,
                rewrites_root_import,
            }),
            (None, compiled) | (Some(_), compiled @ None) => {
                let pending = match compiled {
                    Some(package) => {
                        PendingPackage::Compiled(CompiledPendingPackage { package, topo_rank })
                    }
                    None => PendingPackage::Entry { topo_rank },
                };

                self.unparsed.push(UnparsedPackage {
                    files,
                    rewrites_root_import,
                    pending,
                });
            }
        }
    }

    fn hash_lisette_package(
        &mut self,
        package_id: &str,
        files: &[ScannedFile],
    ) -> Option<CompiledPackage> {
        let PackageSourceHashes {
            production: production_hash,
            all_files: all_files_hash,
        } = self
            .source_hashes
            .get(package_id)
            .copied()
            .unwrap_or_else(|| package_source_hashes(scanned_sources(files)));

        let dep_hashes = get_dependency_package_hashes(
            self.dependencies.dependencies(package_id),
            &self.package_hashes,
        );
        let production_dep_hashes = get_dependency_package_hashes(
            self.dependencies.production_dependencies(package_id),
            &self.package_hashes,
        );
        let package_hash = compute_package_hash(production_hash, &production_dep_hashes);
        self.package_hashes
            .insert(package_id.to_string(), package_hash);

        let shared_key_inputs = self.shared_key_inputs;
        (package_id != ENTRY_PACKAGE_ID).then(|| CompiledPackage {
            package_id: package_id.to_string(),

            artifact_hash: 0,
            go_method_check_hash: 0,
            key: CacheKey::new(CacheKeyInputs {
                target: shared_key_inputs.target,
                sources: all_files_hash,
                dependencies: dep_hashes,
                third_party_typedef_stamp: shared_key_inputs.third_party_typedef_stamp.clone(),
                is_library: shared_key_inputs.is_library,
            }),
        })
    }

    fn load_cached_packages(
        mut self,
        store: &mut Store,
        target: stdlib::Target,
    ) -> (CacheLoad, Vec<UnparsedPackage>) {
        let mut cache_load = match self.project_root {
            Some(root) => load_cacheable_packages(store, self.candidates, root, target),
            None => {
                debug_assert!(self.candidates.is_empty());
                CacheLoad::default()
            }
        };

        self.unparsed.append(&mut cache_load.missed);
        (cache_load, self.unparsed)
    }
}

struct PackageBatch {
    declared: Vec<DeclaredPackage>,
    compiled_packages: Vec<CompiledPackage>,
    reused_packages: Vec<CompiledPackage>,
    cached_packages: FxHashSet<String>,
    has_parse_errors: bool,
}

struct ArtifactStamps<'a> {
    go_method_hashes: FxHashMap<String, GoMethodHashes>,
    go_module: &'a str,
    emit_build: Option<u64>,
}

impl ArtifactStamps<'_> {
    fn finalize(&self, package: &mut CompiledPackage) {
        let GoMethodHashes { emit, check } = self.go_method_hashes[&package.package_id];
        package.artifact_hash = hash_of((&package.key, self.go_module, emit, self.emit_build));
        package.go_method_check_hash = check;
    }

    fn is_current(&self, artifact: &CachedArtifact) -> bool {
        let check_is_current =
            artifact.go_method_check_hash == artifact.pending.package.go_method_check_hash;
        check_is_current
            && (self.emit_build.is_none()
                || (artifact.outputs_exist
                    && artifact.stamp == Some(artifact.pending.package.artifact_hash)))
    }
}

fn declare_unparsed_packages(
    state: &mut TaskState,
    store: &mut Store,
    unparsed: Vec<UnparsedPackage>,
    uninferred: FxHashMap<String, Vec<ScannedFile>>,
    recover_target: &RecoverTarget,
    dependencies: &DependencyGraph,
) -> PackageBatch {
    let mut to_infer: Vec<PendingPackage> = Vec::new();
    let has_parse_errors =
        parse_and_store_packages(state, store, unparsed, &mut to_infer, recover_target);
    parse_and_store_uninferred_packages(state, store, uninferred, recover_target);

    to_infer.sort_by_key(PendingPackage::topo_rank);
    let mut compiled_packages = Vec::new();
    let predeclared: Vec<PredeclaredPackage> = to_infer
        .into_iter()
        .map(|pending| {
            let package_id = pending.package_id().to_string();
            let package = Declarer::predeclare_package(store, &package_id, PackageSource::Lisette);
            match pending {
                PendingPackage::Entry { .. } => {}
                PendingPackage::Compiled(pending) => compiled_packages.push(pending.package),
            }
            package
        })
        .collect();
    let declared = declare_packages(state, store, predeclared, dependencies);

    Declarer::new(state).finalize_declarations(store);
    PackageBatch {
        declared,
        compiled_packages,
        reused_packages: Vec::new(),
        cached_packages: FxHashSet::default(),
        has_parse_errors,
    }
}

impl PackageBatch {
    fn stamp_artifacts<'a>(
        &mut self,
        store: &Store,
        dependencies: &DependencyGraph,
        artifacts: &[CachedArtifact],
        go_module: &'a str,
        compile_phase: CompilePhase,
    ) -> ArtifactStamps<'a> {
        let keyed_packages: Vec<&str> = self
            .compiled_packages
            .iter()
            .map(|package| package.package_id.as_str())
            .chain(
                artifacts
                    .iter()
                    .map(|artifact| artifact.pending.package.package_id.as_str()),
            )
            .collect();
        let stamps = ArtifactStamps {
            go_method_hashes: go_method_hashes(store, dependencies, &keyed_packages),
            go_module,
            emit_build: compile_phase.emit_build(),
        };
        for package in &mut self.compiled_packages {
            stamps.finalize(package);
        }
        stamps
    }

    fn reuse_or_rebuild_artifacts(
        &mut self,
        state: &mut TaskState,
        store: &mut Store,
        artifacts: Vec<CachedArtifact>,
        stamps: &ArtifactStamps,
        recover_target: &RecoverTarget,
    ) {
        let mut rebuilt_artifacts = false;
        for mut artifact in artifacts {
            stamps.finalize(&mut artifact.pending.package);
            if stamps.is_current(&artifact) {
                Declarer::new(state)
                    .collect_cached_package_tests(store, &artifact.pending.package.package_id);
                self.reused_packages.push(artifact.pending.package);
                continue;
            }
            let package_id = &artifact.pending.package.package_id;
            self.has_parse_errors |= reparse_cached_package(
                state,
                store,
                package_id,
                recover_target,
                artifact.rewrites_root_import,
            );
            self.declared.push(Declarer::new(state).declare_package(
                store,
                package_id,
                PackageSource::Lisette,
            ));
            rebuilt_artifacts = true;
            self.cached_packages.remove(package_id);
            self.compiled_packages.push(artifact.pending.package);
        }
        if rebuilt_artifacts {
            Declarer::new(state).finalize_declarations(store);
        }
    }
}

fn reparse_cached_package(
    state: &TaskState,
    store: &mut Store,
    package_id: &str,
    recover_target: &RecoverTarget,
    rewrites_root_import: bool,
) -> bool {
    let mut has_parse_errors = false;
    let mut files: Vec<_> = store
        .get_package(package_id)
        .expect("cached package must be stored before reparsing")
        .files
        .values()
        .cloned()
        .collect();
    files.sort_by_key(|file| file.id);
    for file in &mut files {
        let parsed = recover_target
            .parse_mode(package_id)
            .parse(&file.source, file.id);
        has_parse_errors |= parsed.status != FileParseStatus::Clean;
        state.sink.extend_parse_errors(parsed.errors);
        file.items = parsed.ast;
        file.parse_status = parsed.status;
        file.file_comment = parsed.file_comment;
        if rewrites_root_import {
            file.rewrite_import(syntax::ROOT_IMPORT, ENTRY_PACKAGE_ID);
        }
    }
    *store
        .edit_package(package_id)
        .expect("cached package must be stored before reparsing")
        .definitions = Default::default();
    for file in files {
        store.store_file(file);
    }
    has_parse_errors
}

fn save_shared_caches(
    store: &Store,
    cache: &mut CacheState,
    go_cache_package_ids: Option<FxHashSet<String>>,
    target: stdlib::Target,
) {
    if !cache.is_disabled() {
        let all_go_packages: Vec<String> = store
            .packages()
            .keys()
            .filter(|id| strip_go_prefix(id).is_some_and(deps::is_stdlib))
            .cloned()
            .collect();
        let needs_save = !all_go_packages.is_empty()
            && go_cache_package_ids
                .as_ref()
                .is_none_or(|ids| all_go_packages.iter().any(|id| !ids.contains(id)));
        if needs_save {
            let previous = cache
                .go_stdlib_mut()
                .and_then(LazyGoStdlibCache::take_loaded);
            go_stdlib::save_go_stdlib_cache(store, &all_go_packages, previous, target);
        }
    }

    if cache.should_save_prelude() {
        prelude_cache::save_prelude_cache(store);
    }
}

fn scanned_sources(files: &[ScannedFile]) -> impl Iterator<Item = (&str, &str)> + Clone {
    files
        .iter()
        .map(|file| (file.name.as_str(), file.source.as_str()))
}

fn parse_and_store_packages(
    state: &TaskState,
    store: &mut Store,
    unparsed: Vec<UnparsedPackage>,
    to_infer: &mut Vec<PendingPackage>,
    recover_target: &RecoverTarget,
) -> bool {
    let file_count: usize = unparsed.iter().map(|package| package.files.len()).sum();
    let parsed: Vec<ParsedPackage> = map_above_threshold(file_count, unparsed, |package| {
        package.parse(recover_target)
    });

    let mut has_parse_errors = false;
    for package in parsed {
        has_parse_errors |= package
            .files
            .iter()
            .any(|file| file.parse_status != FileParseStatus::Clean);
        state.sink.extend_parse_errors(package.errors);
        store.store_package(package.pending.package_id(), package.files);
        to_infer.push(package.pending);
    }
    has_parse_errors
}

fn parse_and_store_uninferred_packages(
    state: &TaskState,
    store: &mut Store,
    packages: FxHashMap<String, Vec<ScannedFile>>,
    recover_target: &RecoverTarget,
) {
    #[expect(clippy::iter_over_hash_type)]
    for (package_id, scanned) in packages {
        if scanned.is_empty() {
            continue;
        }
        let mode = recover_target.parse_mode(&package_id);
        let mut files = Vec::with_capacity(scanned.len());
        let mut all_files_clean = true;
        for scanned_file in scanned {
            let (file, errors) = scanned_file.parse(&package_id, mode);
            all_files_clean &= file.parse_status == FileParseStatus::Clean;
            state.sink.extend_parse_errors(errors);
            files.push(file);
        }
        let exports = if all_files_clean {
            UninferredExports::Known(
                files
                    .iter()
                    .filter(|file| !file.is_test())
                    .flat_map(File::public_declarations)
                    .collect(),
            )
        } else {
            UninferredExports::Unreadable
        };

        store.store_uninferred_package(&package_id, files, exports);
    }
}

fn declare_go_package(
    state: &mut TaskState,
    store: &mut Store,
    package_id: &str,
    user_import: Option<Span>,
    script: Option<ScriptUnit>,
    sources: &mut GoPackageSources,
) {
    let go_pkg = strip_go_prefix(package_id).unwrap_or(package_id);
    if sources.load_cached(store, package_id) {
        return;
    }

    let locator = sources.locator;
    match locator.find_typedef_content(go_pkg) {
        deps::TypedefLocatorResult::Found { content, origin } => {
            Declarer::new(state).parse_and_declare_go_package(
                store,
                package_id,
                GoTypedef {
                    source: content.as_ref(),
                    cache_path: origin.into_cache_path(),
                },
                user_import,
                sources,
            );
        }
        other => {
            report_unless_found(
                &other,
                &GoImportSite {
                    go_pkg,
                    name_span: None,
                    target: locator.target(),
                    script,
                    replace_importer: None,
                    transitive_importer: None,
                },
                &state.sink,
            );
        }
    }
}

fn declare_packages(
    state: &mut TaskState,
    store: &mut Store,
    packages: Vec<PredeclaredPackage>,
    dependencies: &DependencyGraph,
) -> Vec<DeclaredPackage> {
    if packages.len() < PARALLEL_THRESHOLD {
        return packages
            .into_iter()
            .map(|package| Declarer::new(state).declare_predeclared_package(store, package))
            .collect();
    }

    let package_ids: Vec<_> = packages.iter().map(|package| package.id.clone()).collect();
    let mut inputs: FxHashMap<_, _> = packages
        .into_iter()
        .map(|package| (package.id.clone(), package))
        .collect();
    let mut all_declared = Vec::with_capacity(package_ids.len());

    for wave in declaration_waves(&package_ids, dependencies) {
        if wave.len() == 1 {
            let input = inputs
                .remove(&wave[0])
                .expect("declaration input must match its package");
            all_declared.push(Declarer::new(state).declare_predeclared_package(store, input));
            continue;
        }

        let detached: Vec<(Arc<Package>, PredeclaredPackage)> = wave
            .into_iter()
            .map(|package_id| {
                let package = store
                    .take_package(&package_id)
                    .expect("fresh package must be stored before declaration");
                let input = inputs
                    .remove(&package_id)
                    .expect("declaration input must match its package");
                (package, input)
            })
            .collect();

        let chunk_size = detached.len().div_ceil(rayon::current_num_threads()).max(1);
        let store_ref: &Store = store;
        let seed = state.worker_seed();

        let outputs: Vec<DeclarationOutput> = detached
            .into_par_iter()
            .chunks(chunk_size)
            .map(|chunk| {
                let mut worker = seed.spawn();
                let mut view = store_ref.declaration_view();
                let mut declared_packages = Vec::with_capacity(chunk.len());
                let mut declared_inputs = Vec::with_capacity(chunk.len());
                for (package, input) in chunk {
                    let package_id = package.id.clone();
                    view.insert_shared_package(package);
                    declared_inputs.push(
                        Declarer::new(&mut worker).declare_predeclared_package(&mut view, input),
                    );
                    let package = view
                        .take_package(&package_id)
                        .expect("declared package must remain in view");
                    declared_packages.push(package);
                }
                DeclarationOutput {
                    packages: declared_packages,
                    declared: declared_inputs,
                    task: worker.into_output(),
                }
            })
            .collect();

        let mut task_outputs = Vec::with_capacity(outputs.len());
        for output in outputs {
            for package in output.packages {
                store.insert_shared_package(package);
            }
            all_declared.extend(output.declared);
            task_outputs.push(output.task);
        }
        state.absorb_outputs(task_outputs);
    }
    debug_assert!(inputs.is_empty());
    all_declared
}

fn evaluate_constants_in_dependency_order(
    store: &mut Store,
    package_ids: &[String],
    dependencies: &DependencyGraph,
) {
    fn walk_package(
        store: &mut Store,
        package_id: &str,
        batch: &FxHashSet<&str>,
        dependencies: &DependencyGraph,
        evaluated: &mut FxHashSet<String>,
    ) {
        if !evaluated.insert(package_id.to_string()) {
            return;
        }
        let pending: Vec<String> = dependencies
            .dependencies(package_id)
            .filter(|dependency| batch.contains(dependency.as_str()))
            .map(ToString::to_string)
            .collect();
        for dependency in pending {
            walk_package(store, &dependency, batch, dependencies, evaluated);
        }
        constant_values::evaluate_package_constants(store, package_id);
    }

    let batch: FxHashSet<&str> = package_ids.iter().map(String::as_str).collect();
    let mut evaluated = FxHashSet::default();
    for package_id in package_ids {
        walk_package(store, package_id, &batch, dependencies, &mut evaluated);
    }
}

fn infer_packages(
    state: &mut TaskState,
    store: &mut Store,
    packages: Vec<DeclaredPackage>,
    cancellation: &Cancellation,
) {
    let inferred_files = if packages.len() < PARALLEL_THRESHOLD {
        let mut inferred_files = Vec::new();
        for package in packages {
            if cancellation.is_cancelled() {
                break;
            }
            inferred_files.extend(infer_declared_package(state, store, package, cancellation));
        }
        inferred_files
    } else {
        let seed = state.worker_seed();
        let store_ref: &Store = store;

        let outputs: Vec<(TaskOutput, Vec<InferredFile>)> = packages
            .into_par_iter()
            .map(|package| {
                let mut worker = seed.spawn();
                let inferred_files = if cancellation.is_cancelled() {
                    Vec::new()
                } else {
                    infer_declared_package(&mut worker, store_ref, package, cancellation)
                };
                (worker.into_output(), inferred_files)
            })
            .collect();

        let (task_outputs, inferred_files): (Vec<_>, Vec<_>) = outputs.into_iter().unzip();
        state.absorb_outputs(task_outputs);
        inferred_files.into_iter().flatten().collect()
    };

    install_inferred_files(store, inferred_files);

    check_post_inference_bounds(state, store);
}

fn declaration_waves(packages: &[String], dependencies: &DependencyGraph) -> Vec<Vec<String>> {
    let mut wave_of: FxHashMap<&str, usize> = FxHashMap::default();
    let mut waves: Vec<Vec<String>> = Vec::new();
    for package_id in packages {
        let wave = dependencies
            .dependencies(package_id)
            .filter_map(|dep| wave_of.get(dep.as_str()))
            .map(|dep_wave| dep_wave + 1)
            .max()
            .unwrap_or(0);
        wave_of.insert(package_id, wave);
        if waves.len() == wave {
            waves.push(Vec::new());
        }
        waves[wave].push(package_id.clone());
    }
    waves
}
