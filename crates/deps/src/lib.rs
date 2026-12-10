#![deny(
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::redundant_clone,
    clippy::assigning_clones,
    clippy::implicit_clone,
    clippy::clone_on_ref_ptr,
    clippy::needless_pass_by_ref_mut,
    clippy::unused_self,
    clippy::match_same_arms
)]

mod dependency_table;
mod go_package;
mod local_source;
mod module_path;
mod package_kind;
mod project_manifest;
mod typedef_cache;
mod typedef_locator;
mod version;

pub use dependency_table::{
    DependencyTable, TableError, parse_dependency_table, validate_script_entry,
};
pub use go_package::{GoModule, GoPackage, Replacement, ReplacementTarget};
pub use package_kind::{
    ModuleKind, forbidden_internal_root, is_stdlib, is_third_party, is_valid_package_path,
};
pub use project_manifest::{
    GoDependency, Manifest, ManifestDocument, ReplacementSource, TrimmedVia, ViaChanges,
    check_toolchain_version, finalize_via, find_module_for_package, find_project_root,
    go_dependencies_of_document, parse_manifest, remove_from_document, remove_unreachable,
    remove_unused_direct, upsert_go_dependency, upsert_into_document, validate_project_name,
};
pub use stdlib::Target;
pub use toml_edit::DocumentMut;
pub use typedef_cache::{
    ensure_prelude_extracted, ensure_stdlib_extracted, is_generated_typedef_path,
    prelude_typedef_path, set_typedef_home, stdlib_typedef_path, typedef_cache_dir,
};
pub use typedef_locator::{
    Bindgen, BindgenFailure, BindgenGuard, BindgenSession, BindgenSetup, DeclarationStatus,
    ImportablePackage, ResolvedReplacement, ScriptSession, TypedefLocator, TypedefLocatorResult,
    TypedefOrigin,
};
pub use version::{check_version_matches_path, is_exact_version, placeholder_require_version};
