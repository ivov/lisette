use std::sync::Arc;

use crate::declare::{Declarer, PackageSource};
use crate::driver::cache::all_go_outputs_exist;
use crate::driver::cache::{
    CacheKey, CacheKeyInputs, DiagnosticMode, chain_go_method_contexts, compute_emit_artifact_hash,
    global_emit_context, go_method_check_context,
};
use crate::driver::run::{finalize_registration, infer_registered_package, install_inferred_files};
use crate::driver::*;
use crate::input::path::DisplayPathBase;
use crate::input::{Cancellation, loader};
use crate::model::facts::Facts;
use crate::settle::constant_values;
use crate::settle::post_inference_bounds::check_post_inference_bounds;
use crate::task::InferredFile;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use syntax::ParseError;
use syntax::ast::Span;
use syntax::program::{
    GoMethodPolicy, PRELUDE_PACKAGE_ID, PackageId, UninferredExports, is_go_import, strip_go_prefix,
};

struct CacheCandidate {
    pending: CompiledPendingPackage,
    files: Vec<ScannedFile>,
    rewrite_root_import: bool,
}

struct UnparsedPackage {
    files: Vec<ScannedFile>,
    rewrite_root_import: bool,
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
            rewrite_root_import,
            pending,
        } = self;

        let package_id = pending.package_id();
        let mode = recover_target.parse_mode(package_id);
        let mut files = Vec::with_capacity(scanned.len());
        let mut errors = Vec::new();
        for scanned_file in scanned {
            let (mut file, file_errors) = scanned_file.parse(package_id, mode);
            if rewrite_root_import {
                file.rewrite_import(loader::ROOT_IMPORT, ENTRY_PACKAGE_ID);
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

struct RegistrationOutput {
    packages: Vec<Arc<Package>>,
    registered: Vec<RegisteredPackage>,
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
}

struct CacheKeyContext<'a> {
    target: stdlib::Target,
    third_party_typedefs: String,
    diagnostic_mode: DiagnosticMode,
    go_module: &'a str,
}

impl<'a> CacheKeyContext<'a> {
    /// No `..`: a new input is a compile error until the cache key covers it.
    fn of(input: &PackageInferenceInput<'a>) -> Self {
        let PackageInferenceInput {
            order: _,
            files: _,
            dependencies: _,
            sink: _,
            compile_phase,
            go_module,
            cache: _,
            locator,
            scope: _,
            project_kind,
            recover_target: _,
            cancellation: _,
        } = input;
        Self {
            target: locator.target(),
            third_party_typedefs: locator.third_party_stamp(),
            diagnostic_mode: DiagnosticMode::new(*compile_phase, *project_kind),
            go_module: *go_module,
        }
    }
}

pub(super) struct PackageInferenceOutput {
    pub(super) dependencies: DependencyGraph,
    pub(super) facts: Facts,
    pub(super) cached_packages: FxHashSet<String>,
    pub(super) cached_diagnostics: Vec<LisetteDiagnostic>,
    pub(super) compiled_packages: Vec<CompiledPackage>,
    pub(super) sink: LocalSink,
    pub(super) has_parse_errors: bool,
}

/// Classifies every topo-ordered package as a `go:` import, a cache candidate,
/// or pending registration, then registers and infers whatever was not
/// served from cache.
pub(super) fn infer_all_packages(
    store: &mut Store,
    mut input: PackageInferenceInput,
) -> PackageInferenceOutput {
    let key_context = CacheKeyContext::of(&input);
    let mut checker = TaskState::with_sink(
        input.sink,
        input.project_kind,
        input.scope.script_unit(),
        input.compile_phase != CompilePhase::Check,
    );

    let mut package_hashes: FxHashMap<String, u64> = FxHashMap::default();
    let mut cached_packages: FxHashSet<String> = FxHashSet::default();
    let order = input.order;
    let dependencies = &input.dependencies;

    let mut to_infer: Vec<PendingPackage> = Vec::new();
    let mut candidates: Vec<CacheCandidate> = Vec::new();
    let mut unparsed: Vec<UnparsedPackage> = Vec::new();

    let mut source_hashes: FxHashMap<String, (u64, u64)> = if input.files.len() < PARALLEL_THRESHOLD
    {
        input
            .files
            .iter()
            .map(|(id, files)| (id.clone(), hash_package_source_pair(scanned_sources(files))))
            .collect()
    } else {
        input
            .files
            .par_iter()
            .map(|(id, files)| (id.clone(), hash_package_source_pair(scanned_sources(files))))
            .collect()
    };

    let entry_files: Vec<&File> = store
        .get_package(ENTRY_PACKAGE_ID)
        .map(|package| package.files.values().collect())
        .unwrap_or_default();
    if !entry_files.is_empty() {
        let sources = entry_files
            .iter()
            .map(|file| (file.name.as_str(), file.source.as_str()));
        source_hashes.insert(
            ENTRY_PACKAGE_ID.to_string(),
            hash_package_source_pair(sources),
        );
    }

    for (topo_rank, package_id) in order.into_iter().enumerate() {
        if is_go_import(&package_id) {
            if dependencies.is_link_only_package(&package_id) {
                continue;
            }
            register_go_package(
                &mut checker,
                store,
                &package_id,
                dependencies.import_span(&package_id),
                input.scope.script_unit(),
                &mut GoPackageSources {
                    locator: input.locator,
                    stdlib_cache: input.cache.go_stdlib_mut(),
                },
            );
            continue;
        }

        let files = input.files.remove(&package_id).unwrap_or_default();
        let rewrite_root_import = input.scope.has_project_root()
            && input.project_kind == ProjectKind::Library
            && loader::is_external_test_package(&package_id);
        // Production-only hash drives dependents/emit; all-files hash drives own validity.
        let (production_hash, full_hash) = source_hashes
            .get(&package_id)
            .copied()
            .unwrap_or_else(|| hash_package_source_pair(scanned_sources(&files)));

        let dep_hashes =
            get_dependency_package_hashes(dependencies.dependencies(&package_id), &package_hashes);
        let production_dep_hashes = get_dependency_package_hashes(
            dependencies.production_dependencies(&package_id),
            &package_hashes,
        );
        let package_hash = compute_package_hash(production_hash, &production_dep_hashes);
        package_hashes.insert(package_id.clone(), package_hash);

        let is_entry = package_id == ENTRY_PACKAGE_ID;

        let compiled = (!is_entry).then(|| CompiledPackage {
            package_id: package_id.clone(),

            artifact_hash: production_hash,
            go_method_context: 0,
            key: CacheKey::new(CacheKeyInputs {
                target: key_context.target,
                sources: full_hash,
                dependencies: dep_hashes,
                third_party_typedefs: key_context.third_party_typedefs.clone(),
                diagnostic_mode: key_context.diagnostic_mode,
            }),
        });

        let cache_root = input
            .cache
            .package_root()
            .filter(|_| !input.recover_target.covers(&package_id));

        match (cache_root, compiled) {
            (Some(_), Some(compiled)) => candidates.push(CacheCandidate {
                pending: CompiledPendingPackage {
                    package: compiled,
                    topo_rank,
                },
                files,
                rewrite_root_import,
            }),
            (None, compiled) | (Some(_), compiled @ None) => {
                let pending = match compiled {
                    Some(package) => {
                        PendingPackage::Compiled(CompiledPendingPackage { package, topo_rank })
                    }
                    None => PendingPackage::Entry { topo_rank },
                };
                unparsed.push(UnparsedPackage {
                    files,
                    rewrite_root_import,
                    pending,
                });
            }
        }
    }

    let go_cache_package_ids = input.cache.go_package_ids();

    let cache_load = match input.cache.package_root() {
        Some(root) => load_cache_candidates(store, candidates, root, input.locator.target()),
        None => {
            debug_assert!(candidates.is_empty());
            CacheLoad::default()
        }
    };
    cached_packages.extend(cache_load.cached);
    unparsed.extend(cache_load.missed);

    let mut has_parse_errors = parse_and_store_packages(
        &mut checker,
        store,
        unparsed,
        &mut to_infer,
        input.recover_target,
    );
    let uninferred = input.files;
    store_uninferred_packages(&mut checker, store, uninferred, input.recover_target);

    to_infer.sort_by_key(PendingPackage::topo_rank);
    let mut compiled_packages = Vec::new();
    let predeclared: Vec<PredeclaredPackage> = to_infer
        .into_iter()
        .map(|pending| {
            let package_id = pending.package_id().to_string();
            let package = Declarer::new(&mut checker).predeclare_package(
                store,
                &package_id,
                PackageSource::Lisette,
            );
            match pending {
                PendingPackage::Entry { .. } => {}
                PendingPackage::Compiled(pending) => compiled_packages.push(pending.package),
            }
            package
        })
        .collect();
    let mut registered = register_packages(&mut checker, store, predeclared, dependencies);

    finalize_registration(&mut checker, store);
    let keyed_packages: Vec<&str> = compiled_packages
        .iter()
        .map(|package| package.package_id.as_str())
        .chain(
            cache_load
                .artifacts
                .iter()
                .map(|artifact| artifact.pending.package.package_id.as_str()),
        )
        .collect();
    let emit_contexts = go_method_contexts(store, dependencies, &keyed_packages);
    let finalize_hash = |package: &mut CompiledPackage| {
        let (emit_context, check_context) = emit_contexts[&package.package_id];
        package.artifact_hash =
            compute_emit_artifact_hash(package.artifact_hash, key_context.go_module, emit_context);
        package.go_method_context = check_context;
    };
    for package in &mut compiled_packages {
        finalize_hash(package);
    }

    let mut rebuilt_artifacts = false;
    for mut artifact in cache_load.artifacts {
        finalize_hash(&mut artifact.pending.package);
        let check_is_current =
            artifact.go_method_context == artifact.pending.package.go_method_context;
        if check_is_current
            && (!input.compile_phase.emits()
                || (artifact.outputs_exist
                    && artifact.stamp == Some(artifact.pending.package.artifact_hash)))
        {
            Declarer::new(&mut checker)
                .collect_cached_package_tests(store, &artifact.pending.package.package_id);
            continue;
        }
        let package_id = &artifact.pending.package.package_id;
        let mut files: Vec<_> = store
            .get_package(package_id)
            .unwrap()
            .files
            .values()
            .cloned()
            .collect();
        files.sort_by_key(|file| file.id);
        for file in &mut files {
            let parsed = input
                .recover_target
                .parse_mode(package_id)
                .parse(&file.source, file.id);
            has_parse_errors |= parsed.status != FileParseStatus::Clean;
            checker.sink.extend_parse_errors(parsed.errors);
            file.items = parsed.ast;
            file.parse_status = parsed.status;
            file.file_comment = parsed.file_comment;
            if artifact.rewrite_root_import {
                file.rewrite_import(loader::ROOT_IMPORT, ENTRY_PACKAGE_ID);
            }
        }
        *store.edit_package(package_id).unwrap().definitions = Default::default();
        for file in files {
            store.store_file(file);
        }
        let predeclared = Declarer::new(&mut checker).predeclare_package(
            store,
            package_id,
            PackageSource::Lisette,
        );
        registered
            .push(Declarer::new(&mut checker).register_predeclared_package(store, predeclared));
        rebuilt_artifacts = true;
        cached_packages.remove(package_id);
        compiled_packages.push(artifact.pending.package);
    }
    if rebuilt_artifacts {
        finalize_registration(&mut checker, store);
    }

    Declarer::new(&mut checker).finalize_tests(store);
    let inferred_package_ids: Vec<String> = registered
        .iter()
        .map(|package| package.id.clone())
        .collect();
    infer_packages(&mut checker, store, registered, input.cancellation);
    evaluate_constants_in_dependency_order(store, &inferred_package_ids, dependencies);

    if !input.cache.is_disabled() {
        let all_go_packages: Vec<String> = store
            .packages()
            .keys()
            .filter(|id| strip_go_prefix(id).is_some_and(deps::is_stdlib))
            .cloned()
            .collect();
        // A non-empty list implies the lazy cache load was attempted.
        let needs_save = !all_go_packages.is_empty()
            && go_cache_package_ids
                .as_ref()
                .is_none_or(|ids| all_go_packages.iter().any(|id| !ids.contains(id)));
        if needs_save {
            let previous = input
                .cache
                .go_stdlib_mut()
                .and_then(LazyGoStdlibCache::take_loaded);
            go_stdlib::save_go_stdlib_cache(
                store,
                &all_go_packages,
                previous,
                input.locator.target(),
            );
        }
    }

    if input.cache.should_save_prelude() {
        prelude_cache::save_prelude_cache(store);
    }

    PackageInferenceOutput {
        dependencies: input.dependencies,
        facts: checker.facts,
        cached_packages,
        cached_diagnostics: cache_load.diagnostics,
        compiled_packages,
        sink: checker.sink,
        has_parse_errors,
    }
}

fn scanned_sources(files: &[ScannedFile]) -> impl Iterator<Item = (&str, &str)> + Clone {
    files
        .iter()
        .map(|file| (file.name.as_str(), file.source.as_str()))
}

/// Parses everything the cache did not serve, in one batch.
fn parse_and_store_packages(
    checker: &mut TaskState,
    store: &mut Store,
    unparsed: Vec<UnparsedPackage>,
    to_infer: &mut Vec<PendingPackage>,
    recover_target: &RecoverTarget,
) -> bool {
    let file_count: usize = unparsed.iter().map(|package| package.files.len()).sum();
    let parsed: Vec<ParsedPackage> = if file_count < PARALLEL_THRESHOLD {
        unparsed
            .into_iter()
            .map(|package| package.parse(recover_target))
            .collect()
    } else {
        unparsed
            .into_par_iter()
            .map(|package| package.parse(recover_target))
            .collect()
    };

    let mut has_parse_errors = false;
    for package in parsed {
        has_parse_errors |= package
            .files
            .iter()
            .any(|file| file.parse_status != FileParseStatus::Clean);
        checker.sink.extend_parse_errors(package.errors);
        store.store_package(package.pending.package_id(), package.files);
        to_infer.push(package.pending);
    }
    has_parse_errors
}

fn store_uninferred_packages(
    checker: &mut TaskState,
    store: &mut Store,
    packages: FxHashMap<String, Vec<ScannedFile>>,
    recover_target: &RecoverTarget,
) {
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
            checker.sink.extend_parse_errors(errors);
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

/// Registers one `go:` package, reusing the stdlib cache when it covers the package.
fn register_go_package(
    checker: &mut TaskState,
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
            Declarer::new(checker).parse_and_register_go_package(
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
            emit_for_locator_result(
                &other,
                &GoImportSite {
                    go_pkg,
                    name_span: None,
                    target: locator.target(),
                    script,
                    replace_importer: None,
                    transitive_importer: None,
                },
                &checker.sink,
            );
        }
    }
}

struct CachedArtifact {
    pending: CompiledPendingPackage,
    stamp: Option<u64>,
    go_method_context: u64,
    outputs_exist: bool,
    rewrite_root_import: bool,
}

#[derive(Default)]
struct CacheLoad {
    cached: FxHashSet<String>,
    diagnostics: Vec<LisetteDiagnostic>,
    missed: Vec<UnparsedPackage>,
    artifacts: Vec<CachedArtifact>,
}

/// Merges cache hits into the store and returns the misses, still unparsed.
fn load_cache_candidates(
    store: &mut Store,
    candidates: Vec<CacheCandidate>,
    project_root: &Path,
    target: stdlib::Target,
) -> CacheLoad {
    let load = |c: &CacheCandidate| {
        let compiled = &c.pending.package;
        try_load_cache(compiled, project_root, target)
    };
    let loaded: Vec<Option<PackageInterface>> = if candidates.len() < PARALLEL_THRESHOLD {
        candidates.iter().map(load).collect()
    } else {
        candidates.par_iter().map(load).collect()
    };

    let mut result = CacheLoad::default();
    let mut build_jobs: Vec<CacheBuildJob> = Vec::new();
    for (candidate, interface) in candidates.into_iter().zip(loaded) {
        let Some(mut interface) = interface else {
            result.missed.push(UnparsedPackage {
                files: candidate.files,
                rewrite_root_import: candidate.rewrite_root_import,
                pending: PendingPackage::Compiled(candidate.pending),
            });
            continue;
        };
        let file_id_base = store.reserve_file_ids(interface.files.len() as u32);
        result
            .diagnostics
            .extend(interface.take_diagnostics(file_id_base));
        let package_id = candidate.pending.package.package_id.clone();
        result.artifacts.push(CachedArtifact {
            stamp: interface.emit_stamp,
            go_method_context: interface.go_method_context,
            outputs_exist: all_go_outputs_exist(
                &candidate.pending.package.package_id,
                &interface.files,
                project_root,
            ),
            rewrite_root_import: candidate.rewrite_root_import,
            pending: candidate.pending,
        });
        build_jobs.push(CacheBuildJob {
            package_id,
            interface,
            file_id_base,
        });
    }

    let src_base = DisplayPathBase::new(&project_root.join("src"));
    let root_base = DisplayPathBase::new(project_root);
    let build = |job: CacheBuildJob| {
        build_cached_package(
            job.package_id,
            job.file_id_base,
            job.interface,
            &src_base,
            &root_base,
        )
    };
    let built: Vec<Package> = if build_jobs.len() < PARALLEL_THRESHOLD {
        build_jobs.into_iter().map(build).collect()
    } else {
        build_jobs.into_par_iter().map(build).collect()
    };

    for package in built {
        let package_id = package.id.clone();
        store.insert_prebuilt_package(package);
        result.cached.insert(package_id);
    }

    result
}

fn register_packages(
    checker: &mut TaskState,
    store: &mut Store,
    packages: Vec<PredeclaredPackage>,
    dependencies: &DependencyGraph,
) -> Vec<RegisteredPackage> {
    if packages.len() < PARALLEL_THRESHOLD {
        return packages
            .into_iter()
            .map(|package| Declarer::new(checker).register_predeclared_package(store, package))
            .collect();
    }

    let package_ids: Vec<_> = packages.iter().map(|package| package.id.clone()).collect();
    let mut inputs: FxHashMap<_, _> = packages
        .into_iter()
        .map(|package| (package.id.clone(), package))
        .collect();
    let mut all_registered = Vec::with_capacity(package_ids.len());

    // Same-wave packages never read each other, so each worker mutates only its
    // own detached package and reads the rest through a snapshot.
    for wave in registration_waves(&package_ids, dependencies) {
        if wave.len() == 1 {
            let input = inputs
                .remove(&wave[0])
                .expect("registration input must match its package");
            all_registered.push(Declarer::new(checker).register_predeclared_package(store, input));
            continue;
        }

        let detached: Vec<(Arc<Package>, PredeclaredPackage)> = wave
            .into_iter()
            .map(|package_id| {
                let package = store
                    .take_package(&package_id)
                    .expect("fresh package must be stored before registration");
                let input = inputs
                    .remove(&package_id)
                    .expect("registration input must match its package");
                (package, input)
            })
            .collect();

        let chunk_size = detached.len().div_ceil(rayon::current_num_threads()).max(1);
        let store_ref: &Store = store;
        let seed = checker.worker_seed();

        let outputs: Vec<RegistrationOutput> = detached
            .into_par_iter()
            .chunks(chunk_size)
            .map(|chunk| {
                let mut worker = seed.spawn();
                let mut view = store_ref.registration_view();
                let mut registered_packages = Vec::with_capacity(chunk.len());
                let mut registered_inputs = Vec::with_capacity(chunk.len());
                for (package, input) in chunk {
                    let package_id = package.id.clone();
                    view.insert_shared_package(package);
                    registered_inputs.push(
                        Declarer::new(&mut worker).register_predeclared_package(&mut view, input),
                    );
                    let package = view
                        .take_package(&package_id)
                        .expect("registered package must remain in view");
                    registered_packages.push(package);
                }
                RegistrationOutput {
                    packages: registered_packages,
                    registered: registered_inputs,
                    task: worker.into_output(),
                }
            })
            .collect();

        let mut task_outputs = Vec::with_capacity(outputs.len());
        for output in outputs {
            for package in output.packages {
                store.insert_shared_package(package);
            }
            all_registered.extend(output.registered);
            task_outputs.push(output.task);
        }
        checker.absorb_outputs(task_outputs);
    }
    debug_assert!(inputs.is_empty());
    all_registered
}

fn evaluate_constants_in_dependency_order(
    store: &mut Store,
    package_ids: &[String],
    dependencies: &DependencyGraph,
) {
    fn visit(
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
            visit(store, &dependency, batch, dependencies, evaluated);
        }
        constant_values::evaluate_package_constants(store, package_id);
    }

    let batch: FxHashSet<&str> = package_ids.iter().map(String::as_str).collect();
    let mut evaluated = FxHashSet::default();
    for package_id in package_ids {
        visit(store, package_id, &batch, dependencies, &mut evaluated);
    }
}

fn infer_packages(
    checker: &mut TaskState,
    store: &mut Store,
    packages: Vec<RegisteredPackage>,
    cancellation: &Cancellation,
) {
    let inferred_files = if packages.len() < PARALLEL_THRESHOLD {
        let mut inferred_files = Vec::new();
        for package in packages {
            if cancellation.is_cancelled() {
                break;
            }
            inferred_files.extend(infer_registered_package(
                checker,
                store,
                package,
                cancellation,
            ));
        }
        inferred_files
    } else {
        let seed = checker.worker_seed();
        let store_ref: &Store = store;

        let outputs: Vec<(TaskOutput, Vec<InferredFile>)> = packages
            .into_par_iter()
            .map(|package| {
                let mut worker = seed.spawn();
                let inferred_files = if cancellation.is_cancelled() {
                    Vec::new()
                } else {
                    infer_registered_package(&mut worker, store_ref, package, cancellation)
                };
                (worker.into_output(), inferred_files)
            })
            .collect();

        let (task_outputs, inferred_files): (Vec<_>, Vec<_>) = outputs.into_iter().unzip();
        checker.absorb_outputs(task_outputs);
        inferred_files.into_iter().flatten().collect()
    };

    install_inferred_files(store, inferred_files);

    check_post_inference_bounds(checker, store);
}

fn go_method_contexts(
    store: &Store,
    dependencies: &DependencyGraph,
    package_ids: &[&str],
) -> FxHashMap<String, (u64, u64)> {
    let mut reachable: FxHashSet<&str> = FxHashSet::default();
    let mut pending: Vec<&str> = package_ids.to_vec();
    pending.push(PRELUDE_PACKAGE_ID);
    while let Some(id) = pending.pop() {
        if reachable.insert(id) {
            pending.extend(dependencies.dependencies(id).map(PackageId::as_str));
        }
    }
    let policy = store.go_method_policy();
    let own = reachable
        .into_par_iter()
        .map(|package_id| {
            let own = policy_contexts(
                &policy.for_definitions(
                    store
                        .get_package(package_id)
                        .into_iter()
                        .flat_map(|package| package.definitions.iter()),
                ),
            );
            (package_id, own)
        })
        .collect();
    let mut chained = ChainedGoMethodContexts {
        dependencies,
        own,
        contexts: FxHashMap::default(),
    };
    let mut contexts = FxHashMap::default();
    for package_id in package_ids {
        let Some(context) = chained.context(package_id) else {
            return reachable_go_method_contexts(store, dependencies, package_ids);
        };
        contexts.insert(package_id.to_string(), context);
    }
    contexts
}

struct ChainedGoMethodContexts<'a> {
    dependencies: &'a DependencyGraph,
    own: FxHashMap<&'a str, (u64, u64)>,
    contexts: FxHashMap<String, Option<(u64, u64)>>,
}

impl ChainedGoMethodContexts<'_> {
    fn context(&mut self, package_id: &str) -> Option<(u64, u64)> {
        if let Some(context) = self.contexts.get(package_id) {
            return *context;
        }
        self.contexts.insert(package_id.to_string(), None);
        let dependencies = self.dependencies;
        let mut imported: Vec<&str> = dependencies
            .dependencies(package_id)
            .map(PackageId::as_str)
            .collect();
        if package_id != PRELUDE_PACKAGE_ID {
            imported.push(PRELUDE_PACKAGE_ID);
        }
        imported.sort_unstable();
        imported.dedup();
        let mut imported_contexts = Vec::with_capacity(imported.len());
        for imported_id in imported {
            imported_contexts.push(self.context(imported_id)?);
        }
        let own = self.own[package_id];
        let context = chain_go_method_contexts(own, imported_contexts.into_iter());
        self.contexts.insert(package_id.to_string(), Some(context));
        Some(context)
    }
}

fn reachable_go_method_contexts(
    store: &Store,
    dependencies: &DependencyGraph,
    package_ids: &[&str],
) -> FxHashMap<String, (u64, u64)> {
    let policy = store.go_method_policy();
    package_ids
        .iter()
        .map(|package_id| {
            let mut reachable = FxHashSet::default();
            let mut pending = vec![package_id.to_string(), PRELUDE_PACKAGE_ID.to_string()];
            while let Some(id) = pending.pop() {
                if reachable.insert(id.clone()) {
                    pending.extend(dependencies.dependencies(&id).map(ToString::to_string));
                }
            }
            let relevant = policy.for_definitions(
                store
                    .packages()
                    .iter()
                    .filter(|(id, _)| reachable.contains(*id))
                    .flat_map(|(_, package)| package.definitions.iter()),
            );
            (package_id.to_string(), policy_contexts(&relevant))
        })
        .collect()
}

fn policy_contexts(policy: &GoMethodPolicy) -> (u64, u64) {
    (global_emit_context(policy), go_method_check_context(policy))
}

/// Groups topologically ordered packages into dependency waves, so a wave only
/// reads packages registered in earlier waves.
fn registration_waves(packages: &[String], dependencies: &DependencyGraph) -> Vec<Vec<String>> {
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
