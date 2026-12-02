mod disk;
pub mod go_stdlib;
pub mod prelude;
pub mod types;

use crate::input::path::DisplayPathBase;
use crate::input::{CompilePhase, ProjectKind};
use diagnostics::LisetteDiagnostic;
use rustc_hash::FxHashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::{env, fs, io, mem};
use syntax::ast::Span;
use syntax::program::{
    File, GoMethodPolicy, PRELUDE_PACKAGE_ID, Package, SourceFileKind, go_filename, is_go_import,
    is_test_file,
};

use serde::{Deserialize, Serialize};
use stdlib::Target;

use crate::input::loader::is_external_test_package;
use crate::model::store::{ENTRY_PACKAGE_ID, Store};
use crate::settle::unresolved::first_unresolved_definition;
use syntax::types::Symbol;
use types::CachedDefinition;

#[cfg(test)]
mod tests;

/// Current cache format version. Bump this when making breaking changes to the cache format.
pub(super) const CACHE_FORMAT_VERSION: u32 = 1;

/// The package version plus the compiler crate sources, so two builds of one version differ.
pub(crate) const COMPILER_BUILD_HASH: u64 =
    include!(concat!(env!("OUT_DIR"), "/compiler_build_hash.rs"));

/// Combined stdlib content hash. Changes to any stdlib file (prelude.d.lis,
/// test_prelude.d.lis, or any typedefs/*.d.lis) will change this hash, invalidating
/// all user package caches.
const STDLIB_HASH: u64 = stdlib::STDLIB_CONTENT_HASH;

/// Prelude content hash (prelude.d.lis + test_prelude.d.lis).
pub(crate) const PRELUDE_HASH: u64 = stdlib::PRELUDE_CONTENT_HASH;

/// Go stdlib-only content hash (typedefs/*.d.lis).
pub(crate) const GO_STDLIB_HASH: u64 = stdlib::GO_STD_CONTENT_HASH;

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

/// FNV-1a hasher implementing `std::hash::Hasher`.
/// Unlike `DefaultHasher`, this produces deterministic hashes across Rust versions.
struct FnvHasher(u64);

impl FnvHasher {
    fn new() -> Self {
        Self(FNV_OFFSET)
    }
}

impl Hasher for FnvHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(FNV_PRIME);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheKey {
    format_version: u32,
    compiler_build: u64,
    stdlib: u64,
    target: String,
    sources: u64,
    dependencies: FxHashMap<String, u64>,
    /// All declared Go modules, because a typedef can reach typedefs that load later.
    third_party_typedefs: String,
    diagnostic_mode: DiagnosticMode,
}

pub(crate) struct CacheKeyInputs {
    pub(crate) target: Target,
    pub(crate) sources: u64,
    pub(crate) dependencies: FxHashMap<String, u64>,
    pub(crate) third_party_typedefs: String,
    pub(crate) diagnostic_mode: DiagnosticMode,
}

impl CacheKey {
    pub(crate) fn new(inputs: CacheKeyInputs) -> Self {
        let CacheKeyInputs {
            target,
            sources,
            dependencies,
            third_party_typedefs,
            diagnostic_mode,
        } = inputs;
        Self {
            format_version: CACHE_FORMAT_VERSION,
            compiler_build: COMPILER_BUILD_HASH,
            stdlib: STDLIB_HASH,
            target: target.cache_segment(),
            sources,
            dependencies,
            third_party_typedefs,
            diagnostic_mode,
        }
    }

    fn differs_only_in_mode(&self, other: &Self) -> bool {
        self.diagnostic_mode != other.diagnostic_mode
            && Self {
                diagnostic_mode: other.diagnostic_mode,
                ..self.clone()
            } == *other
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageInterface {
    key: CacheKey,

    diagnostics: Vec<LisetteDiagnostic>,

    pub(crate) files: Vec<CachedFile>,

    definitions: FxHashMap<String, CachedDefinition>,

    /// Artifact hash of the on-disk Go files produced for this package.
    /// `None` after a Check-phase save or before the post-write stamp call;
    /// `Some(h)` when the on-disk Go files came from a successful Emit for
    /// artifact hash `h`.
    pub(crate) emit_stamp: Option<u64>,

    pub(crate) go_method_context: u64,
}

impl PackageInterface {
    pub(crate) fn take_diagnostics(&mut self, file_id_base: u32) -> Vec<LisetteDiagnostic> {
        mem::take(&mut self.diagnostics)
            .into_iter()
            .filter_map(|diagnostic| {
                diagnostic.try_map_spans(|span| {
                    Some(Span {
                        file_id: file_id_base.checked_add(span.file_id)?,
                        ..span
                    })
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedFile {
    name: String,
    source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticMode {
    include_tests: bool,
    library: bool,
}

impl DiagnosticMode {
    pub fn new(phase: CompilePhase, kind: ProjectKind) -> Self {
        Self {
            include_tests: phase.includes_tests(),
            library: kind == ProjectKind::Library,
        }
    }
}

#[cfg(test)]
impl Default for DiagnosticMode {
    fn default() -> Self {
        Self::new(CompilePhase::Check, ProjectKind::Binary)
    }
}

#[derive(Debug, Clone)]
pub struct CompiledPackage {
    pub package_id: String,
    pub artifact_hash: u64,
    pub(crate) key: CacheKey,
    pub(crate) go_method_context: u64,
}

#[derive(Debug, Clone)]
pub struct EmitStamp {
    pub package_id: String,
    pub artifact_hash: u64,
}

/// Hash over the non-sourcemap Go-artifact inputs for one package.
pub fn compute_emit_artifact_hash(production_hash: u64, go_module: &str, context: u64) -> u64 {
    let mut hasher = FnvHasher::new();
    production_hash.hash(&mut hasher);
    go_module.hash(&mut hasher);
    let input_hash = hasher.finish();
    let mut hasher = FnvHasher::new();
    input_hash.hash(&mut hasher);
    context.hash(&mut hasher);
    hasher.finish()
}

pub(crate) fn global_emit_context(policy: &GoMethodPolicy) -> u64 {
    let mut hasher = FnvHasher::new();
    policy.hash(&mut hasher);
    hasher.finish()
}

pub(crate) fn go_method_check_context(policy: &GoMethodPolicy) -> u64 {
    let mut hasher = FnvHasher::new();
    policy.exported_method_names.hash(&mut hasher);
    hasher.finish()
}

pub(crate) fn chain_go_method_contexts(
    own: (u64, u64),
    imported: impl Iterator<Item = (u64, u64)>,
) -> (u64, u64) {
    let mut emit_hasher = FnvHasher::new();
    let mut check_hasher = FnvHasher::new();
    own.0.hash(&mut emit_hasher);
    own.1.hash(&mut check_hasher);
    for (emit_context, check_context) in imported {
        emit_context.hash(&mut emit_hasher);
        check_context.hash(&mut check_hasher);
    }
    (emit_hasher.finish(), check_hasher.finish())
}

/// Hashes a package's sources, given each file's name and source: the
/// production-only hash drives dependents and the emit artifact, the all-files
/// hash drives the package's own validity.
pub(crate) fn hash_package_source_pair<'a>(
    files: impl Iterator<Item = (&'a str, &'a str)> + Clone,
) -> (u64, u64) {
    let production_hash =
        hash_package_sources(files.clone().filter(|(name, _)| !is_test_file(name)));
    let full_hash = if files.clone().any(|(name, _)| is_test_file(name)) {
        hash_package_sources(files)
    } else {
        production_hash
    };
    (production_hash, full_hash)
}

fn hash_package_sources<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> u64 {
    let mut hasher = FnvHasher::new();

    let mut sorted: Vec<(&str, &str)> = files.collect();
    sorted.sort_by_key(|(name, _)| *name);

    for (name, source) in sorted {
        name.hash(&mut hasher);
        source.hash(&mut hasher);
    }

    hasher.finish()
}

/// Compute a package's hash from its production hash and dependency hashes.
/// This ensures transitive invalidation: if C changes, B's package_hash changes
/// (even though B's source didn't), which invalidates A's cache.
pub(crate) fn compute_package_hash(
    production_hash: u64,
    dep_hashes: &FxHashMap<String, u64>,
) -> u64 {
    let mut hasher = FnvHasher::new();
    production_hash.hash(&mut hasher);

    let mut deps: Vec<_> = dep_hashes.iter().collect();
    deps.sort_by_key(|(k, _)| *k);
    for (name, hash) in deps {
        name.hash(&mut hasher);
        hash.hash(&mut hasher);
    }

    hasher.finish()
}

pub(crate) fn get_dependency_package_hashes<'a, T: AsRef<str> + ?Sized + 'a>(
    dependencies: impl IntoIterator<Item = &'a T>,
    package_hashes: &FxHashMap<String, u64>,
) -> FxHashMap<String, u64> {
    dependencies
        .into_iter()
        .map(|dep_id| {
            let dep_id = dep_id.as_ref();
            let hash = if is_go_import(dep_id) || dep_id == PRELUDE_PACKAGE_ID {
                STDLIB_HASH
            } else {
                *package_hashes.get(dep_id).unwrap_or(&0)
            };
            (dep_id.to_string(), hash)
        })
        .collect()
}

fn cache_dir(project_root: &Path, target: Target) -> PathBuf {
    project_root
        .join("target")
        .join(".lisette")
        .join("cache")
        .join(target.cache_segment())
}

fn cache_path(project_root: &Path, package_id: &str, target: Target) -> PathBuf {
    cache_dir(project_root, target).join(cache_file_name(package_id))
}

pub fn cache_file_name(package_id: &str) -> String {
    let mut encoded = String::with_capacity(package_id.len() + 6);
    for ch in package_id.chars() {
        match ch {
            '_' => encoded.push_str("__"),
            '/' => encoded.push_str("_s"),
            _ => encoded.push(ch),
        }
    }
    encoded.push_str(".cache");
    encoded
}

pub(crate) fn try_load_cache(
    compiled: &CompiledPackage,
    project_root: &Path,
    target: Target,
) -> Option<PackageInterface> {
    let path = cache_path(project_root, &compiled.package_id, target);
    let interface: PackageInterface = disk::read(&path).ok()?;

    let differs_only_in_mode = interface.key.differs_only_in_mode(&compiled.key);
    let mode_independent = differs_only_in_mode
        && interface.key.diagnostic_mode.library == compiled.key.diagnostic_mode.library
        && interface.files.iter().all(|file| !is_test_file(&file.name))
        && interface
            .definitions
            .values()
            .all(|definition| definition.as_definition().visibility.is_public());
    if interface.key != compiled.key && !mode_independent {
        if !differs_only_in_mode {
            let _ = fs::remove_file(&path);
        }
        return None;
    }

    Some(interface)
}

pub(crate) fn all_go_outputs_exist(
    package_id: &str,
    cached_files: &[CachedFile],
    project_root: &Path,
) -> bool {
    let target_dir = if package_id == ENTRY_PACKAGE_ID {
        project_root.join("target")
    } else {
        project_root.join("target").join(package_id)
    };

    for cached_file in cached_files {
        if SourceFileKind::of(&cached_file.name).emits_go() {
            let go_name = go_filename(&cached_file.name);
            if !target_dir.join(go_name).exists() {
                return false;
            }
        }
    }

    true
}

pub fn save_package_cache(
    compiled: &CompiledPackage,
    store: &Store,
    project_root: &Path,
    target: Target,
    diagnostics: &[&LisetteDiagnostic],
) -> io::Result<()> {
    let Some(package) = store.get_package(&compiled.package_id) else {
        return Err(io::Error::other("package not found in store"));
    };
    if let Some(name) = first_unresolved_definition(store, &compiled.package_id) {
        return Err(io::Error::other(format!(
            "type of `{name}` is not resolved"
        )));
    }

    let mut all_files: Vec<_> = package.files.values().collect();
    all_files.sort_by_key(|f| &f.name);

    let file_id_to_index: FxHashMap<u32, u32> = all_files
        .iter()
        .enumerate()
        .map(|(idx, f)| (f.id, idx as u32))
        .collect();

    let Some(diagnostics) = diagnostics
        .iter()
        .map(|diagnostic| {
            diagnostic.try_map_spans(|span| {
                Some(Span {
                    file_id: *file_id_to_index.get(&span.file_id)?,
                    ..span
                })
            })
        })
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(());
    };

    let interface = PackageInterface {
        key: compiled.key.clone(),
        diagnostics,
        files: all_files
            .iter()
            .map(|f| CachedFile {
                name: f.name.clone(),
                source: f.source.clone(),
            })
            .collect(),
        definitions: extract_cached_definitions(store, &compiled.package_id, &file_id_to_index),
        emit_stamp: None,
        go_method_context: compiled.go_method_context,
    };

    let path = cache_path(project_root, &compiled.package_id, target);
    disk::write(&path, &interface)
}

fn extract_cached_definitions(
    store: &Store,
    package_id: &str,
    file_id_to_index: &FxHashMap<u32, u32>,
) -> FxHashMap<String, CachedDefinition> {
    let Some(package) = store.get_package(package_id) else {
        return FxHashMap::default();
    };

    package
        .definitions
        .iter()
        .filter(|(_, definition)| !store.is_test_definition(definition))
        .map(|(name, definition)| {
            (
                name.to_string(),
                CachedDefinition::from_definition(definition, file_id_to_index),
            )
        })
        .collect()
}

pub(crate) fn build_cached_package(
    package_id: String,
    file_id_base: u32,
    cached: PackageInterface,
    src_base: &DisplayPathBase,
    root_base: &DisplayPathBase,
) -> Package {
    let mut package = Package::new(&package_id);
    let mut file_ids: Vec<u32> = Vec::with_capacity(cached.files.len());

    for (index, cached_file) in cached.files.iter().enumerate() {
        let file_id = file_id_base + index as u32;
        file_ids.push(file_id);

        let display_path =
            cached_file_display_path(src_base, root_base, &package_id, &cached_file.name);
        let file = File::new_cached(
            &package_id,
            &cached_file.name,
            &display_path,
            &cached_file.source,
            file_id,
        );
        package.files.insert(file_id, file);
    }

    for (qualified_name, cached_definition) in cached.definitions {
        cached_definition.install_into(
            &mut package.definitions,
            Symbol::from_raw(qualified_name),
            &file_ids,
        );
    }

    package
}

fn cached_file_display_path(
    src_base: &DisplayPathBase,
    root_base: &DisplayPathBase,
    package_id: &str,
    bare_name: &str,
) -> String {
    if is_external_test_package(package_id) {
        return root_base
            .display_path(&Path::new(package_id).join(bare_name))
            .unwrap_or_else(|| bare_name.to_string());
    }
    let rel = if package_id == ENTRY_PACKAGE_ID {
        PathBuf::from(bare_name)
    } else {
        Path::new(package_id).join(bare_name)
    };
    src_base
        .display_path(&rel)
        .unwrap_or_else(|| bare_name.to_string())
}

/// Set or clear the `emit_stamp` for each package's cache file. Missing files
/// are skipped; undecodable (e.g. pre-bump) files are unlinked and skipped;
/// other read errors propagate so the sourcemap pre-write clear can hard-fail
/// rather than leave a stale stamp over freshly-overwritten Go.
pub fn apply_emit_stamps(
    project_root: &Path,
    updates: &[(EmitStamp, Option<u64>)],
    target: Target,
) -> io::Result<()> {
    use rayon::prelude::*;
    updates.par_iter().try_for_each(|(stamp, value)| {
        let path = cache_path(project_root, &stamp.package_id, target);
        let mut interface: PackageInterface = match disk::read(&path) {
            Ok(interface) => interface,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        interface.emit_stamp = *value;
        disk::write(&path, &interface)
    })
}

pub fn discard_package_cache(
    project_root: &Path,
    package_id: &str,
    target: Target,
) -> io::Result<()> {
    match fs::remove_file(cache_path(project_root, package_id, target)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn clear_emit_stamps(project_root: &Path, target: Target) -> io::Result<()> {
    let entries = match fs::read_dir(cache_dir(project_root, target)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };

    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|ext| ext != "cache") {
            continue;
        }
        let mut interface: PackageInterface = match disk::read(&path) {
            Ok(interface) => interface,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error),
        };
        if interface.emit_stamp.is_none() {
            continue;
        }
        interface.emit_stamp = None;
        disk::write(&path, &interface)?;
    }
    Ok(())
}

pub(crate) fn is_cache_disabled() -> bool {
    env::var("LISETTE_NO_CACHE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}
