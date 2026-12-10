use crate::go_cli;
use crate::handlers;
use crate::handlers::ScriptResolveMode;
use crate::lock;
use crate::output;
use crate::typedef_scan;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use syntax::package_id::strip_go_prefix;

use deps::{
    Bindgen, BindgenFailure, BindgenSession, BindgenSetup, GoModule, GoPackage, TypedefLocator,
};
use serde::{Deserialize, Serialize};
use syntax::ast::{Expression, ImportAlias};
use syntax::parse::Parser;

use crate::handlers::reconciliation;

const BINDGEN_GO_MODULE: &str = "github.com/ivov/lisette/bindgen";
const BINDGEN_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Deserialize)]
pub(crate) struct BatchManifest {
    ok: Vec<OkEntry>,
    errors: Vec<ErrorEntry>,
}

/// Whether a `bindgen pkgs` batch emits only the requested packages or also
/// their transitive re-exports.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BatchScope {
    RequestedOnly,
    Transitive,
}

#[derive(Debug, Deserialize)]
struct OkEntry {
    package: String,
    module: String,
    content: String,
    stubbed: bool,
}

impl OkEntry {
    fn ownership_violation(&self, filed_under: &str) -> Option<String> {
        if self.module.is_empty() || self.module == filed_under {
            return None;
        }
        Some(nested_module_violation(
            &self.package,
            &self.module,
            filed_under,
        ))
    }
}

pub(crate) fn nested_module_violation(package: &str, provider: &str, declared: &str) -> String {
    format!(
        "`{}` comes from module `{}`, under the path of the declared module `{}`",
        package, provider, declared
    )
}

#[derive(Debug, Deserialize)]
struct ErrorEntry {
    package: String,
    kind: String,
    message: String,
}

/// A replacement's resolved version and the module path its `go.mod` declares.
pub struct ReplaceResolution {
    pub resolved_version: String,
    pub declared_module: String,
}

/// Information about a Go module from `go list -m -json`.
pub struct GoModuleInfo {
    pub path: String,
    pub version: String,
    pub dir: String,
}

/// A directory with a `go.mod` that `go` commands run against.
pub struct GoWorkspace<'a> {
    /// The dir with the `go.mod` that `go` commands run against.
    root: &'a Path,
    /// The typedef cache root, e.g. `<project>/target/.lisette/typedefs/lis@v0.1.7`.
    pub typedef_cache_dir: &'a Path,
    target: stdlib::Target,
}

impl<'a> GoWorkspace<'a> {
    pub fn new(root: &'a Path, typedef_cache_dir: &'a Path, target: stdlib::Target) -> Self {
        Self {
            root,
            typedef_cache_dir,
            target,
        }
    }

    /// Run a `go` subcommand and return its stdout on success.
    fn run_go(&self, args: &[&str]) -> Result<String, String> {
        let cmd_display = format!("go {}", args.join(" "));
        let output = go_cli::go_command(self.target)
            .args(args)
            .current_dir(self.root)
            .output()
            .map_err(|e| {
                go_cli::toolchain_failure_message()
                    .unwrap_or_else(|| format!("Failed to run `{}`: {}", cmd_display, e))
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stderr = stderr.trim();
            return Err(go_cli::toolchain_failure_for(stderr)
                .map(|failure| format!("{}. {}", failure.message, failure.hint))
                .unwrap_or_else(|| translate_go_error(args, stderr)));
        }

        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Download a Go module. Runs `go get {module}@{version}`.
    pub fn go_get(&self, module: GoModule) -> Result<(), String> {
        let target = format!("{}@{}", module.path, module.version);
        self.run_go(&["get", &target])?;
        Ok(())
    }

    /// Query a Go module's current graph version.
    pub fn query_version(&self, module: &str) -> Result<String, String> {
        let info = self.query_module(module)?;
        if info.version.is_empty() {
            return Err(format!("`go list -m -json {}` returned no version", module));
        }
        Ok(info.version)
    }

    /// Query a Go module's path, version, and local directory.
    ///
    /// ```text
    /// query_module("github.com/gorilla/mux")          // version from go.mod
    /// query_module("github.com/gorilla/mux@v1.8.0")   // specific version
    /// ```
    pub fn query_module(&self, query: &str) -> Result<GoModuleInfo, String> {
        let stdout = self.run_go(&["list", "-m", "-json", query])?;
        let value: serde_json::Value = serde_json::from_str(&stdout)
            .map_err(|e| format!("Failed to parse Go module JSON: {}", e))?;

        Ok(GoModuleInfo {
            path: value["Path"].as_str().unwrap_or("").to_string(),
            version: value["Version"].as_str().unwrap_or("").to_string(),
            dir: value["Dir"].as_str().unwrap_or("").to_string(),
        })
    }

    /// Resolve a module's `@latest` alias to a concrete version.
    ///
    /// Uses `-mod=mod` so Go is allowed to refresh `go.sum` if the proxy
    /// returns a version that matches the existing pin (a plain readonly
    /// `go list -m -json X@latest` errors with `updates to go.sum needed`
    /// in that case).
    pub fn query_latest_version(&self, module_path: &str) -> Result<String, String> {
        let target = format!("{}@latest", module_path);
        let stdout = self.run_go(&["list", "-mod=mod", "-m", "-json", &target])?;
        let value: serde_json::Value = serde_json::from_str(&stdout)
            .map_err(|e| format!("Failed to parse Go module JSON: {}", e))?;
        let version = value["Version"].as_str().unwrap_or("").to_string();
        if version.is_empty() {
            return Err(format!("`go list -m -json {}` returned no version", target));
        }
        Ok(version)
    }

    /// Resolve a replacement's exact version and the module path its `go.mod` declares.
    pub fn resolve_replace(
        &self,
        replacement_path: &str,
        query: &str,
    ) -> Result<ReplaceResolution, String> {
        let target = format!("{}@{}", replacement_path, query);
        let listed = self.run_go(&["list", "-mod=mod", "-m", "-json", &target])?;
        let listed: serde_json::Value = serde_json::from_str(&listed)
            .map_err(|e| format!("Failed to parse Go module JSON: {}", e))?;
        let resolved_version = listed["Version"].as_str().unwrap_or("").to_string();
        if resolved_version.is_empty() {
            return Err(format!("`go list -m -json {}` returned no version", target));
        }
        let go_mod = listed["GoMod"].as_str().unwrap_or("");
        if go_mod.is_empty() {
            return Err("Go did not report the replacement's go.mod path".to_string());
        }

        let edited = self.run_go(&["mod", "edit", "-json", go_mod])?;
        let edited: serde_json::Value = serde_json::from_str(&edited)
            .map_err(|e| format!("Failed to parse `go mod edit -json` output: {}", e))?;
        let declared_module = edited["Module"]["Path"].as_str().unwrap_or("").to_string();
        if declared_module.is_empty() {
            return Err("replacement `go.mod` has no `module` directive".to_string());
        }

        Ok(ReplaceResolution {
            resolved_version,
            declared_module,
        })
    }

    /// List all public packages in a Go module.
    ///
    /// Uses `-mod=mod` so the BFS reconcile can add newly-discovered transitives
    /// to `target/go.mod` while resolving the package list. Without it, deep
    /// graphs (otel, gRPC) hit `updates to go.mod needed; to update it: go mod
    /// tidy` mid-walk and abort the whole add.
    pub fn list_packages(&self, module_path: &str) -> Result<Vec<String>, String> {
        let pattern = format!("{}/...", module_path);
        let stdout = self.run_go(&["list", "-mod=mod", "-e", &pattern])?;
        let packages: Vec<String> = stdout
            .lines()
            .filter(|l| !l.is_empty())
            .filter(|l| {
                let relative = l.strip_prefix(module_path).unwrap_or(l);
                !relative.split('/').any(|segment| segment == "internal")
            })
            .map(|l| l.to_string())
            .collect();

        Ok(packages)
    }

    /// Find the Go module that provides a package path, as Go resolves it.
    ///
    /// Asks `go list -e -json` about the package. A path with no package (a
    /// module root without Go files) resolves only to the module with that
    /// exact path. Requires the module to be in the build graph.
    pub fn find_containing_module(&self, pkg_path: &str) -> Result<GoModuleInfo, String> {
        let stdout = self.run_go(&["list", "-e", "-json", pkg_path])?;
        let value: serde_json::Value = serde_json::from_str(&stdout)
            .map_err(|e| format!("Failed to parse Go package JSON: {}", e))?;
        let module = &value["Module"];
        if let Some(path) = module["Path"].as_str()
            && !path.is_empty()
        {
            return Ok(GoModuleInfo {
                path: path.to_string(),
                version: module["Version"].as_str().unwrap_or("").to_string(),
                dir: module["Dir"].as_str().unwrap_or("").to_string(),
            });
        }

        let error = value["Error"]["Err"].as_str().unwrap_or("");
        if !error.contains("ambiguous import")
            && let Ok(info) = self.query_module(pkg_path)
            && info.path == pkg_path
        {
            return Ok(info);
        }

        Err(if error.is_empty() {
            format!(
                "Could not find containing module for package `{}`",
                pkg_path
            )
        } else {
            error.trim().to_string()
        })
    }

    /// Build a `Command` invoking the bindgen binary with the given subcommand.
    /// Dev builds use the local `bindgen/bin/bindgen`; release builds shell out to
    /// `go run` against the version-pinned module.
    /// The tool runs here, so it is built for the host, and `-target` carries
    /// the typedefs' target instead.
    fn bindgen_command(&self, sub: &str) -> Command {
        let mut cmd = self.bindgen_tool(sub);
        cmd.args(["-target", &self.target.to_string()]);
        cmd
    }

    fn bindgen_tool(&self, sub: &str) -> Command {
        let mut cmd = if let Some(bin) = dev_bindgen_path() {
            let mut c = Command::new(bin);
            c.arg(sub);
            c
        } else {
            let bindgen_at_version = format!("{}@v{}", BINDGEN_GO_MODULE, BINDGEN_VERSION);
            let mut c = go_cli::go_command(stdlib::Target::host());
            if let Some(proxy) = module_cache_first_proxy() {
                c.env("GOPROXY", proxy);
            }
            c.args(["run", &bindgen_at_version, sub]);
            c
        };
        cmd.current_dir(self.root);
        cmd
    }

    /// Used by `lis bindgen <pkg>`, which supports local inputs like `./foo`
    /// that the batch path's `pkg.PkgPath` index would not match.
    pub fn run_bindgen(&self, package: &str) -> Result<String, String> {
        let mut cmd = self.bindgen_command("pkg");
        cmd.arg(package);

        let result = cmd
            .output()
            .map_err(|e| format!("Failed to run bindgen for `{}`: {}", package, e))?;

        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            return Err(format!(
                "Bindgen failed for `{}`: {}",
                package,
                stderr.trim()
            ));
        }

        String::from_utf8(result.stdout)
            .map_err(|e| format!("Bindgen produced invalid UTF-8 for `{}`: {}", package, e))
    }

    pub(crate) fn run_bindgen_batch(
        &self,
        package_paths: &[String],
        scope: BatchScope,
    ) -> Result<BatchManifest, String> {
        if package_paths.is_empty() {
            return Ok(BatchManifest {
                ok: Vec::new(),
                errors: Vec::new(),
            });
        }

        let mut command = self.bindgen_command("pkgs");

        if scope == BatchScope::Transitive {
            command.arg("-transitive");
        }

        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to spawn bindgen: {}", e))?;

        {
            let stdin = child
                .stdin
                .as_mut()
                .ok_or_else(|| "Failed to open bindgen stdin".to_string())?;
            for pkg in package_paths {
                writeln!(stdin, "{}", pkg)
                    .map_err(|e| format!("Failed to write package list to bindgen: {}", e))?;
            }
        }

        let output = child
            .wait_with_output()
            .map_err(|e| format!("Failed to wait for bindgen: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Bindgen failed: {}", stderr.trim()));
        }

        serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("Bindgen produced unparseable manifest: {}", e))
    }

    /// Reconcile a single package; returns stubbed packages so callers can warn.
    pub(crate) fn reconcile_package(
        &self,
        module: GoModule,
        package: &str,
    ) -> Result<Vec<String>, PackageFailure> {
        let failed = |message: String| PackageFailure {
            message,
            unsupported: false,
        };
        self.go_get(GoModule {
            path: package,
            version: module.version,
            replacement: None,
        })
        .map_err(failed)?;

        let manifest = self
            .run_bindgen_batch(&[package.to_string()], BatchScope::RequestedOnly)
            .map_err(failed)?;
        let outcome = self.apply_batch_manifest(&manifest, module);

        if !outcome.failures.is_empty() {
            return Err(PackageFailure {
                message: outcome.failures.join("\n"),
                unsupported: outcome.unsupported,
            });
        }

        Ok(outcome.stubbed)
    }

    /// Return every `go:` import listed in the cached `.d.lis`.
    pub fn imports_of(&self, module: GoModule, package: &str) -> Result<Vec<String>, String> {
        let pkg = GoPackage { module, package };
        let path = pkg.typedef_path(self.typedef_cache_dir, self.target);
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read cached typedef `{}`: {}", path.display(), e))?;
        Ok(extract_go_imports(&content))
    }

    /// Return every module that the public packages matching `patterns` reach
    /// on any target, plus their non-benign package errors.
    pub fn find_reachable_modules(
        &self,
        patterns: &[String],
        importer: Option<&str>,
    ) -> Result<ReachableModules, String> {
        let (packages, mut roots) = loop {
            let mut packages: HashMap<String, ListedPackage> = HashMap::new();
            let mut roots: Vec<String> = Vec::new();
            for package in self.list_dependencies(patterns)? {
                if !package.dep_only {
                    roots.push(package.import_path.clone());
                }
                packages.insert(package.import_path.clone(), package);
            }
            let go_mod = self.read_go_mod();
            self.add_imports_of_every_target(patterns, &mut packages, &mut roots)?;
            // A newly listed package can raise the version of a module listed before it.
            if self.read_go_mod() == go_mod {
                break (packages, roots);
            }
        };

        let unresolved_roots: Vec<UnresolvedImport> = roots
            .iter()
            .filter_map(|root| {
                let package = &packages[root];
                let (message, module_found) = match &package.module {
                    None => match &package.error {
                        Some(error) => (
                            translate_go_error(&[root], &error.err),
                            extract_missing_subpackage(&error.err).is_some(),
                        ),
                        None => (format!("No module provides `{}`", root), false),
                    },
                    Some(_) if patterns.contains(root) => {
                        let internal_root = deps::forbidden_internal_root(root, importer)?;
                        (
                            format!(
                                "`{}` is an `internal` package, and Go lets only code under `{}` import it",
                                root, internal_root
                            ),
                            true,
                        )
                    }
                    Some(_) => return None,
                };
                Some(UnresolvedImport {
                    package: root.clone(),
                    message,
                    module_found,
                })
            })
            .collect();

        let root_owners: Vec<(String, String)> = roots
            .iter()
            .filter_map(|root| {
                let module = packages[root].module.as_ref()?;
                Some((root.clone(), module.path.clone()))
            })
            .collect();

        roots.retain(|root| {
            let package = &packages[root];
            let owner = package.module.as_ref().map_or("", |module| &module.path);
            !is_internal_to(root, owner)
        });

        let mut package_errors: Vec<PackageError> = Vec::new();
        let mut modules: BTreeMap<String, ReachedModule> = BTreeMap::new();
        let mut unresolved: BTreeMap<String, UnresolvedTransitive> = BTreeMap::new();
        let mut visited: HashSet<&str> = HashSet::new();
        let mut queue: Vec<&str> = roots.iter().map(String::as_str).collect();

        while let Some(path) = queue.pop() {
            if !visited.insert(path) {
                continue;
            }
            let Some(package) = packages.get(path) else {
                continue;
            };
            record_package_errors(&mut package_errors, path, package);
            let Some(owner) = &package.module else {
                continue;
            };
            let reached = modules
                .entry(owner.path.clone())
                .or_insert_with(|| ReachedModule {
                    path: owner.path.clone(),
                    version: owner.version.clone(),
                    dependencies: BTreeSet::new(),
                });

            for import in &package.imports {
                let imported = packages.get(import);
                if !deps::is_third_party(import) {
                    if let Some(standard) = imported {
                        record_package_errors(&mut package_errors, import, standard);
                    }
                    continue;
                }
                let Some(module) = imported.and_then(|p| p.module.as_ref()) else {
                    let message = imported
                        .and_then(|p| p.error.as_ref())
                        .map(|e| e.err.clone())
                        .unwrap_or_else(|| "no module provides this package".to_string());
                    unresolved
                        .entry(import.clone())
                        .or_insert_with(|| UnresolvedTransitive {
                            import: import.clone(),
                            importer: path.to_string(),
                            message,
                        });
                    continue;
                };
                if module.path != owner.path {
                    reached.dependencies.insert(module.path.clone());
                }
                queue.push(import);
            }
        }

        Ok(ReachableModules {
            modules: modules.into_values().collect(),
            package_errors,
            unresolved: unresolved.into_values().collect(),
            unresolved_roots,
            root_owners,
        })
    }

    fn read_go_mod(&self) -> Option<String> {
        fs::read_to_string(self.root.join("go.mod")).ok()
    }

    fn list_dependencies(&self, patterns: &[String]) -> Result<Vec<ListedPackage>, String> {
        let mut args = vec!["list", "-mod=mod", "-e", "-deps", "-json"];
        args.extend(patterns.iter().map(String::as_str));
        let stdout = self.run_go(&args)?;
        serde_json::Deserializer::from_str(&stdout)
            .into_iter::<ListedPackage>()
            .map(|entry| {
                entry.map_err(|e| {
                    format!(
                        "Failed to parse `go list -deps -json {}` output: {}",
                        patterns.join(" "),
                        e
                    )
                })
            })
            .collect()
    }

    /// Add the imports that `go mod tidy` reads from files for other targets and tags.
    fn add_imports_of_every_target(
        &self,
        patterns: &[String],
        packages: &mut HashMap<String, ListedPackage>,
        roots: &mut Vec<String>,
    ) -> Result<(), String> {
        let mut modules = Vec::new();
        for pattern in patterns {
            if let Some(module) = pattern.strip_suffix("/...") {
                let dir = self.query_module(module)?.dir;
                if !dir.is_empty() {
                    modules.push(ScanLocation {
                        path: module.to_string(),
                        dir,
                    });
                }
            }
        }

        let new_roots: Vec<String> = self
            .scan_imports(&modules, &[])?
            .into_iter()
            .map(|scanned| scanned.path)
            .filter(|path| !packages.contains_key(path))
            .collect();
        self.list_new_packages(packages, &new_roots)?;
        roots.extend(
            new_roots
                .into_iter()
                .filter(|root| packages.contains_key(root)),
        );

        let mut scanned: HashSet<String> = HashSet::new();
        loop {
            let pending: Vec<ScanLocation> = packages
                .values()
                .filter(|package| package.module.is_some() && !package.dir.is_empty())
                .filter(|package| !scanned.contains(&package.import_path))
                .map(|package| ScanLocation {
                    path: package.import_path.clone(),
                    dir: package.dir.clone(),
                })
                .collect();
            if pending.is_empty() {
                return Ok(());
            }

            let mut missing: BTreeSet<String> = BTreeSet::new();
            for result in self.scan_imports(&[], &pending)? {
                scanned.insert(result.path.clone());
                missing.extend(
                    result
                        .imports
                        .iter()
                        .filter(|import| !packages.contains_key(*import))
                        .cloned(),
                );
                if let Some(package) = packages.get_mut(&result.path) {
                    package.add_scan(result);
                }
            }
            let missing: Vec<String> = missing.into_iter().collect();
            self.list_new_packages(packages, &missing)?;
        }
    }

    fn list_new_packages(
        &self,
        packages: &mut HashMap<String, ListedPackage>,
        paths: &[String],
    ) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        for package in self.list_dependencies(paths)? {
            packages
                .entry(package.import_path.clone())
                .or_insert(package);
        }
        Ok(())
    }

    fn scan_imports(
        &self,
        modules: &[ScanLocation],
        packages: &[ScanLocation],
    ) -> Result<Vec<ScannedPackage>, String> {
        if modules.is_empty() && packages.is_empty() {
            return Ok(Vec::new());
        }
        let request = serde_json::to_vec(&ScanRequest { modules, packages })
            .map_err(|e| format!("Failed to encode import scan request: {}", e))?;
        let mut child = self
            .bindgen_tool("imports")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to spawn bindgen: {}", e))?;
        child
            .stdin
            .take()
            .ok_or_else(|| "Failed to open bindgen stdin".to_string())?
            .write_all(&request)
            .map_err(|e| format!("Failed to write import scan request: {}", e))?;
        let output = child
            .wait_with_output()
            .map_err(|e| format!("Failed to wait for bindgen: {}", e))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Import scan failed: {}", stderr.trim()));
        }
        let response: ScanResponse = serde_json::from_slice(&output.stdout)
            .map_err(|e| format!("Bindgen produced an unparseable import scan: {}", e))?;
        Ok(response.packages)
    }

    pub fn read_go_mod_summary(&self, go_mod: &Path) -> Result<GoModSummary, String> {
        let go_mod_arg = go_mod.to_string_lossy();
        let stdout = self.run_go(&["mod", "edit", "-json", &go_mod_arg])?;
        let value: serde_json::Value = serde_json::from_str(&stdout)
            .map_err(|e| format!("Failed to parse `go mod edit -json` output: {}", e))?;

        let module_path = value["Module"]["Path"].as_str().unwrap_or("").to_string();
        if module_path.is_empty() {
            return Err(format!("`{}` has no `module` directive", go_mod.display()));
        }

        let mut directory_replaces = Vec::new();
        if let Some(replaces) = value["Replace"].as_array() {
            for entry in replaces {
                let old = entry["Old"]["Path"].as_str().unwrap_or("");
                let new = entry["New"]["Path"].as_str().unwrap_or("");
                let has_version = entry["New"]["Version"]
                    .as_str()
                    .is_some_and(|v| !v.is_empty());
                let is_directory = !has_version
                    && (new.starts_with("./")
                        || new.starts_with("../")
                        || Path::new(new).is_absolute());
                if is_directory && !old.is_empty() {
                    directory_replaces.push((old.to_string(), new.to_string()));
                }
            }
        }

        Ok(GoModSummary {
            module_path,
            directory_replaces,
        })
    }
}

pub struct GoModSummary {
    pub module_path: String,
    pub directory_replaces: Vec<(String, String)>,
}

pub struct ReachableModules {
    pub modules: Vec<ReachedModule>,
    pub package_errors: Vec<PackageError>,
    pub unresolved: Vec<UnresolvedTransitive>,
    pub unresolved_roots: Vec<UnresolvedImport>,
    pub root_owners: Vec<(String, String)>,
}

pub struct ReachedModule {
    pub path: String,
    pub version: String,
    pub dependencies: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ListedPackage {
    import_path: String,
    #[serde(default)]
    dir: String,
    #[serde(default)]
    dep_only: bool,
    module: Option<ListedModule>,
    #[serde(default)]
    imports: Vec<String>,
    error: Option<ListedError>,
    #[serde(default)]
    deps_errors: Vec<ListedError>,
}

impl ListedPackage {
    fn add_scan(&mut self, scan: ScannedPackage) {
        if let Some(err) = scan.error
            && self.error.is_none()
        {
            self.error = Some(ListedError { err });
        }
        for import in scan.imports {
            if !self.imports.contains(&import) {
                self.imports.push(import);
            }
        }
    }
}

#[derive(Serialize)]
struct ScanLocation {
    path: String,
    dir: String,
}

#[derive(Serialize)]
struct ScanRequest<'a> {
    modules: &'a [ScanLocation],
    packages: &'a [ScanLocation],
}

#[derive(Deserialize)]
struct ScanResponse {
    packages: Vec<ScannedPackage>,
}

#[derive(Deserialize)]
struct ScannedPackage {
    path: String,
    #[serde(default)]
    imports: Vec<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ListedModule {
    path: String,
    #[serde(default)]
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ListedError {
    err: String,
}

pub struct UnresolvedTransitive {
    pub import: String,
    pub importer: String,
    pub message: String,
}

pub struct PackageError {
    pub package: String,
    pub message: String,
}

pub struct UnresolvedImport {
    pub package: String,
    pub message: String,
    pub module_found: bool,
}

fn record_package_errors(errors: &mut Vec<PackageError>, path: &str, package: &ListedPackage) {
    for error in package.error.iter().chain(&package.deps_errors) {
        if !is_benign_package_error(&error.err)
            && !errors.iter().any(|known| known.message == error.err)
        {
            errors.push(PackageError {
                package: path.to_string(),
                message: error.err.clone(),
            });
        }
    }
}

fn is_benign_package_error(message: &str) -> bool {
    message.contains("build constraints exclude all Go files") || message.contains("no Go files in")
}

/// Translate raw `go` stderr into a one-line message for the common failure modes.
///
/// Falls back to the trimmed stderr verbatim if no pattern matches, so callers
/// never lose information.
fn is_internal_to(package: &str, module: &str) -> bool {
    let relative = package.strip_prefix(module).unwrap_or(package);
    relative.split('/').any(|segment| segment == "internal")
}

fn translate_go_error(args: &[&str], stderr: &str) -> String {
    let target = args
        .iter()
        .find(|a| {
            !a.starts_with('-')
                && **a != "get"
                && **a != "list"
                && **a != "-m"
                && **a != "-json"
                && **a != "-e"
        })
        .copied()
        .unwrap_or("");
    let module = target.rsplit_once('@').map(|(m, _)| m).unwrap_or(target);

    if stderr.contains("unknown revision") {
        return format!("Version not found for `{}`", target);
    }
    if stderr.contains("Repository not found") || stderr.contains("repository not found") {
        return format!("Module `{}` not found", module);
    }
    if stderr.contains("no matching versions for query") {
        return format!("No matching versions found for `{}`", target);
    }
    if let Some(corrected) = extract_post_v_path(stderr) {
        return format!(
            "`{}` is a v2+ Go module and requires the major-version suffix `{}` (try `{}@<version>`)",
            module, corrected, corrected
        );
    }
    if stderr.contains("module declares its path as") {
        if let Some((declared, required)) = extract_path_mismatch(stderr) {
            return format!(
                "Module path mismatch: `{}` was required, but the upstream module declares its path as `{}` (try `{}` instead). If `{}` is in your `lisette.toml`, fix it there.",
                required, declared, declared, required
            );
        }
        return format!(
            "Module path mismatch: `{}` does not match the module's declared path",
            module
        );
    }
    if stderr.contains("malformed module path") {
        return format!(
            "`{}` is not a valid module path. If this is a Go package import path, use the module root instead (e.g. `k8s.io/api`, not `k8s.io/api/core/v1`)",
            module
        );
    }
    if stderr.contains("errors parsing go.mod") {
        if let Some(culprit) = extract_invalid_pin(stderr) {
            return format!(
                "`lisette.toml` has an invalid Go version for `{}` (`{}`). Fix the pin and retry",
                culprit.0, culprit.1
            );
        }
        return "`lisette.toml` contains an invalid Go version. Fix the offending pin and retry"
            .to_string();
    }
    // Must precede the generic `invalid version` branch below; Go's
    // `invalid version control suffix` error string contains `invalid version`
    // as a substring and would otherwise hit the wrong branch.
    if stderr.contains("invalid version control suffix") {
        return format!(
            "`{}` is not a valid Go module path (do not include `.git` or other VCS suffixes)",
            module
        );
    }

    let target_version_error =
        !target.is_empty() && stderr.contains(&format!("{}: invalid version", target));

    if target_version_error {
        return format!(
            "Invalid Go module version in `{}` (must look like `v1.2.3`)",
            target
        );
    }
    if stderr.contains("invalid github.com import path") {
        if let Some(rest) = module.strip_prefix("github.com/")
            && !rest.contains('/')
        {
            return format!(
                "`{}` is missing the repository segment. Try `github.com/{}/<repo>`",
                module, rest
            );
        }
        return format!(
            "`{}` is not a valid github.com import path (github only allows letters, digits, and `.-_`)",
            module
        );
    }
    if let Some((found, missing)) = extract_missing_subpackage(stderr) {
        let v1_suffix_note = if missing.split('/').any(|segment| segment == "v1") {
            ". A v1 Go module does not use a `/v1` suffix (only v2+ require the major-version suffix)"
        } else {
            ""
        };
        return format!(
            "Module `{}` exists but does not contain package `{}`{}",
            found, missing, v1_suffix_note
        );
    }
    if stderr.contains("no required module provides package")
        || stderr.contains("cannot find module providing package")
    {
        return format!("No module provides package `{}`", module);
    }
    if stderr.contains("existing contents have changed since last read") {
        return "Another `lis add` is in progress against this project. Wait for it to finish and retry".to_string();
    }
    if stderr.contains("unable to access") || stderr.contains("requested URL returned error: 4") {
        return format!(
            "Module `{}` is unreachable (the host returned an error)",
            module
        );
    }
    if stderr.contains("module lookup disabled by GOPROXY") {
        return format!(
            "Module `{}` is not in the local cache and `GOPROXY=off` disables remote lookups. Unset `GOPROXY` or set it to a working proxy",
            module
        );
    }
    if stderr.contains("modules disabled by GO111MODULE") {
        return "`GO111MODULE=off` disables Go modules entirely. Unset `GO111MODULE` (Go modules are required by lisette)".to_string();
    }
    if stderr.contains("-insecure flag is no longer supported") {
        return "`-insecure` is no longer a valid Go flag. Remove it from `GOFLAGS` or set `GOINSECURE` instead".to_string();
    }
    if stderr.contains("unrecognized import path") {
        let offender = extract_unrecognized_path(stderr).unwrap_or(module.to_string());
        return format!(
            "`{}` is not a recognized Go module path. The host does not serve `go-import` metadata",
            offender
        );
    }
    if stderr.contains("updates to go.mod needed") {
        return format!(
            "Resolving `{}` requires updates to `target/go.mod` that lisette could not perform. Please file an issue",
            target
        );
    }

    let cmd_display = format!("go {}", args.join(" "));
    format!("`{}` failed: {}", cmd_display, stderr)
}

/// Pull `(module_path, version)` out of a `go.mod` parse error like
/// `require github.com/gorilla/mux: version "v999.999.999" invalid: ...`.
fn extract_invalid_pin(stderr: &str) -> Option<(String, String)> {
    let line = stderr
        .lines()
        .find(|l| l.contains("require ") && l.contains("version "))?;
    let after_require = line.split("require ").nth(1)?;
    let module = after_require.split(':').next()?.trim().to_string();
    let after_version = line.split("version \"").nth(1)?;
    let version = after_version.split('"').next()?.to_string();
    Some((module, version))
}

/// Pull the corrected module path out of a `go.mod has post-vN module path
/// "github.com/foo/bar/vN" at revision vN.x.y` error.
fn extract_post_v_path(stderr: &str) -> Option<String> {
    let after = stderr.split("post-v").nth(1)?;
    let after_quote = after.split("module path \"").nth(1)?;
    let path = after_quote.split('"').next()?;
    Some(path.to_string())
}

/// Pull `(declared, required)` out of a Go path-mismatch error:
///
/// ```text
/// module declares its path as: golang.org/x/example
///         but was required as: github.com/golang/example
/// ```
fn extract_path_mismatch(stderr: &str) -> Option<(String, String)> {
    let declared = stderr
        .lines()
        .find_map(|l| l.split("module declares its path as:").nth(1))?
        .trim()
        .to_string();
    let required = stderr
        .lines()
        .find_map(|l| l.split("but was required as:").nth(1))?
        .trim()
        .to_string();
    if declared.is_empty() || required.is_empty() {
        return None;
    }
    Some((declared, required))
}

/// Pull `X` out of `unrecognized import path "X"` (Go's quoted form) or
/// `X: unrecognized import path` (the colon-prefixed form).
fn extract_unrecognized_path(stderr: &str) -> Option<String> {
    if let Some(rest) = stderr.split("unrecognized import path \"").nth(1)
        && let Some(path) = rest.split('"').next()
        && !path.is_empty()
    {
        return Some(path.to_string());
    }
    let line = stderr
        .lines()
        .find(|l| l.contains(": unrecognized import path"))?;
    let path = line.split(": unrecognized import path").next()?.trim();
    if path.is_empty() {
        return None;
    }
    Some(path.trim_start_matches("go: ").to_string())
}

/// Pull `(found_module, missing_package)` out of a Go missing-subpackage error:
///
/// ```text
/// module github.com/gorilla/mux@v1.8.0 found, but does not contain package github.com/gorilla/mux/v1
/// ```
fn extract_missing_subpackage(stderr: &str) -> Option<(String, String)> {
    let after_module = stderr.split("module ").nth(1)?;
    let found = after_module
        .split('@')
        .next()
        .or_else(|| after_module.split(' ').next())?
        .trim()
        .to_string();
    let after_pkg = stderr.split("does not contain package ").nth(1)?;
    let missing = after_pkg
        .split(|c: char| c.is_whitespace())
        .next()?
        .to_string();
    if found.is_empty() || missing.is_empty() {
        return None;
    }
    Some((found, missing))
}

/// Per-package atomic: each `ok` entry is independently validated and written;
/// a failure on one entry does not roll back successes on the others.
#[derive(Debug, Default)]
pub(crate) struct BatchOutcome {
    pub(crate) stubbed: Vec<String>,
    pub(crate) failures: Vec<String>,
    pub(crate) unsupported: bool,
}

pub(crate) struct PackageFailure {
    pub(crate) message: String,
    pub(crate) unsupported: bool,
}

pub(crate) const NESTED_MODULE_HELP: &str = "Choose versions where the nested module provides the package, or remove the nested module from `lisette.toml`";

impl GoWorkspace<'_> {
    pub(crate) fn apply_batch_manifest(
        &self,
        manifest: &BatchManifest,
        module: GoModule,
    ) -> BatchOutcome {
        let mut outcome = BatchOutcome::default();

        for e in &manifest.errors {
            outcome
                .failures
                .push(format!("{}: {} ({})", e.package, e.message, e.kind));
        }

        for entry in &manifest.ok {
            if let Some(violation) = entry.ownership_violation(module.path) {
                outcome.failures.push(violation);
                outcome.unsupported = true;
                continue;
            }
            if let Err(msg) = validate_typedef_parses(&entry.package, &entry.content) {
                outcome.failures.push(msg);
                continue;
            }

            let pkg = GoPackage {
                module,
                package: &entry.package,
            };
            let pkg_typedef_path = pkg.typedef_path(self.typedef_cache_dir, self.target);

            if let Some(parent_dir) = pkg_typedef_path.parent()
                && let Err(e) = fs::create_dir_all(parent_dir)
            {
                outcome.failures.push(format!(
                    "Failed to create cache directory for `{}`: {}",
                    entry.package, e
                ));
                continue;
            }

            if let Err(e) = atomic_write(&pkg_typedef_path, &entry.content) {
                outcome.failures.push(format!(
                    "Failed to cache typedef for `{}`: {}",
                    entry.package, e
                ));
                continue;
            }

            if entry.stubbed {
                outcome.stubbed.push(entry.package.clone());
            }
        }

        outcome
    }

    /// Write each generated typedef to the cache under its own module, returning
    /// the count written, or `None` when Go takes a package from another module.
    pub(crate) fn cache_typedefs(
        &self,
        manifest: &BatchManifest,
        locator: &TypedefLocator,
    ) -> Option<usize> {
        let mut written = 0;
        let mut violated = false;

        for entry in &manifest.ok {
            let Some((module_path, version, replacement)) =
                locator.module_for_package(&entry.package)
            else {
                continue;
            };
            let violation = entry.ownership_violation(&module_path).is_some();
            if !violation && validate_typedef_parses(&entry.package, &entry.content).is_err() {
                continue;
            }

            let pkg = GoPackage {
                module: GoModule {
                    path: &module_path,
                    version: &version,
                    replacement: replacement
                        .as_ref()
                        .map(deps::ResolvedReplacement::as_target),
                },
                package: &entry.package,
            };
            let path = pkg.typedef_path(self.typedef_cache_dir, self.target);
            if violation {
                let _ = fs::remove_file(&path);
                violated = true;
                continue;
            }

            if let Some(parent) = path.parent()
                && fs::create_dir_all(parent).is_err()
            {
                continue;
            }
            if atomic_write(&path, &entry.content).is_ok() {
                written += 1;
                if matches!(replacement, Some(deps::ResolvedReplacement::Local)) {
                    locator.stamp_local_typedef(&path);
                }
            }
        }

        (!violated).then_some(written)
    }

    fn warm_stamp_path(&self) -> PathBuf {
        self.typedef_cache_dir
            .join(self.target.cache_segment())
            .join(".warm-stamp")
    }

    fn warm_stamp_matches(&self, content: &str) -> bool {
        fs::read_to_string(self.warm_stamp_path()).is_ok_and(|existing| existing == content)
    }

    pub(crate) fn invalidate_warm_stamp(&self) {
        let _ = fs::remove_file(self.warm_stamp_path());
    }

    fn write_warm_stamp(&self, content: &str) {
        let path = self.warm_stamp_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, content);
    }
}

/// Generate all needed Go typedefs in one pass before compiling, skipping when
/// the cache is already up to date. Best-effort, falling back to the lazy path.
fn warm_typedefs(
    project_root: &Path,
    workspace: &GoWorkspace<'_>,
    locator: &TypedefLocator,
) -> bool {
    if locator.go_dependencies().is_empty() {
        return false;
    }

    let src_dir = project_root.join("src");
    let Ok(scanned) = typedef_scan::scan_source_imports(&src_dir) else {
        return false;
    };

    // Local packages join the batch so bindgen sees an interface and its implementers together.
    let mut seen: HashSet<String> = HashSet::new();
    let mut roots: Vec<String> = scanned
        .non_blank()
        .filter(|pkg| locator.is_declared_go_dep(pkg))
        .filter(|pkg| seen.insert((*pkg).to_string()))
        .map(str::to_string)
        .collect();
    if roots.is_empty() {
        return false;
    }
    roots.sort();

    let stamp = warm_stamp_for(&roots, locator);
    if workspace.warm_stamp_matches(&stamp) {
        return false;
    }

    output::print_progress(&format!(
        "Generating typedefs for {} Go import(s)",
        roots.len()
    ));

    // Retry once to ride over a transient `go list` failure (else falls to lazy).
    for _ in 0..2 {
        let Ok(manifest) = workspace.run_bindgen_batch(&roots, BatchScope::Transitive) else {
            continue;
        };
        match workspace.cache_typedefs(&manifest, locator) {
            Some(written) if written > 0 => {
                workspace.write_warm_stamp(&stamp);
                return true;
            }
            Some(_) => {}
            None => return true,
        }
    }
    true
}

fn warm_stamp_for(roots: &[String], locator: &TypedefLocator) -> String {
    let deps: Vec<String> = locator
        .go_dependencies()
        .iter()
        .map(|(module, dep)| {
            let source = match dep {
                deps::GoDependency::Remote { version, .. } => version.clone(),
                deps::GoDependency::Replaced {
                    source: deps::ReplacementSource::Module { path, version },
                    ..
                } => format!("{}@{}", path, version),
                deps::GoDependency::Replaced {
                    source: deps::ReplacementSource::Local { path },
                    ..
                } => format!("local:{}", path),
            };
            format!("{} {}", module, source)
        })
        .collect();
    let local = locator.local_stamp_value().unwrap_or("");
    format!(
        "{}\n--\n{}\n--\n{}",
        roots.join("\n"),
        deps.join("\n"),
        local
    )
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let mut tmp_os = path.as_os_str().to_owned();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);

    fs::write(&tmp_path, content)
        .map_err(|e| format!("Failed to write `{}`: {}", tmp_path.display(), e))?;
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!(
            "Failed to rename `{}` to `{}`: {}",
            tmp_path.display(),
            path.display(),
            e
        )
    })?;
    Ok(())
}

fn validate_typedef_parses(pkg_path: &str, typedef: &str) -> Result<(), String> {
    let parse = Parser::lex_and_parse_file(typedef, 0);
    if !parse.has_errors() {
        return Ok(());
    }
    Err(format!(
        "Bindgen produced unparseable typedef for `{}`: {} parse error(s). First: {}",
        pkg_path,
        parse.errors.len(),
        parse.errors[0].message,
    ))
}

/// Every non-blank `go:` import in a typedef. Blank-aliased imports are
/// skipped since callers must not bindgen link-only packages.
pub(crate) fn extract_go_imports(typedef: &str) -> Vec<String> {
    let parse_result = Parser::lex_and_parse_file(typedef, 0);

    parse_result
        .ast
        .iter()
        .filter_map(|expr| match expr {
            Expression::PackageImport { name, alias, .. } => {
                if matches!(alias, Some(ImportAlias::Blank(_))) {
                    return None;
                }
                Some(strip_go_prefix(name)?.to_string())
            }
            _ => None,
        })
        .collect()
}

/// `Bindgen` impl backed by a `GoWorkspace`. The internal `Mutex<()>`
/// serializes intra-process threads; the target flock serializes processes.
#[derive(Debug)]
pub struct WorkspaceBindgen {
    target_dir: PathBuf,
    typedef_cache_dir: PathBuf,
    target: stdlib::Target,
    mutex: Mutex<()>,
    go_present: OnceLock<bool>,
    progress_emitted: AtomicBool,
    warm_tried: AtomicBool,
}

impl WorkspaceBindgen {
    pub fn new(target_dir: PathBuf, typedef_cache_dir: PathBuf, target: stdlib::Target) -> Self {
        Self {
            target_dir,
            typedef_cache_dir,
            target,
            mutex: Mutex::new(()),
            go_present: OnceLock::new(),
            progress_emitted: AtomicBool::new(false),
            warm_tried: AtomicBool::new(false),
        }
    }

    /// Run `warm_typedefs` at most once for this runner, so the lazy path does
    /// not repeat a warm that the same operation already tried.
    pub(crate) fn warm(&self, project_root: &Path, locator: &TypedefLocator) -> bool {
        if self.warm_tried.swap(true, Ordering::Relaxed) {
            return false;
        }
        let workspace = GoWorkspace::new(&self.target_dir, &self.typedef_cache_dir, self.target);
        warm_typedefs(project_root, &workspace, locator)
    }

    pub fn progress_emitted(&self) -> bool {
        self.progress_emitted.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Default)]
pub struct WorkspaceBindgenSetup;

impl BindgenSetup for WorkspaceBindgenSetup {
    fn for_project(
        &self,
        project_root: &Path,
        target: stdlib::Target,
    ) -> Result<BindgenSession, String> {
        let (manifest, _) = TypedefLocator::from_project_with_manifest(project_root, target)?;

        let target_dir = project_root.join("target");
        if target_dir.is_file() {
            return Err(format!(
                "`{}` exists but is a file, not a directory",
                target_dir.display()
            ));
        }
        fs::create_dir_all(&target_dir)
            .map_err(|e| format!("Failed to create `{}`: {}", target_dir.display(), e))?;

        let lock = lock::acquire_target_lock_quiet(&target_dir)?;

        let manifest_locator = TypedefLocator::new(
            manifest.go_dependencies().clone(),
            Some(project_root.to_path_buf()),
            target,
        );
        let go_directive = go_cli::project_go_directive(project_root);
        go_cli::write_go_mod(
            &target_dir,
            &manifest.project.name,
            &manifest_locator,
            &go_directive,
        )?;

        let typedef_cache_dir = deps::typedef_cache_dir(project_root);
        let bindgen: Arc<dyn Bindgen> =
            Arc::new(WorkspaceBindgen::new(target_dir, typedef_cache_dir, target));

        Ok(BindgenSession::new(bindgen, Box::new(lock)))
    }

    fn for_script(
        &self,
        source: &str,
        file: &Path,
    ) -> Result<(TypedefLocator, Option<deps::ScriptSession>), String> {
        let (locator, dir) = handlers::script_locator(
            source,
            file,
            ScriptResolveMode::Offline,
            stdlib::Target::host(),
        )?;
        let session = dir
            .map(|dir| lock::acquire_target_lock_quiet(&dir))
            .transpose()?
            .map(|lock| deps::ScriptSession::new(Box::new(lock)));
        Ok((locator, session))
    }
}

impl Bindgen for WorkspaceBindgen {
    fn run(&self, pkg: &GoPackage<'_>) -> Result<(), BindgenFailure> {
        let _guard = self.mutex.lock().unwrap_or_else(PoisonError::into_inner);

        let typedef_path = pkg.typedef_path(&self.typedef_cache_dir, self.target);
        if typedef_path.exists() {
            return Ok(());
        }

        if !*self.go_present.get_or_init(go_cli::is_go_present) {
            return Err(BindgenFailure::GoToolchainMissing);
        }

        let workspace = GoWorkspace::new(&self.target_dir, &self.typedef_cache_dir, self.target);

        if let Some(project_root) = self.target_dir.parent()
            && let Ok((_, locator)) =
                TypedefLocator::from_project_with_manifest(project_root, self.target)
        {
            self.warm(project_root, &locator);
            if typedef_path.exists() {
                self.progress_emitted.store(true, Ordering::Relaxed);
                return Ok(());
            }
        }

        output::print_progress(&format!("Generating typedef for {}", pkg.package));
        self.progress_emitted.store(true, Ordering::Relaxed);

        let module = GoModule {
            path: pkg.module.path,
            version: pkg.module.version,
            replacement: pkg.module.replacement,
        };

        match workspace.reconcile_package(module, pkg.package) {
            Ok(_stubs) => Ok(()),
            Err(failure) => {
                let hint = if failure.unsupported {
                    Some(NESTED_MODULE_HELP.to_string())
                } else {
                    self.local_child_remedy(&failure.message)
                };
                Err(BindgenFailure::InvocationFailed {
                    stderr: failure.message,
                    hint,
                })
            }
        }
    }
}

impl WorkspaceBindgen {
    fn local_child_remedy(&self, stderr: &str) -> Option<String> {
        let project_root = self.target_dir.parent()?;
        let manifest = deps::parse_manifest(project_root).ok()?;
        reconciliation::local_child_remedy(stderr, project_root, &self.target_dir, &manifest)
    }
}

#[cfg(debug_assertions)]
fn dev_bindgen_path() -> Option<PathBuf> {
    let path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bindgen/bin/bindgen"
    ));
    path.canonicalize().ok()
}

#[cfg(not(debug_assertions))]
fn dev_bindgen_path() -> Option<PathBuf> {
    None
}

fn module_cache_first_proxy() -> Option<&'static str> {
    static PROXY: OnceLock<Option<String>> = OnceLock::new();
    PROXY
        .get_or_init(|| {
            let output = go_cli::go_command(stdlib::Target::host())
                .args(["env", "GOMODCACHE", "GOPROXY"])
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            let stdout = String::from_utf8(output.stdout).ok()?;
            let mut lines = stdout.lines();
            let module_cache = lines.next()?.trim();
            let user_proxy = lines.next()?.trim();
            module_cache_proxy(module_cache, user_proxy)
        })
        .as_deref()
}

fn module_cache_proxy(module_cache: &str, user_proxy: &str) -> Option<String> {
    if module_cache.is_empty() {
        return None;
    }
    let download = Path::new(module_cache).join("cache").join("download");
    let entry = file_uri(&download.to_string_lossy());
    Some(format!("{entry}|{user_proxy}"))
}

fn file_uri(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut uri = String::from(if path.starts_with("//") {
        "file:"
    } else if path.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers;
    use deps::GoModule;
    use std::fs as stdfs;

    const MODULE_PATH: &str = "github.com/example/mod";
    const MODULE_VERSION: &str = "v1.0.0";

    fn module() -> GoModule<'static> {
        GoModule {
            path: MODULE_PATH,
            version: MODULE_VERSION,
            replacement: None,
        }
    }

    #[test]
    fn module_cache_proxy_puts_the_download_cache_before_the_user_proxy() {
        assert_eq!(
            module_cache_proxy("/home/me/go/pkg/mod", "off").as_deref(),
            Some("file:///home/me/go/pkg/mod/cache/download|off")
        );
        assert_eq!(
            module_cache_proxy("/home/me/go/pkg/mod", "https://proxy.golang.org,direct").as_deref(),
            Some("file:///home/me/go/pkg/mod/cache/download|https://proxy.golang.org,direct")
        );
        assert_eq!(module_cache_proxy("", "off"), None);
    }

    #[test]
    fn missing_package_names_the_v1_suffix_only_for_a_v1_path() {
        assert_eq!(
            translate_go_error(
                &["github.com/gorilla/mux/v1"],
                "module github.com/gorilla/mux@latest found (v1.8.1), but does not contain package github.com/gorilla/mux/v1"
            ),
            "Module `github.com/gorilla/mux` exists but does not contain package `github.com/gorilla/mux/v1`. A v1 Go module does not use a `/v1` suffix (only v2+ require the major-version suffix)"
        );
        assert_eq!(
            translate_go_error(
                &["github.com/gorilla/mux/nope"],
                "module github.com/gorilla/mux@latest found (v1.8.1), but does not contain package github.com/gorilla/mux/nope"
            ),
            "Module `github.com/gorilla/mux` exists but does not contain package `github.com/gorilla/mux/nope`"
        );
    }

    #[test]
    fn file_uri_escapes_the_module_cache_path() {
        assert_eq!(
            file_uri("/Users/a b/go%/mod,x"),
            "file:///Users/a%20b/go%25/mod%2Cx"
        );
        assert_eq!(
            file_uri("C:\\Users\\me\\go\\pkg\\mod"),
            "file:///C:/Users/me/go/pkg/mod"
        );
        assert_eq!(
            file_uri("\\\\server\\share\\go\\pkg\\mod"),
            "file://server/share/go/pkg/mod"
        );
    }

    #[test]
    fn a_dependency_free_script_gets_no_build_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("main.lis");
        stdfs::write(&file, "import \"go:fmt\"\n").unwrap();

        let (_, dir) = WorkspaceBindgenSetup
            .for_script("import \"go:fmt\"\n", &file)
            .unwrap();

        assert!(dir.is_none());
        assert!(!handlers::script_build_dir(&file).exists());
    }

    fn valid_typedef() -> String {
        "// Generated\nimport \"go:fmt\"\n".to_string()
    }

    fn invalid_typedef() -> String {
        "this is not a valid Lisette file ::: !!!".to_string()
    }

    fn ok(pkg: &str, content: String, stubbed: bool) -> OkEntry {
        OkEntry {
            package: pkg.to_string(),
            module: String::new(),
            content,
            stubbed,
        }
    }

    fn err(pkg: &str, kind: &str, msg: &str) -> ErrorEntry {
        ErrorEntry {
            package: pkg.to_string(),
            kind: kind.to_string(),
            message: msg.to_string(),
        }
    }

    fn test_target() -> stdlib::Target {
        stdlib::Target::new("linux", "amd64")
    }

    fn workspace_for(cache_dir: &Path) -> GoWorkspace<'_> {
        GoWorkspace::new(cache_dir, cache_dir, test_target())
    }

    fn cache_path_for(cache_dir: &Path, pkg: &str) -> PathBuf {
        let go_pkg = GoPackage {
            module: module(),
            package: pkg,
        };
        go_pkg.typedef_path(cache_dir, test_target())
    }

    #[test]
    fn all_ok_writes_every_package() {
        let tmp = tempfile::tempdir().unwrap();
        let pkgs = vec![
            MODULE_PATH.to_string(),
            format!("{}/sub1", MODULE_PATH),
            format!("{}/sub2", MODULE_PATH),
        ];
        let manifest = BatchManifest {
            ok: pkgs.iter().map(|p| ok(p, valid_typedef(), false)).collect(),
            errors: vec![],
        };

        let outcome = workspace_for(tmp.path()).apply_batch_manifest(&manifest, module());

        assert!(outcome.failures.is_empty());
        assert!(outcome.stubbed.is_empty());
        for pkg in &pkgs {
            assert!(
                cache_path_for(tmp.path(), pkg).exists(),
                "{} not written",
                pkg
            );
        }
    }

    #[test]
    fn manifest_errors_do_not_block_ok_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = BatchManifest {
            ok: vec![ok(&format!("{}/sub1", MODULE_PATH), valid_typedef(), false)],
            errors: vec![err(
                &format!("{}/broken", MODULE_PATH),
                "list_error",
                "build constraints exclude all Go files",
            )],
        };

        let outcome = workspace_for(tmp.path()).apply_batch_manifest(&manifest, module());

        assert_eq!(outcome.failures.len(), 1);
        assert!(outcome.failures[0].contains("broken"));
        assert!(outcome.failures[0].contains("list_error"));
        assert!(cache_path_for(tmp.path(), &format!("{}/sub1", MODULE_PATH)).exists());
        assert!(!cache_path_for(tmp.path(), &format!("{}/broken", MODULE_PATH)).exists());
    }

    #[test]
    fn validation_failure_skips_only_the_bad_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = BatchManifest {
            ok: vec![
                ok(&format!("{}/good1", MODULE_PATH), valid_typedef(), false),
                ok(&format!("{}/bad", MODULE_PATH), invalid_typedef(), false),
                ok(&format!("{}/good2", MODULE_PATH), valid_typedef(), false),
            ],
            errors: vec![],
        };

        let outcome = workspace_for(tmp.path()).apply_batch_manifest(&manifest, module());

        assert_eq!(outcome.failures.len(), 1);
        assert!(outcome.failures[0].contains("bad"));
        assert!(cache_path_for(tmp.path(), &format!("{}/good1", MODULE_PATH)).exists());
        assert!(cache_path_for(tmp.path(), &format!("{}/good2", MODULE_PATH)).exists());
        assert!(!cache_path_for(tmp.path(), &format!("{}/bad", MODULE_PATH)).exists());
    }

    #[test]
    fn stubbed_entries_are_written_and_listed() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = BatchManifest {
            ok: vec![
                ok(&format!("{}/normal", MODULE_PATH), valid_typedef(), false),
                ok(&format!("{}/stub", MODULE_PATH), valid_typedef(), true),
            ],
            errors: vec![],
        };

        let outcome = workspace_for(tmp.path()).apply_batch_manifest(&manifest, module());

        assert!(outcome.failures.is_empty());
        assert_eq!(outcome.stubbed, vec![format!("{}/stub", MODULE_PATH)]);
        assert!(cache_path_for(tmp.path(), &format!("{}/normal", MODULE_PATH)).exists());
        assert!(cache_path_for(tmp.path(), &format!("{}/stub", MODULE_PATH)).exists());
    }

    #[test]
    fn empty_manifest_is_a_noop() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = BatchManifest {
            ok: vec![],
            errors: vec![],
        };

        let outcome = workspace_for(tmp.path()).apply_batch_manifest(&manifest, module());

        assert!(outcome.stubbed.is_empty());
        assert!(outcome.failures.is_empty());
        let entries: Vec<_> = stdfs::read_dir(tmp.path()).unwrap().collect();
        assert!(entries.is_empty());
    }
}
