mod disk;
pub(crate) mod go_stdlib;
pub(super) mod prelude;
mod types;

use crate::driver::path::DisplayPathBase;
use diagnostics::LisetteDiagnostic;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::{env, fs, io, mem};
use syntax::ast::Span;
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};
use syntax::program::{File, Package, SourceFileKind, go_filename, is_test_file};

use serde::{Deserialize, Serialize};
use stdlib::Target;

use crate::input::loader::is_external_test_package;
use crate::model::facts::interface_satisfactions::InterfaceSatisfaction;
use crate::model::store::Store;
use crate::settle::unresolved::first_unresolved_definition;
use syntax::ENTRY_PACKAGE_ID;
use syntax::types::Symbol;
use types::{CachedDefinition, cached_definitions};

const CACHE_FORMAT_VERSION: u32 = 1;

const COMPILER_BUILD_HASH: u64 = include!(concat!(env!("OUT_DIR"), "/compiler_build_hash.rs"));

const STDLIB_HASH: u64 = stdlib::STDLIB_CONTENT_HASH;

const PRELUDE_HASH: u64 = stdlib::PRELUDE_CONTENT_HASH;

const GO_STDLIB_HASH: u64 = stdlib::GO_STD_CONTENT_HASH;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
struct GlobalCacheStamp {
    version: u32,
    content_hash: u64,
    compiler_version: u64,
}

impl GlobalCacheStamp {
    fn current(content_hash: u64) -> Self {
        Self {
            version: CACHE_FORMAT_VERSION,
            content_hash,
            compiler_version: COMPILER_BUILD_HASH,
        }
    }
}

pub(super) fn hash_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) struct CacheKey {
    format_version: u32,
    compiler_build: u64,
    stdlib: u64,
    target: String,
    sources: u64,
    dependencies: BTreeMap<String, u64>,
    third_party_typedef_stamp: String,
    is_library: bool,
}

pub(super) struct CacheKeyInputs {
    pub(super) target: Target,
    pub(super) sources: u64,
    pub(super) dependencies: BTreeMap<String, u64>,
    pub(super) third_party_typedef_stamp: String,
    pub(super) is_library: bool,
}

impl CacheKey {
    pub(super) fn new(inputs: CacheKeyInputs) -> Self {
        let CacheKeyInputs {
            target,
            sources,
            dependencies,
            third_party_typedef_stamp,
            is_library,
        } = inputs;

        Self {
            format_version: CACHE_FORMAT_VERSION,
            compiler_build: COMPILER_BUILD_HASH,
            stdlib: STDLIB_HASH,
            target: target.cache_segment(),
            sources,
            dependencies,
            third_party_typedef_stamp,
            is_library,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct PackageInterface {
    key: CacheKey,

    diagnostics: Vec<LisetteDiagnostic>,

    pub(super) files: Vec<CachedFile>,

    definitions: FxHashMap<String, CachedDefinition>,

    pub(super) go_method_check_hash: u64,

    interface_satisfactions: CachedInterfaceSatisfactions,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct CachedInterfaceSatisfactions {
    pub(super) written: Vec<InterfaceSatisfaction>,
    pub(super) received: Vec<InterfaceSatisfaction>,
}

impl PackageInterface {
    pub(super) fn take_interface_satisfactions(&mut self) -> CachedInterfaceSatisfactions {
        mem::take(&mut self.interface_satisfactions)
    }

    pub(super) fn take_diagnostics(&mut self, file_id_base: u32) -> Vec<LisetteDiagnostic> {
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
pub(super) struct CachedFile {
    name: String,
    source: String,
}

#[derive(Debug, Clone)]
pub(super) struct CompiledPackage {
    pub(super) package_id: String,
    pub(super) artifact_hash: u64,
    pub(super) key: CacheKey,
    pub(super) go_method_check_hash: u64,
}

#[derive(Debug, Clone)]
pub struct EmitStamp {
    pub(super) package_id: String,
    pub(super) artifact_hash: u64,
    pub reused: bool,
}

#[derive(Clone, Copy)]
pub(super) struct PackageSourceHashes {
    pub(super) production: u64,
    pub(super) all_files: u64,
}

pub(super) fn package_source_hashes<'a>(
    files: impl Iterator<Item = (&'a str, &'a str)> + Clone,
) -> PackageSourceHashes {
    let production = hash_package_sources(files.clone().filter(|(name, _)| !is_test_file(name)));
    let all_files = if files.clone().any(|(name, _)| is_test_file(name)) {
        hash_package_sources(files)
    } else {
        production
    };
    PackageSourceHashes {
        production,
        all_files,
    }
}

fn hash_package_sources<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> u64 {
    let mut sorted: Vec<(&str, &str)> = files.collect();
    sorted.sort_by_key(|(name, _)| *name);
    hash_of(sorted)
}

pub(super) fn compute_package_hash(
    production_hash: u64,
    dep_hashes: &BTreeMap<String, u64>,
) -> u64 {
    hash_of((production_hash, dep_hashes))
}

pub(super) fn get_dependency_package_hashes<'a, T: AsRef<str> + ?Sized + 'a>(
    dependencies: impl IntoIterator<Item = &'a T>,
    package_hashes: &FxHashMap<String, u64>,
) -> BTreeMap<String, u64> {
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

fn cache_root_dir(project_root: &Path) -> PathBuf {
    project_root.join("target").join(".lisette").join("cache")
}

fn cache_dir(project_root: &Path, target: Target) -> PathBuf {
    cache_root_dir(project_root).join(target.cache_segment())
}

fn emit_stamps_path(project_root: &Path) -> PathBuf {
    cache_root_dir(project_root).join("emit_stamps")
}

pub(super) fn read_emit_stamps(project_root: &Path) -> BTreeMap<String, u64> {
    disk::read(&emit_stamps_path(project_root)).unwrap_or_default()
}

pub fn write_emit_stamps<'a>(
    project_root: &Path,
    stamps: impl Iterator<Item = &'a EmitStamp>,
) -> io::Result<()> {
    let stamps: BTreeMap<&str, u64> = stamps
        .map(|stamp| (stamp.package_id.as_str(), stamp.artifact_hash))
        .collect();
    disk::write(&emit_stamps_path(project_root), &stamps)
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

pub(super) fn try_load_cache(
    compiled: &CompiledPackage,
    project_root: &Path,
    target: Target,
) -> Option<PackageInterface> {
    let path = cache_path(project_root, &compiled.package_id, target);
    let interface: PackageInterface = disk::read(&path).ok()?;
    (interface.key == compiled.key).then_some(interface)
}

pub(super) fn all_go_outputs_exist(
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

pub(super) fn save_package_cache(
    compiled: &CompiledPackage,
    store: &Store,
    project_root: &Path,
    target: Target,
    diagnostics: &[&LisetteDiagnostic],
    interface_satisfactions: CachedInterfaceSatisfactions,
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
        definitions: cached_definitions(
            package
                .definitions
                .iter()
                .filter(|(_, definition)| !store.is_test_definition(definition)),
            &file_id_to_index,
        ),
        go_method_check_hash: compiled.go_method_check_hash,
        interface_satisfactions,
    };

    let path = cache_path(project_root, &compiled.package_id, target);
    disk::write(&path, &interface)
}

pub(super) fn build_cached_package(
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

    #[expect(clippy::iter_over_hash_type)]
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

pub(super) fn is_cache_disabled() -> bool {
    env::var("LISETTE_NO_CACHE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}
