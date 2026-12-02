use crate::driver::packages::cache_loading::{
    CacheLoad, CacheablePackage, SharedCacheKeyInputs, load_cacheable_packages,
};
use crate::driver::packages::go_method_hashes::go_method_hashes;
use std::sync::Arc;

use crate::declare::{Declarer, PackageSource};
use crate::driver::cache::{CacheKey, CacheKeyInputs, GoMethodHashes, compute_emit_artifact_hash};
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
use syntax::program::{UninferredExports, is_go_import, strip_go_prefix};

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

    let mut package_hashes: FxHashMap<String, u64> = FxHashMap::default();
    let mut cached_packages: FxHashSet<String> = FxHashSet::default();
    let order = input.order;
    let dependencies = &input.dependencies;

    let mut to_infer: Vec<PendingPackage> = Vec::new();
    let mut candidates: Vec<CacheablePackage> = Vec::new();
    let mut unparsed: Vec<UnparsedPackage> = Vec::new();

    let mut source_hashes: FxHashMap<String, PackageSourceHashes> =
        if input.files.len() < PARALLEL_THRESHOLD {
            input
                .files
                .iter()
                .map(|(id, files)| (id.clone(), package_source_hashes(scanned_sources(files))))
                .collect()
        } else {
            input
                .files
                .par_iter()
                .map(|(id, files)| (id.clone(), package_source_hashes(scanned_sources(files))))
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
        source_hashes.insert(ENTRY_PACKAGE_ID.to_string(), package_source_hashes(sources));
    }

    for (topo_rank, package_id) in order.into_iter().enumerate() {
        if is_go_import(&package_id) {
            if dependencies.is_link_only_package(&package_id) {
                continue;
            }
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
            continue;
        }

        let files = input.files.remove(&package_id).unwrap_or_default();
        let rewrites_root_import = input.scope.has_project_root()
            && input.project_kind == ProjectKind::Library
            && loader::is_external_test_package(&package_id);
        let PackageSourceHashes {
            production: production_hash,
            all_files: all_files_hash,
        } = source_hashes
            .get(&package_id)
            .copied()
            .unwrap_or_else(|| package_source_hashes(scanned_sources(&files)));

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
            go_method_check_hash: 0,
            key: CacheKey::new(CacheKeyInputs {
                target: shared_key_inputs.target,
                sources: all_files_hash,
                dependencies: dep_hashes,
                third_party_typedef_stamp: shared_key_inputs.third_party_typedef_stamp.clone(),
                diagnostic_mode: shared_key_inputs.diagnostic_mode,
            }),
        });

        let cache_root = input
            .cache
            .project_root()
            .filter(|_| !input.recover_target.covers(&package_id));

        match (cache_root, compiled) {
            (Some(_), Some(compiled)) => candidates.push(CacheablePackage {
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
                unparsed.push(UnparsedPackage {
                    files,
                    rewrites_root_import,
                    pending,
                });
            }
        }
    }

    let go_cache_package_ids = input.cache.go_package_ids();

    let cache_load = match input.cache.project_root() {
        Some(root) => load_cacheable_packages(store, candidates, root, input.locator.target()),
        None => {
            debug_assert!(candidates.is_empty());
            CacheLoad::default()
        }
    };
    cached_packages.extend(cache_load.cached);
    unparsed.extend(cache_load.missed);

    let mut has_parse_errors = parse_and_store_packages(
        &mut state,
        store,
        unparsed,
        &mut to_infer,
        input.recover_target,
    );
    let uninferred = input.files;
    parse_and_store_uninferred_packages(&mut state, store, uninferred, input.recover_target);

    to_infer.sort_by_key(PendingPackage::topo_rank);
    let mut compiled_packages = Vec::new();
    let predeclared: Vec<PredeclaredPackage> = to_infer
        .into_iter()
        .map(|pending| {
            let package_id = pending.package_id().to_string();
            let package = Declarer::new(&mut state).predeclare_package(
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
    let mut declared = declare_packages(&mut state, store, predeclared, dependencies);

    Declarer::new(&mut state).finalize_declarations(store);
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
    let go_method_hashes_by_package = go_method_hashes(store, dependencies, &keyed_packages);
    let finalize_hash = |package: &mut CompiledPackage| {
        let GoMethodHashes { emit, check } = go_method_hashes_by_package[&package.package_id];
        package.artifact_hash =
            compute_emit_artifact_hash(package.artifact_hash, shared_key_inputs.go_module, emit);
        package.go_method_check_hash = check;
    };
    for package in &mut compiled_packages {
        finalize_hash(package);
    }

    let mut rebuilt_artifacts = false;
    for mut artifact in cache_load.artifacts {
        finalize_hash(&mut artifact.pending.package);
        let check_is_current =
            artifact.go_method_check_hash == artifact.pending.package.go_method_check_hash;
        if check_is_current
            && (!input.compile_phase.emits()
                || (artifact.outputs_exist
                    && artifact.stamp == Some(artifact.pending.package.artifact_hash)))
        {
            Declarer::new(&mut state)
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
            state.sink.extend_parse_errors(parsed.errors);
            file.items = parsed.ast;
            file.parse_status = parsed.status;
            file.file_comment = parsed.file_comment;
            if artifact.rewrites_root_import {
                file.rewrite_import(loader::ROOT_IMPORT, ENTRY_PACKAGE_ID);
            }
        }
        *store.edit_package(package_id).unwrap().definitions = Default::default();
        for file in files {
            store.store_file(file);
        }
        let predeclared =
            Declarer::new(&mut state).predeclare_package(store, package_id, PackageSource::Lisette);
        declared.push(Declarer::new(&mut state).declare_predeclared_package(store, predeclared));
        rebuilt_artifacts = true;
        cached_packages.remove(package_id);
        compiled_packages.push(artifact.pending.package);
    }
    if rebuilt_artifacts {
        Declarer::new(&mut state).finalize_declarations(store);
    }

    Declarer::new(&mut state).move_tests_to_index(store);
    let inferred_package_ids: Vec<String> =
        declared.iter().map(|package| package.id.clone()).collect();
    infer_packages(&mut state, store, declared, input.cancellation);
    evaluate_constants_in_dependency_order(store, &inferred_package_ids, dependencies);

    if !input.cache.is_disabled() {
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
        facts: state.facts,
        cached_packages,
        cached_diagnostics: cache_load.diagnostics,
        compiled_packages,
        sink: state.sink,
        has_parse_errors,
    }
}

fn scanned_sources(files: &[ScannedFile]) -> impl Iterator<Item = (&str, &str)> + Clone {
    files
        .iter()
        .map(|file| (file.name.as_str(), file.source.as_str()))
}

fn parse_and_store_packages(
    state: &mut TaskState,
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
        state.sink.extend_parse_errors(package.errors);
        store.store_package(package.pending.package_id(), package.files);
        to_infer.push(package.pending);
    }
    has_parse_errors
}

fn parse_and_store_uninferred_packages(
    state: &mut TaskState,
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
