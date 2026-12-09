use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::module_path;
use crate::package_kind::{ModuleKind, is_third_party};
use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor};
use std::fmt;
use std::str;
use std::str::Utf8Error;
use toml_edit::de as toml_de;

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub project: Project,
    toolchain: Option<Toolchain>,
    #[serde(default)]
    dependencies: Dependencies,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Toolchain {
    pub lis: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Dependencies {
    #[serde(default)]
    pub go: BTreeMap<String, GoDependency>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GoDependency {
    Remote {
        version: String,
        via: Option<Vec<String>>,
    },
    Replaced {
        source: ReplacementSource,
        via: Option<Vec<String>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReplacementSource {
    Module { path: String, version: String },
    Local { path: String },
}

impl GoDependency {
    pub fn via(&self) -> Option<&[String]> {
        match self {
            GoDependency::Remote { via, .. } | GoDependency::Replaced { via, .. } => via.as_deref(),
        }
    }

    pub fn with_via(&self, via: Option<Vec<String>>) -> GoDependency {
        match self {
            GoDependency::Remote { version, .. } => GoDependency::Remote {
                version: version.clone(),
                via,
            },
            GoDependency::Replaced { source, .. } => GoDependency::Replaced {
                source: source.clone(),
                via,
            },
        }
    }
}

impl<'de> Deserialize<'de> for GoDependency {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(GoDependencyVisitor)
    }
}

struct GoDependencyVisitor;

impl<'de> Visitor<'de> for GoDependencyVisitor {
    type Value = GoDependency;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(
            "a version string, or a table with exactly one of `version`, `replacement`, or `path` (and optional `via`)",
        )
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<GoDependency, E> {
        Ok(GoDependency::Remote {
            version: v.to_string(),
            via: None,
        })
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<GoDependency, M::Error> {
        let mut version: Option<String> = None;
        let mut replacement: Option<String> = None;
        let mut path: Option<String> = None;
        let mut via: Option<Vec<String>> = None;

        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "version" => version = Some(map.next_value()?),
                "replacement" => replacement = Some(map.next_value()?),
                "path" => path = Some(map.next_value()?),
                "via" => via = Some(map.next_value()?),
                other => {
                    return Err(de::Error::unknown_field(
                        other,
                        &["version", "replacement", "path", "via"],
                    ));
                }
            }
        }

        match (version, replacement, path) {
            (Some(version), None, None) => Ok(GoDependency::Remote { version, via }),
            (None, Some(replacement), None) => {
                let (path, version) = split_replacement(&replacement).map_err(de::Error::custom)?;
                Ok(GoDependency::Replaced {
                    source: ReplacementSource::Module { path, version },
                    via,
                })
            }
            (None, None, Some(path)) => Ok(GoDependency::Replaced {
                source: ReplacementSource::Local { path },
                via,
            }),
            (None, None, None) => Err(de::Error::custom(
                "a Go dependency table needs `version`, `replacement`, or `path`",
            )),
            _ => Err(de::Error::custom(
                "a Go dependency sets exactly one of `version`, `replacement`, or `path`",
            )),
        }
    }
}

fn split_replacement(replacement: &str) -> Result<(String, String), String> {
    let err = || {
        format!(
            "`replacement` must be of the form `<module-path>@<version>`, got `{}`",
            replacement
        )
    };

    let (path, version) = replacement.rsplit_once('@').ok_or_else(err)?;
    if path.is_empty() || version.is_empty() {
        return Err(err());
    }
    Ok((path.to_string(), version.to_string()))
}

impl Manifest {
    pub fn go_dependencies(&self) -> &BTreeMap<String, GoDependency> {
        &self.dependencies.go
    }
}

pub fn find_project_root(start: &Path) -> Option<PathBuf> {
    let mut current = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };

    loop {
        if current.join("lisette.toml").is_file() {
            return Some(current);
        }
        if !current.pop() {
            return None;
        }
    }
}

pub fn parse_manifest(project_root: &Path) -> Result<Manifest, String> {
    let project_toml_path = project_root.join("lisette.toml");

    let bytes = fs::read(&project_toml_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            format!("No `lisette.toml` manifest in `{}`", project_root.display())
        } else {
            format!(
                "Cannot read `lisette.toml` manifest in `{}`: {}",
                project_root.display(),
                error
            )
        }
    })?;

    let content =
        strip_bom_to_str(&bytes).map_err(|e| format!("Invalid `lisette.toml` manifest: {}", e))?;

    let manifest: Manifest = toml_de::from_str(content)
        .map_err(|e| format!("Invalid `lisette.toml` manifest: {}", e))?;
    validate_go_dependency_paths(&manifest)?;
    Ok(manifest)
}

fn validate_go_dependency_paths(manifest: &Manifest) -> Result<(), String> {
    for (key, dependency) in manifest.go_dependencies() {
        if let GoDependency::Replaced { source, .. } = dependency {
            if !is_third_party(key) {
                return Err(match source {
                    ReplacementSource::Module { .. } => format!(
                        "`{}` in `[dependencies.go]` has a `replace` but is not a third-party module path (its first path segment needs a dot)",
                        key
                    ),
                    ReplacementSource::Local { .. } => format!(
                        "`{}` in `[dependencies.go]` has a local `path` but no dot in its first path segment; lisette reads dotless paths as Go standard library packages, so a local module needs a dotted module path like `example.com/{}` (a lisette limitation, not a Go rule)",
                        key, key
                    ),
                });
            }
            if let ReplacementSource::Module { path, .. } = source
                && !is_third_party(path)
            {
                return Err(format!(
                    "the `replace` target `{}` for `{}` is not a third-party module path",
                    path, key
                ));
            }
        }

        module_path::check_module_path(key).map_err(|reason| {
            format!(
                "`{}` in `[dependencies.go]` is not a Go module path: {}",
                key, reason
            )
        })?;

        if let GoDependency::Replaced {
            source: ReplacementSource::Module { path, .. },
            ..
        } = dependency
        {
            module_path::check_module_path(path).map_err(|reason| {
                format!(
                    "the `replace` target `{}` for `{}` is not a Go module path: {}",
                    path, key, reason
                )
            })?;
        }
    }
    Ok(())
}

pub fn validate_project_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("project name is empty".to_string());
    }
    if name.starts_with('/') || name.ends_with('/') || name.contains("//") {
        return Err(format!(
            "`{}` has an empty path element (no leading, trailing, or doubled `/`)",
            name
        ));
    }
    for element in name.split('/') {
        if let Some(bad) = element
            .chars()
            .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '~')))
        {
            return Err(format!(
                "`{}` contains `{}`, which is not allowed in a project name (only ASCII letters, digits, `.-_~`, and `/` between path elements)",
                name, bad
            ));
        }
    }
    Ok(())
}

pub fn check_toolchain_version(manifest: &Manifest) -> Result<(), String> {
    let Some(ref toolchain) = manifest.toolchain else {
        return Ok(());
    };

    let running = env!("CARGO_PKG_VERSION");
    if running != toolchain.lis {
        return Err(format!(
            "Toolchain mismatch: `lisette.toml` pins lis {} but running lis {}",
            toolchain.lis, running,
        ));
    }

    Ok(())
}

const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

fn strip_bom_to_str(bytes: &[u8]) -> Result<&str, Utf8Error> {
    let body = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    str::from_utf8(body)
}

struct ManifestEncoding {
    had_bom: bool,
    had_crlf: bool,
}

fn open_manifest(path: &Path) -> Result<(ManifestEncoding, toml_edit::DocumentMut), String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed to read `lisette.toml`: {}", e))?;
    let had_bom = bytes.starts_with(UTF8_BOM);
    let content =
        strip_bom_to_str(&bytes).map_err(|e| format!("Failed to read `lisette.toml`: {}", e))?;
    let had_crlf = content.contains("\r\n");
    let manifest: toml_edit::DocumentMut = content
        .parse()
        .map_err(|e| format!("Failed to parse `lisette.toml`: {}", e))?;
    Ok((ManifestEncoding { had_bom, had_crlf }, manifest))
}

fn save_manifest(
    path: &Path,
    encoding: &ManifestEncoding,
    manifest: &toml_edit::DocumentMut,
) -> Result<(), String> {
    let mut serialized = manifest.to_string();
    if encoding.had_crlf {
        serialized = serialized.replace('\n', "\r\n");
    }
    if encoding.had_bom {
        let mut out = Vec::with_capacity(UTF8_BOM.len() + serialized.len());
        out.extend_from_slice(UTF8_BOM);
        out.extend_from_slice(serialized.as_bytes());
        fs::write(path, out)
    } else {
        fs::write(path, serialized)
    }
    .map_err(|e| format!("Failed to write `lisette.toml`: {}", e))
}

pub struct ManifestDocument {
    path: PathBuf,
    encoding: ManifestEncoding,
    pub document: toml_edit::DocumentMut,
}

impl ManifestDocument {
    pub fn open(project_root: &Path) -> Result<Self, String> {
        let path = project_root.join("lisette.toml");
        let (encoding, document) = open_manifest(&path)?;
        Ok(Self {
            path,
            encoding,
            document,
        })
    }

    pub fn save(&self) -> Result<(), String> {
        save_manifest(&self.path, &self.encoding, &self.document)
    }
}

pub fn go_dependencies_of_document(
    document: &toml_edit::DocumentMut,
) -> Result<BTreeMap<String, GoDependency>, String> {
    let Some(go) = document
        .get("dependencies")
        .and_then(|dependencies| dependencies.get("go"))
    else {
        return Ok(BTreeMap::new());
    };

    let mut wrapped = toml_edit::DocumentMut::new();
    wrapped.insert("go", go.clone());
    toml_de::from_document::<GoTable>(wrapped)
        .map(|table| table.go)
        .map_err(|error| format!("Invalid `[dependencies.go]`: {}", error.message()))
}

#[derive(Deserialize)]
struct GoTable {
    go: BTreeMap<String, GoDependency>,
}

pub fn upsert_go_dependency(
    project_root: &Path,
    module_path: &str,
    dependency: &GoDependency,
) -> Result<(), String> {
    let mut manifest = ManifestDocument::open(project_root)?;
    upsert_into_document(&mut manifest.document, module_path, dependency)?;
    manifest.save()
}

pub fn upsert_into_document(
    manifest: &mut toml_edit::DocumentMut,
    module_path: &str,
    dependency: &GoDependency,
) -> Result<(), String> {
    match ModuleKind::of(module_path) {
        ModuleKind::Prelude => {
            return Err(format!(
                "`{module_path}` is the Lisette prelude, which every project has built in"
            ));
        }
        ModuleKind::Declarable => {}
    }
    let go = ensure_go_deps_table(manifest)?;

    let via = dependency.via().map(|via_list| {
        let mut sorted = via_list.to_vec();
        sorted.sort();
        sorted.dedup();
        sorted
    });

    match dependency {
        GoDependency::Remote { version, .. } => match via {
            Some(via_list) => {
                let mut inline = toml_edit::InlineTable::new();
                inline.insert("version", version.as_str().into());
                inline.insert("via", via_array(&via_list));
                go.insert(
                    module_path,
                    toml_edit::value(toml_edit::Value::InlineTable(inline)),
                );
            }
            None => {
                go.insert(module_path, toml_edit::value(version.as_str()));
            }
        },
        GoDependency::Replaced { source, .. } => {
            let mut inline = toml_edit::InlineTable::new();
            match source {
                ReplacementSource::Module { path, version } => {
                    inline.insert(
                        "replacement",
                        format!("{}@{}", path, version).as_str().into(),
                    );
                }
                ReplacementSource::Local { path } => {
                    inline.insert("path", path.as_str().into());
                }
            }
            if let Some(via_list) = via {
                inline.insert("via", via_array(&via_list));
            }
            go.insert(
                module_path,
                toml_edit::value(toml_edit::Value::InlineTable(inline)),
            );
        }
    }

    Ok(())
}

fn via_array(via_list: &[String]) -> toml_edit::Value {
    let mut arr = toml_edit::Array::new();
    for v in via_list {
        arr.push(v.as_str());
    }
    toml_edit::Value::Array(arr)
}

pub fn remove_from_document(manifest: &mut toml_edit::DocumentMut, module_path: &str) {
    if let Some(go_dependencies) = manifest
        .get_mut("dependencies")
        .and_then(|d| d.as_table_mut())
        && let Some(go) = go_dependencies.get_mut("go").and_then(|g| g.as_table_mut())
    {
        go.remove(module_path);
    }
}

pub struct TrimmedVia {
    pub module_path: String,
    pub removed_parents: Vec<String>,
}

struct ResolveReport {
    promoted: Vec<String>,
    removed: Vec<String>,
}

fn trim_dead_via_in(
    document: &mut toml_edit::DocumentMut,
    live_dependencies: &BTreeMap<String, GoDependency>,
) -> Result<Vec<TrimmedVia>, String> {
    let live_paths: HashSet<&str> = live_dependencies.keys().map(|s| s.as_str()).collect();

    let mut trimmed = Vec::new();

    for (dependency_path, dependency) in live_dependencies {
        let Some(via) = dependency.via() else {
            continue;
        };

        let removed_parents: Vec<String> = via
            .iter()
            .filter(|parent| !live_paths.contains(parent.as_str()))
            .cloned()
            .collect();

        if removed_parents.is_empty() {
            continue;
        }

        let mut canonical: Vec<String> = via
            .iter()
            .filter(|parent| live_paths.contains(parent.as_str()))
            .cloned()
            .collect();
        canonical.sort();
        canonical.dedup();

        upsert_into_document(
            document,
            dependency_path,
            &dependency.with_via(Some(canonical)),
        )?;
        trimmed.push(TrimmedVia {
            module_path: dependency_path.clone(),
            removed_parents,
        });
    }

    Ok(trimmed)
}

fn resolve_empty_via_in(
    document: &mut toml_edit::DocumentMut,
    live_dependencies: &BTreeMap<String, GoDependency>,
    imported_packages: &[String],
) -> Result<ResolveReport, String> {
    let matched = imported_modules(live_dependencies, imported_packages);

    let mut promoted = Vec::new();
    let mut removed = Vec::new();

    for (dependency_path, dependency) in live_dependencies {
        let Some(via) = dependency.via() else {
            continue;
        };
        if !via.is_empty() {
            continue;
        }

        if matched.contains(dependency_path.as_str()) {
            upsert_into_document(document, dependency_path, &dependency.with_via(None))?;
            promoted.push(dependency_path.clone());
        } else {
            remove_from_document(document, dependency_path);
            removed.push(dependency_path.clone());
        }
    }

    Ok(ResolveReport { promoted, removed })
}

#[derive(Default)]
pub struct ViaChanges {
    pub trimmed: Vec<TrimmedVia>,
    pub promoted: Vec<String>,
    pub demoted: Vec<String>,
    pub removed: Vec<String>,
}

impl ViaChanges {
    pub fn is_empty(&self) -> bool {
        self.trimmed.is_empty()
            && self.promoted.is_empty()
            && self.demoted.is_empty()
            && self.removed.is_empty()
    }

    pub fn extend(&mut self, other: Self) {
        self.trimmed.extend(other.trimmed);
        self.promoted.extend(other.promoted);
        self.demoted.extend(other.demoted);
        self.removed.extend(other.removed);
    }
}

pub fn finalize_via(
    document: &mut toml_edit::DocumentMut,
    imported_packages: &[String],
) -> Result<ViaChanges, String> {
    let mut changes = ViaChanges::default();

    loop {
        let trimmed = trim_dead_via_in(document, &go_dependencies_of_document(document)?)?;
        let report = resolve_empty_via_in(
            document,
            &go_dependencies_of_document(document)?,
            imported_packages,
        )?;

        let changed =
            !trimmed.is_empty() || !report.promoted.is_empty() || !report.removed.is_empty();
        changes.trimmed.extend(trimmed);
        changes.promoted.extend(report.promoted);
        changes.removed.extend(report.removed);

        if !changed {
            return Ok(changes);
        }
    }
}

pub fn remove_unreachable(
    document: &mut toml_edit::DocumentMut,
    imported_packages: &[String],
) -> Result<ViaChanges, String> {
    let go_dependencies = go_dependencies_of_document(document)?;
    let imported = imported_modules(&go_dependencies, imported_packages);

    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();
    for (module_path, dependency) in &go_dependencies {
        for parent in dependency.via().unwrap_or_default() {
            children
                .entry(parent.as_str())
                .or_default()
                .push(module_path.as_str());
        }
    }

    let mut queue: Vec<&str> = go_dependencies
        .iter()
        .filter(|(module_path, dependency)| {
            dependency.via().is_none() || imported.contains(module_path.as_str())
        })
        .map(|(module_path, _)| module_path.as_str())
        .collect();
    let mut live: HashSet<&str> = queue.iter().copied().collect();
    while let Some(module_path) = queue.pop() {
        for child in children.get(module_path).into_iter().flatten() {
            if live.insert(child) {
                queue.push(child);
            }
        }
    }

    let mut changes = ViaChanges::default();
    for (module_path, dependency) in &go_dependencies {
        if !live.contains(module_path.as_str()) {
            remove_from_document(document, module_path);
            changes.removed.push(module_path.clone());
            continue;
        }
        let Some(via) = dependency.via() else {
            continue;
        };

        let (live_parents, removed_parents): (Vec<String>, Vec<String>) = via
            .iter()
            .cloned()
            .partition(|parent| live.contains(parent.as_str()));
        if live_parents.is_empty() {
            upsert_into_document(document, module_path, &dependency.with_via(None))?;
            changes.promoted.push(module_path.clone());
        } else if !removed_parents.is_empty() {
            upsert_into_document(
                document,
                module_path,
                &dependency.with_via(Some(live_parents)),
            )?;

            changes.trimmed.push(TrimmedVia {
                module_path: module_path.clone(),
                removed_parents,
            });
        }
    }

    Ok(changes)
}

pub fn remove_unused_direct(
    document: &mut toml_edit::DocumentMut,
    imported_packages: &[String],
    parents_by_module: &HashMap<String, Vec<String>>,
) -> Result<ViaChanges, String> {
    let go_dependencies = go_dependencies_of_document(document)?;
    let imported = imported_modules(&go_dependencies, imported_packages);

    let mut changes = ViaChanges::default();
    for (module_path, dependency) in &go_dependencies {
        if dependency.via().is_some() || imported.contains(module_path.as_str()) {
            continue;
        }
        match parents_by_module.get(module_path) {
            Some(parents) => {
                upsert_into_document(
                    document,
                    module_path,
                    &dependency.with_via(Some(parents.clone())),
                )?;

                changes.demoted.push(module_path.clone());
            }
            None => {
                remove_from_document(document, module_path);
                changes.removed.push(module_path.clone());
            }
        }
    }

    Ok(changes)
}

fn imported_modules<'a>(
    go_dependencies: &'a BTreeMap<String, GoDependency>,
    imported_packages: &[String],
) -> HashSet<&'a str> {
    imported_packages
        .iter()
        .filter_map(|package| find_module_for_package(go_dependencies, package))
        .map(|(module_path, _)| module_path)
        .collect()
}

fn is_package_under(package_path: &str, module_path: &str) -> bool {
    package_path == module_path
        || (package_path.starts_with(module_path)
            && package_path.as_bytes().get(module_path.len()) == Some(&b'/'))
}

pub fn find_module_for_package<'a>(
    go_dependencies: &'a BTreeMap<String, GoDependency>,
    package_path: &str,
) -> Option<(&'a str, &'a GoDependency)> {
    let mut best: Option<(&str, &GoDependency)> = None;
    for (module_path, dependency) in go_dependencies {
        if is_package_under(package_path, module_path)
            && best
                .as_ref()
                .is_none_or(|(prev, _)| module_path.len() > prev.len())
        {
            best = Some((module_path.as_str(), dependency));
        }
    }
    best
}

fn ensure_go_deps_table(
    manifest: &mut toml_edit::DocumentMut,
) -> Result<&mut toml_edit::Table, String> {
    if manifest.get("dependencies").is_none() {
        let mut table = toml_edit::Table::new();
        table.set_implicit(true);
        manifest.insert("dependencies", toml_edit::Item::Table(table));
    }
    let go_dependencies = manifest["dependencies"]
        .as_table_mut()
        .ok_or("Invalid `lisette.toml`: `dependencies` is not a table")?;
    if go_dependencies.get("go").is_none() {
        go_dependencies.insert("go", toml_edit::Item::Table(toml_edit::Table::new()));
    }
    go_dependencies["go"]
        .as_table_mut()
        .ok_or_else(|| "Invalid `lisette.toml`: `dependencies.go` is not a table".to_string())
}
