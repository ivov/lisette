use crate::driver::cache::{CachedInterfaceSatisfactions, all_go_outputs_exist, read_emit_stamps};
use crate::driver::packages::{
    CacheBuildJob, CompiledPendingPackage, PendingPackage, UnparsedPackage,
};
use crate::driver::path::DisplayPathBase;
use crate::driver::*;
use crate::model::facts::Facts;
use std::sync::Arc;

pub(super) struct CacheablePackage {
    pub(super) pending: CompiledPendingPackage,
    pub(super) files: Vec<ScannedFile>,
    pub(super) rewrites_root_import: bool,
}

pub(super) struct SharedCacheKeyInputs<'a> {
    pub(super) target: stdlib::Target,
    pub(super) third_party_typedef_stamp: String,
    pub(super) is_library: bool,
    pub(super) go_module: &'a str,
}

impl<'a> SharedCacheKeyInputs<'a> {
    pub(super) fn of(input: &PackageInferenceInput<'a>) -> Self {
        let PackageInferenceInput {
            order: _,
            files: _,
            dependencies: _,
            sink: _,
            compile_phase: _,
            go_module,
            cache: _,
            locator,
            scope: _,
            project_kind,
            recover_target: _,
            cancellation: _,
            stale_packages: _,
        } = input;

        Self {
            target: locator.target(),
            third_party_typedef_stamp: locator.third_party_stamp(),
            is_library: *project_kind == ProjectKind::Library,
            go_module: *go_module,
        }
    }
}

pub(super) struct CachedArtifact {
    pub(super) pending: CompiledPendingPackage,
    pub(super) stamp: Option<u64>,
    pub(super) go_method_check_hash: u64,
    pub(super) outputs_exist: bool,
    pub(super) rewrites_root_import: bool,
}

#[derive(Default)]
pub(super) struct CacheLoad {
    pub(super) cached: FxHashSet<String>,
    pub(super) diagnostics: Vec<LisetteDiagnostic>,
    pub(super) missed: Vec<UnparsedPackage>,
    pub(super) artifacts: Vec<CachedArtifact>,
    pub(super) interface_satisfactions: Vec<(String, CachedInterfaceSatisfactions)>,
}

pub(super) fn load_cacheable_packages(
    store: &mut Store,
    candidates: Vec<CacheablePackage>,
    project_root: &Path,
    target: stdlib::Target,
) -> CacheLoad {
    let load = |c: &CacheablePackage| {
        let compiled = &c.pending.package;
        try_load_cache(compiled, project_root, target)
    };
    let loaded: Vec<Option<PackageInterface>> =
        map_above_threshold(candidates.len(), &candidates, load);

    let emit_stamps = read_emit_stamps(project_root);
    let mut result = CacheLoad::default();
    let mut build_jobs: Vec<CacheBuildJob> = Vec::new();
    for (candidate, interface) in candidates.into_iter().zip(loaded) {
        let Some(mut interface) = interface else {
            result.missed.push(UnparsedPackage {
                files: candidate.files,
                rewrites_root_import: candidate.rewrites_root_import,
                pending: PendingPackage::Compiled(candidate.pending),
            });
            continue;
        };

        let file_id_base = store.reserve_file_ids(interface.files.len() as u32);
        result
            .diagnostics
            .extend(interface.take_diagnostics(file_id_base));
        let package_id = candidate.pending.package.package_id.clone();
        result
            .interface_satisfactions
            .push((package_id.clone(), interface.take_interface_satisfactions()));
        result.artifacts.push(CachedArtifact {
            stamp: emit_stamps.get(&package_id).copied(),
            go_method_check_hash: interface.go_method_check_hash,
            outputs_exist: all_go_outputs_exist(
                &candidate.pending.package.package_id,
                &interface.files,
                project_root,
            ),
            rewrites_root_import: candidate.rewrites_root_import,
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

    let built: Vec<Package> = map_above_threshold(build_jobs.len(), build_jobs, build);

    for package in built {
        let package_id = package.id.clone();
        store.insert_shared_package(Arc::new(package));
        result.cached.insert(package_id);
    }

    result
}

pub(super) fn replay_interface_satisfactions(
    facts: &mut Facts,
    cached: &[(String, CachedInterfaceSatisfactions)],
) {
    for (writer_package_id, satisfactions) in cached {
        for satisfaction in &satisfactions.written {
            facts.mark_method_used_for_interface(
                writer_package_id.clone(),
                satisfaction.package_id.clone(),
                satisfaction.method_name.clone(),
                satisfaction.impl_type_name.clone(),
                satisfaction.matches_by_source_name,
            );
        }
    }
}

pub(super) fn stale_cached_packages(
    facts: &Facts,
    cached: Vec<(String, CachedInterfaceSatisfactions)>,
) -> FxHashSet<String> {
    cached
        .into_iter()
        .filter(|(package_id, satisfactions)| {
            facts.interface_satisfactions_of(package_id) != satisfactions.received
        })
        .map(|(package_id, _)| package_id)
        .collect()
}
