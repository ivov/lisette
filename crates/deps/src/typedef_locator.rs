use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::local_source;
use std::fmt;
use std::fs;
use std::fs::File;
use std::io::BufRead;
use std::io::BufReader;
use std::io::ErrorKind;
use stdlib::Target;

use crate::go_package::{GoModule, GoPackage, Replacement, ReplacementTarget};
use crate::package_kind::{forbidden_internal_root, is_stdlib};
use crate::project_manifest::{
    GoDependency, Manifest, ReplacementSource, check_toolchain_version, find_module_for_package,
    parse_manifest,
};
use crate::typedef_cache::{stdlib_typedef_path, typedef_cache_dir};
use crate::version::placeholder_require_version;

type ResolvedModule = (String, String, Option<ResolvedReplacement>);

#[derive(Debug, Clone)]
pub enum ResolvedReplacement {
    Module { path: String, version: String },
    Local,
}

impl ResolvedReplacement {
    pub fn as_target(&self) -> ReplacementTarget<'_> {
        match self {
            ResolvedReplacement::Module { path, version } => {
                ReplacementTarget::Module(Replacement { path, version })
            }
            ResolvedReplacement::Local => ReplacementTarget::LocalDirectory,
        }
    }
}

#[derive(Debug)]
pub enum TypedefLocatorResult {
    Found {
        content: Cow<'static, str>,
        origin: TypedefOrigin,
    },
    UnknownStdlib,
    UndeclaredImport,
    InternalPackage {
        root: String,
    },
    MissingTypedef {
        module: String,
        version: String,
        replacement_path: Option<String>,
        local: bool,
    },
    UnreadableTypedef {
        path: PathBuf,
        error: String,
    },
    BindgenFailed {
        module: String,
        version: String,
        package: String,
        kind: BindgenFailure,
    },
}

#[derive(Debug)]
pub enum BindgenFailure {
    GoToolchainMissing,
    InvocationFailed {
        stderr: String,
        hint: Option<String>,
    },
}

#[derive(Debug)]
pub enum DeclarationStatus {
    Stdlib,
    DeclaredThirdParty {
        module: String,
        version: String,
    },
    DeclaredReplacement {
        module: String,
        replacement_path: String,
        replacement_version: String,
    },
    DeclaredLocal {
        module: String,
        path: String,
    },
    InternalPackage {
        root: String,
    },
    UnknownStdlib,
    UndeclaredImport,
}

#[derive(Debug)]
pub struct ImportablePackage {
    pub path: String,
    typedef: PackageTypedef,
}

#[derive(Debug)]
enum PackageTypedef {
    Embedded(&'static str),
    Cached(PathBuf),
}

impl ImportablePackage {
    pub fn typedef_source(&self) -> Option<Cow<'static, str>> {
        match &self.typedef {
            PackageTypedef::Embedded(source) => Some(Cow::Borrowed(source)),
            PackageTypedef::Cached(path) => fs::read_to_string(path).ok().map(Cow::Owned),
        }
    }

    pub fn declared_package_name(&self) -> Option<String> {
        match &self.typedef {
            PackageTypedef::Embedded(source) => {
                stdlib::declared_package_name(source).map(str::to_string)
            }
            PackageTypedef::Cached(path) => {
                stdlib::declared_package_name(&read_typedef_header(path)?).map(str::to_string)
            }
        }
    }
}

fn read_typedef_header(path: &Path) -> Option<String> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    let mut header = String::new();
    for _ in 0..stdlib::HEADER_LINES {
        if BufRead::read_line(&mut reader, &mut header).ok()? == 0 {
            break;
        }
    }
    Some(header)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedefOrigin {
    Stdlib,
    Cache(PathBuf),
}

impl TypedefOrigin {
    pub fn into_cache_path(self) -> Option<PathBuf> {
        match self {
            TypedefOrigin::Cache(path) => Some(path),
            TypedefOrigin::Stdlib => None,
        }
    }
}

pub trait Bindgen: Send + Sync + fmt::Debug {
    fn run(&self, go_package: &GoPackage) -> Result<(), BindgenFailure>;
}

pub struct BindgenSession {
    pub bindgen: Arc<dyn Bindgen>,
    _guard: Box<dyn BindgenGuard>,
}

impl BindgenSession {
    pub fn new(bindgen: Arc<dyn Bindgen>, guard: Box<dyn BindgenGuard>) -> Self {
        Self {
            bindgen,
            _guard: guard,
        }
    }
}

pub struct ScriptSession {
    _guard: Box<dyn BindgenGuard>,
}

impl ScriptSession {
    pub fn new(guard: Box<dyn BindgenGuard>) -> Self {
        Self { _guard: guard }
    }
}

pub trait BindgenGuard: sealed::Sealed + Send {}

mod sealed {
    pub trait Sealed {}
}

impl sealed::Sealed for File {}
impl BindgenGuard for File {}

pub trait BindgenSetup: Send + Sync {
    fn for_project(&self, project_root: &Path, target: Target) -> Result<BindgenSession, String>;

    fn for_script(
        &self,
        source: &str,
        file: &Path,
    ) -> Result<(TypedefLocator, Option<ScriptSession>), String>;
}

#[derive(Debug, Clone, Default)]
pub struct TypedefLocator {
    go_dependencies: BTreeMap<String, GoDependency>,
    project_root: Option<PathBuf>,
    project_module: Option<String>,
    target: Target,
    bindgen: Option<Arc<dyn Bindgen>>,
    local_stamp: Arc<OnceLock<Option<String>>>,
}

impl TypedefLocator {
    pub fn new(
        go_dependencies: BTreeMap<String, GoDependency>,
        project_root: Option<PathBuf>,
        target: Target,
    ) -> Self {
        Self {
            go_dependencies,
            project_root,
            project_module: None,
            target,
            bindgen: None,
            local_stamp: Arc::new(OnceLock::new()),
        }
    }

    pub fn declared_stamp(&self) -> String {
        local_source::stamp_hash(&self.go_dependencies, None)
    }

    pub fn with_fresh_local_stamp(&self) -> Self {
        Self {
            local_stamp: Arc::new(OnceLock::new()),
            ..self.clone()
        }
    }

    pub fn local_stamp_value(&self) -> Option<&str> {
        self.local_stamp
            .get_or_init(|| {
                let project_root = self.project_root.as_deref()?;
                let has_local = self.go_dependencies.values().any(|dependency| {
                    matches!(
                        dependency,
                        GoDependency::Replaced {
                            source: ReplacementSource::Local { .. },
                            ..
                        }
                    )
                });

                has_local
                    .then(|| local_source::stamp_hash(&self.go_dependencies, Some(project_root)))
            })
            .as_deref()
    }

    pub fn third_party_stamp(&self) -> String {
        match self.local_stamp_value() {
            Some(stamp) => stamp.to_string(),
            None => self.declared_stamp(),
        }
    }

    pub fn stamp_local_typedef(&self, typedef_path: &Path) {
        if let Some(stamp) = self.local_stamp_value() {
            local_source::write_local_stamp(typedef_path, stamp);
        }
    }

    pub fn from_project(project_root: &Path) -> Result<Self, String> {
        let (_, locator) = Self::from_project_with_manifest(project_root, Target::host())?;
        Ok(locator)
    }

    pub fn from_project_with_manifest(
        project_root: &Path,
        target: Target,
    ) -> Result<(Manifest, Self), String> {
        let manifest = parse_manifest(project_root)?;

        check_toolchain_version(&manifest)?;

        let locator = Self {
            project_module: Some(manifest.project.name.clone()),
            ..Self::new(
                manifest.go_dependencies().clone(),
                Some(project_root.to_path_buf()),
                target,
            )
        };

        Ok((manifest, locator))
    }

    pub fn with_bindgen(mut self, bindgen: Arc<dyn Bindgen>) -> Self {
        self.bindgen = Some(bindgen);
        self
    }

    pub fn project_root(&self) -> Option<&Path> {
        self.project_root.as_deref()
    }

    pub fn go_dependencies(&self) -> &BTreeMap<String, GoDependency> {
        &self.go_dependencies
    }

    pub fn target(&self) -> Target {
        self.target
    }

    pub fn is_declared_go_dep(&self, package_path: &str) -> bool {
        find_module_for_package(&self.go_dependencies, package_path).is_some()
    }

    pub fn module_for_package(&self, package_path: &str) -> Option<ResolvedModule> {
        let (module, dependency) = find_module_for_package(&self.go_dependencies, package_path)?;
        let module = module.to_string();
        Some(match dependency {
            GoDependency::Remote { version, .. } => (module, version.clone(), None),
            GoDependency::Replaced { source, .. } => {
                let synthetic = placeholder_require_version(&module);
                let replacement = match source {
                    ReplacementSource::Module { path, version } => ResolvedReplacement::Module {
                        path: path.clone(),
                        version: version.clone(),
                    },
                    ReplacementSource::Local { .. } => ResolvedReplacement::Local,
                };

                (module, synthetic, Some(replacement))
            }
        })
    }

    pub fn discard_typedef(&self, path: &Path) {
        let Some(root) = self.project_root.as_deref() else {
            return;
        };

        if path.starts_with(typedef_cache_dir(root)) {
            let _ = fs::remove_file(path);
        }
    }

    pub fn validate_declaration(&self, package_path: &str) -> DeclarationStatus {
        self.classify(package_path)
    }

    fn classify(&self, package_path: &str) -> DeclarationStatus {
        if is_stdlib(package_path) {
            return match stdlib::get_go_stdlib_typedef(package_path, self.target) {
                Some(_) => DeclarationStatus::Stdlib,
                None => DeclarationStatus::UnknownStdlib,
            };
        }

        if let Some(root) = forbidden_internal_root(package_path, self.project_module.as_deref()) {
            return DeclarationStatus::InternalPackage {
                root: root.to_string(),
            };
        }
        match find_module_for_package(&self.go_dependencies, package_path) {
            Some((module_path, GoDependency::Remote { version, .. })) => {
                DeclarationStatus::DeclaredThirdParty {
                    module: module_path.to_string(),
                    version: version.clone(),
                }
            }
            Some((
                module_path,
                GoDependency::Replaced {
                    source: ReplacementSource::Module { path, version },
                    ..
                },
            )) => DeclarationStatus::DeclaredReplacement {
                module: module_path.to_string(),
                replacement_path: path.clone(),
                replacement_version: version.clone(),
            },
            Some((
                module_path,
                GoDependency::Replaced {
                    source: ReplacementSource::Local { path },
                    ..
                },
            )) => DeclarationStatus::DeclaredLocal {
                module: module_path.to_string(),
                path: path.clone(),
            },
            None => DeclarationStatus::UndeclaredImport,
        }
    }

    pub fn importable_packages(&self) -> Vec<ImportablePackage> {
        let mut packages: Vec<ImportablePackage> = stdlib::get_go_stdlib_packages(self.target)
            .into_iter()
            .filter_map(|path| {
                Some(ImportablePackage {
                    path: path.to_string(),
                    typedef: PackageTypedef::Embedded(stdlib::get_go_stdlib_typedef(
                        path,
                        self.target,
                    )?),
                })
            })
            .collect();

        let Some(project_root) = &self.project_root else {
            return packages;
        };

        let cache_dir = typedef_cache_dir(project_root);

        for module_path in self.go_dependencies.keys() {
            let Some((module, version, replacement)) = self.module_for_package(module_path) else {
                continue;
            };

            let go_package = GoPackage {
                module: GoModule {
                    path: &module,
                    version: &version,
                    replacement: replacement.as_ref().map(ResolvedReplacement::as_target),
                },
                package: &module,
            };

            let local_stamp = match replacement {
                Some(ResolvedReplacement::Local) => self.local_stamp_value(),
                _ => None,
            };

            let root_typedef = go_package.typedef_path(&cache_dir, self.target);
            let Some(module_dir) = root_typedef.parent() else {
                continue;
            };

            let mut cached = Vec::new();
            collect_cached_packages(module_dir, &module, local_stamp, &mut cached);
            packages.extend(cached.into_iter().filter(|package| {
                find_module_for_package(&self.go_dependencies, &package.path)
                    .is_some_and(|(owner, _)| owner == module)
            }));
        }

        packages
    }

    fn resolve_module(&self, package_path: &str) -> Result<ResolvedModule, TypedefLocatorResult> {
        match self.classify(package_path) {
            DeclarationStatus::Stdlib => {
                let source = stdlib::get_go_stdlib_typedef(package_path, self.target)
                    .expect("Stdlib classification implies an embedded typedef");
                let origin = match stdlib_typedef_path(self.target, package_path) {
                    Some(path) => TypedefOrigin::Cache(path),
                    None => TypedefOrigin::Stdlib,
                };

                Err(TypedefLocatorResult::Found {
                    content: Cow::Borrowed(source),
                    origin,
                })
            }
            DeclarationStatus::UnknownStdlib => Err(TypedefLocatorResult::UnknownStdlib),
            DeclarationStatus::UndeclaredImport => Err(TypedefLocatorResult::UndeclaredImport),
            DeclarationStatus::InternalPackage { root } => {
                Err(TypedefLocatorResult::InternalPackage { root })
            }
            DeclarationStatus::DeclaredThirdParty { module, version } => {
                Ok((module, version, None))
            }
            DeclarationStatus::DeclaredReplacement {
                module,
                replacement_path,
                replacement_version,
            } => {
                let synthetic = placeholder_require_version(&module);
                Ok((
                    module,
                    synthetic,
                    Some(ResolvedReplacement::Module {
                        path: replacement_path,
                        version: replacement_version,
                    }),
                ))
            }
            DeclarationStatus::DeclaredLocal { module, .. } => {
                let synthetic = placeholder_require_version(&module);
                Ok((module, synthetic, Some(ResolvedReplacement::Local)))
            }
        }
    }

    pub fn find_typedef_content(&self, package_path: &str) -> TypedefLocatorResult {
        let (module_path, version, replacement) = match self.resolve_module(package_path) {
            Ok(resolved) => resolved,
            Err(result) => return result,
        };

        let is_local = matches!(replacement, Some(ResolvedReplacement::Local));
        let display_version = match &replacement {
            Some(ResolvedReplacement::Module { version, .. }) => version.clone(),
            Some(ResolvedReplacement::Local) | None => version.clone(),
        };

        let replacement_path = match &replacement {
            Some(ResolvedReplacement::Module { path, .. }) => Some(path.clone()),
            Some(ResolvedReplacement::Local) | None => None,
        };

        let Some(project_root) = &self.project_root else {
            return TypedefLocatorResult::MissingTypedef {
                module: module_path,
                version: display_version,
                replacement_path,
                local: is_local,
            };
        };

        let go_package = GoPackage {
            module: GoModule {
                path: &module_path,
                version: &version,
                replacement: replacement.as_ref().map(ResolvedReplacement::as_target),
            },
            package: package_path,
        };

        let cache_dir = typedef_cache_dir(project_root);
        let typedef_path = go_package.typedef_path(&cache_dir, self.target);

        if is_local
            && let Some(stamp) = self.local_stamp_value()
            && let Err(error) = local_source::gate_local_typedef(&typedef_path, stamp)
        {
            return TypedefLocatorResult::UnreadableTypedef {
                path: typedef_path,
                error: format!(
                    "the local module changed but its stale typedef could not be removed: {}",
                    error
                ),
            };
        }

        match read_cached_typedef(&typedef_path) {
            Some(found) => found,
            None => match &self.bindgen {
                None => TypedefLocatorResult::MissingTypedef {
                    module: module_path,
                    version: display_version,
                    replacement_path,
                    local: is_local,
                },
                Some(runner) => match runner.run(&go_package) {
                    Ok(()) => read_cached_typedef(&typedef_path).unwrap_or_else(|| {
                        TypedefLocatorResult::BindgenFailed {
                            module: module_path,
                            version: display_version,
                            package: package_path.to_string(),
                            kind: BindgenFailure::InvocationFailed {
                                stderr: format!(
                                    "bindgen reported success but `{}` was not written",
                                    typedef_path.display()
                                ),
                                hint: None,
                            },
                        }
                    }),
                    Err(kind) => TypedefLocatorResult::BindgenFailed {
                        module: module_path,
                        version: display_version,
                        package: package_path.to_string(),
                        kind,
                    },
                },
            },
        }
    }
}

fn collect_cached_packages(
    dir: &Path,
    package_path: &str,
    local_stamp: Option<&str>,
    out: &mut Vec<ImportablePackage>,
) {
    let last_segment = package_path.rsplit('/').next().unwrap_or(package_path);
    let typedef = dir.join(format!("{last_segment}.d.lis"));
    let fresh =
        local_stamp.is_none_or(|stamp| local_source::local_typedef_is_fresh(&typedef, stamp));
    if fresh && typedef.is_file() {
        out.push(ImportablePackage {
            path: package_path.to_string(),
            typedef: PackageTypedef::Cached(typedef),
        });
    }

    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };

        if name == "internal" {
            continue;
        }
        collect_cached_packages(
            &entry.path(),
            &format!("{package_path}/{name}"),
            local_stamp,
            out,
        );
    }
}

enum ReadOutcome {
    Found(String),
    Missing,
    Unreadable(String),
}

fn read_typedef(path: &Path) -> ReadOutcome {
    match fs::read_to_string(path) {
        Ok(s) => ReadOutcome::Found(s),
        Err(e) if e.kind() == ErrorKind::NotFound => ReadOutcome::Missing,
        Err(e) => ReadOutcome::Unreadable(e.to_string()),
    }
}

fn read_cached_typedef(path: &Path) -> Option<TypedefLocatorResult> {
    match read_typedef(path) {
        ReadOutcome::Found(content) => Some(TypedefLocatorResult::Found {
            content: Cow::Owned(content),
            origin: TypedefOrigin::Cache(path.to_path_buf()),
        }),
        ReadOutcome::Unreadable(error) => Some(TypedefLocatorResult::UnreadableTypedef {
            path: path.to_path_buf(),
            error,
        }),
        ReadOutcome::Missing => None,
    }
}
