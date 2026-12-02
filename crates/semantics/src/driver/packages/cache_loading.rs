use crate::driver::cache::{DiagnosticMode, all_go_outputs_exist};
use crate::driver::packages::{
    CacheBuildJob, CompiledPendingPackage, PendingPackage, UnparsedPackage,
};
use crate::driver::*;
use crate::input::path::DisplayPathBase;
use rayon::prelude::*;

pub(super) struct CacheCandidate {
    pub(super) pending: CompiledPendingPackage,
    pub(super) files: Vec<ScannedFile>,
    pub(super) rewrite_root_import: bool,
}

pub(super) struct CacheKeyContext<'a> {
    pub(super) target: stdlib::Target,
    pub(super) third_party_typedefs: String,
    pub(super) diagnostic_mode: DiagnosticMode,
    pub(super) go_module: &'a str,
}

impl<'a> CacheKeyContext<'a> {
    /// No `..`: a new input is a compile error until the cache key covers it.
    pub(super) fn of(input: &PackageInferenceInput<'a>) -> Self {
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

pub(super) struct CachedArtifact {
    pub(super) pending: CompiledPendingPackage,
    pub(super) stamp: Option<u64>,
    pub(super) go_method_context: u64,
    pub(super) outputs_exist: bool,
    pub(super) rewrite_root_import: bool,
}

#[derive(Default)]
pub(super) struct CacheLoad {
    pub(super) cached: FxHashSet<String>,
    pub(super) diagnostics: Vec<LisetteDiagnostic>,
    pub(super) missed: Vec<UnparsedPackage>,
    pub(super) artifacts: Vec<CachedArtifact>,
}

/// Merges cache hits into the store and returns the misses, still unparsed.
pub(super) fn load_cache_candidates(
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
