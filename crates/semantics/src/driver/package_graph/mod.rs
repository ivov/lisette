pub mod kahn;

use crate::driver::package_graph::imports::{
    ImportContext, check_dependency_blocks, classify_file_imports, classify_scanned_imports,
    process_file_imports,
};
use crate::driver::package_graph::scan::batch_scan_packages;
use rustc_hash::{FxHashMap, FxHashSet};

use deps::TypedefLocator;
use syntax::ast::Span;
use syntax::program::{File, FileImport, PackageId, is_go_import};

use crate::input::loader as semantics_loader;
use crate::input::loader::{Loader, ParseMode};
use crate::input::{AnalysisScope, ProjectKind};
use crate::model::store::{ENTRY_PACKAGE_ID, Store};
use diagnostics::LocalSink;
use std::hash::Hash;
use std::mem;
use syntax::program;

pub(crate) mod imports;
mod scan;
#[cfg(test)]
mod tests;

pub fn root_import_target(name: &str, importer: &str, kind: ProjectKind) -> Option<&'static str> {
    (name == semantics_loader::ROOT_IMPORT
        && kind == ProjectKind::Library
        && semantics_loader::is_external_test_package(importer))
    .then_some(ENTRY_PACKAGE_ID)
}

/// Production imports take precedence when the same package is also used by tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum DependencyKind {
    TestOnly,
    Production,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ImportUse {
    LinkOnly,
    Referenced,
}

#[derive(Debug, Clone, Copy)]
struct Dependency {
    kind: DependencyKind,
    usage: ImportUse,
    span: Span,
}

impl Dependency {
    fn merge(&mut self, other: Self) {
        self.kind = self.kind.max(other.kind);
        self.usage = self.usage.max(other.usage);
    }
}

/// One canonical classification for every direct package dependency.
#[derive(Debug, Default)]
pub struct DependencyGraph {
    edges: FxHashMap<PackageId, FxHashMap<PackageId, Dependency>>,
}

impl DependencyGraph {
    pub fn reverse_dependency_closure(&self, package_id: &str) -> FxHashSet<PackageId> {
        let mut importers: FxHashMap<&str, Vec<&str>> = FxHashMap::default();
        for (package, dependencies) in &self.edges {
            for dependency in dependencies.keys() {
                importers
                    .entry(dependency.as_str())
                    .or_default()
                    .push(package.as_str());
            }
        }
        let mut result = FxHashSet::default();
        let mut pending = vec![package_id];
        while let Some(package) = pending.pop() {
            if result.insert(PackageId::from(package))
                && let Some(dependents) = importers.get(package)
            {
                pending.extend(dependents);
            }
        }
        result
    }

    pub fn contains_package(&self, package_id: &str) -> bool {
        self.edges.contains_key(package_id)
    }

    pub fn contains_dependency(&self, package_id: &str, dependency: &str) -> bool {
        self.edges
            .get(package_id)
            .is_some_and(|dependencies| dependencies.contains_key(dependency))
    }

    pub fn contains_production_dependency(&self, package_id: &str, dependency: &str) -> bool {
        matches!(
            self.edges
                .get(package_id)
                .and_then(|dependencies| dependencies.get(dependency))
                .map(|dependency| dependency.kind),
            Some(DependencyKind::Production)
        )
    }

    pub(crate) fn packages(&self) -> impl Iterator<Item = &PackageId> {
        self.edges.keys()
    }

    pub(crate) fn dependencies(&self, package_id: &str) -> impl Iterator<Item = &PackageId> {
        self.edges
            .get(package_id)
            .into_iter()
            .flat_map(FxHashMap::keys)
    }

    pub(crate) fn imports(&self, package_id: &str) -> impl Iterator<Item = (&PackageId, Span)> {
        self.edges
            .get(package_id)
            .into_iter()
            .flat_map(|dependencies| {
                dependencies
                    .iter()
                    .map(|(package_id, dependency)| (package_id, dependency.span))
            })
    }

    pub(crate) fn production_dependencies(
        &self,
        package_id: &str,
    ) -> impl Iterator<Item = &PackageId> {
        self.edges
            .get(package_id)
            .into_iter()
            .flat_map(|dependencies| {
                dependencies.iter().filter_map(|(package_id, dependency)| {
                    (dependency.kind == DependencyKind::Production).then_some(package_id)
                })
            })
    }

    pub(crate) fn import_span(&self, package_id: &str) -> Option<Span> {
        self.edges
            .values()
            .filter_map(|dependencies| dependencies.get(package_id))
            .map(|dependency| dependency.span)
            .min_by_key(|span| (span.file_id, span.byte_offset))
    }

    pub(crate) fn is_link_only_package(&self, package_id: &str) -> bool {
        let mut uses = self
            .edges
            .values()
            .filter_map(|dependencies| dependencies.get(package_id))
            .map(|dependency| dependency.usage);
        matches!(uses.next(), Some(ImportUse::LinkOnly))
            && uses.all(|usage| usage == ImportUse::LinkOnly)
    }

    fn insert(&mut self, package_id: PackageId, dependencies: FxHashMap<PackageId, Dependency>) {
        self.edges.insert(package_id, dependencies);
    }
}

impl<T> From<FxHashMap<T, FxHashSet<T>>> for DependencyGraph
where
    T: Eq + Hash + Into<PackageId>,
{
    fn from(edges: FxHashMap<T, FxHashSet<T>>) -> Self {
        Self {
            edges: edges
                .into_iter()
                .map(|(package_id, dependencies)| {
                    let dependencies = dependencies
                        .into_iter()
                        .map(|dependency| {
                            (
                                dependency.into(),
                                Dependency {
                                    kind: DependencyKind::Production,
                                    usage: ImportUse::Referenced,
                                    span: Span::dummy(),
                                },
                            )
                        })
                        .collect();
                    (package_id.into(), dependencies)
                })
                .collect(),
        }
    }
}

/// A package file read and scanned for imports, but not yet parsed.
#[derive(Debug)]
pub struct ScannedFile {
    pub file_id: u32,
    pub name: String,
    pub display_path: String,
    pub source: String,
    pub imports: Vec<FileImport>,
}

impl ScannedFile {
    pub fn is_d_lis(&self) -> bool {
        semantics_loader::is_typedef_file(&self.name)
    }

    pub fn is_test(&self) -> bool {
        program::is_test_file(&self.name)
    }

    pub fn parse(self, package_id: &str, mode: ParseMode) -> (File, Vec<syntax::ParseError>) {
        let result = mode.parse(&self.source, self.file_id);
        File::from_parse(
            self.file_id,
            package_id,
            self.name,
            self.display_path,
            self.source,
            result,
        )
    }
}

#[derive(Debug)]
pub struct PackageGraphResult {
    pub order: Vec<PackageId>,
    pub cycles: Vec<kahn::Cycle>,
    pub files: FxHashMap<PackageId, Vec<ScannedFile>>,
    pub dependencies: DependencyGraph,
    /// Reachable from the primary roots, snapshotted before `additional` runs.
    pub primary_reachable: FxHashSet<PackageId>,
}

/// `primary` defines the target. `additional` widens what is analyzed.
#[derive(Debug, Default)]
pub struct Roots {
    pub primary: Vec<PackageId>,
    pub additional: Vec<PackageId>,
}

pub struct PackageGraphOptions<'a> {
    pub loader: Option<&'a dyn Loader>,
    pub sink: &'a LocalSink,
    pub scope: &'a AnalysisScope,
    pub locator: &'a TypedefLocator,
    pub include_tests: bool,
    pub project_kind: ProjectKind,
}

pub fn build_package_graph(
    store: &mut Store,
    roots: Roots,
    options: PackageGraphOptions<'_>,
) -> PackageGraphResult {
    let Roots {
        primary,
        additional,
    } = roots;
    let PackageGraphOptions {
        loader,
        sink,
        scope,
        locator,
        include_tests,
        project_kind,
    } = options;
    let mut builder = GraphBuilder {
        store,
        loader,
        sink,
        scope,
        locator,
        include_tests,
        project_kind,
        dependencies: DependencyGraph::default(),
        visited: FxHashSet::default(),
        files: FxHashMap::default(),
        import_spans: FxHashMap::default(),
    };
    builder.visit(primary);
    let primary_reachable = builder.visited.clone();
    builder.visit(additional);
    builder.finish(primary_reachable)
}

struct GraphBuilder<'a> {
    store: &'a mut Store,
    loader: Option<&'a dyn Loader>,
    sink: &'a LocalSink,
    scope: &'a AnalysisScope,
    locator: &'a TypedefLocator,
    include_tests: bool,
    project_kind: ProjectKind,
    dependencies: DependencyGraph,
    visited: FxHashSet<PackageId>,
    files: FxHashMap<PackageId, Vec<ScannedFile>>,
    import_spans: FxHashMap<PackageId, Span>,
}

impl<'a> GraphBuilder<'a> {
    fn visit(&mut self, mut to_visit: Vec<PackageId>) {
        while !to_visit.is_empty() {
            let drained: Vec<PackageId> = mem::take(&mut to_visit);
            let mut batch: Vec<PackageId> = Vec::with_capacity(drained.len());
            for package_id in drained {
                if self.visited.insert(package_id.clone()) {
                    batch.push(package_id);
                }
            }
            if batch.is_empty() {
                continue;
            }

            batch.sort();

            let mut scanned = batch_scan_packages(
                &batch,
                self.store,
                self.loader,
                self.sink,
                self.include_tests,
                self.scope.has_project_root(),
            );

            for package_id in &batch {
                let package_files = scanned.remove(package_id).unwrap_or_default();
                let stored = self.store.get_package(package_id);
                let file_imports = if !package_files.is_empty() {
                    classify_scanned_imports(&package_files)
                } else if let Some(package) = stored {
                    classify_file_imports(package.files.values())
                } else {
                    Vec::new()
                };

                let sources: Vec<(u32, &str)> = if !package_files.is_empty() {
                    package_files
                        .iter()
                        .map(|file| (file.file_id, file.source.as_str()))
                        .collect()
                } else {
                    stored
                        .into_iter()
                        .flat_map(|package| package.files.values())
                        .map(|file| (file.id, file.source.as_str()))
                        .collect()
                };
                check_dependency_blocks(&sources, self.scope, self.sink);
                let root_has_production = self
                    .files
                    .get(ENTRY_PACKAGE_ID)
                    .is_some_and(|files| files.iter().any(|f| !f.is_test() && !f.is_d_lis()))
                    || self
                        .store
                        .get_package(ENTRY_PACKAGE_ID)
                        .is_some_and(|m| m.files.values().any(|f| !f.is_test()));
                let imports = process_file_imports(
                    file_imports,
                    ImportContext {
                        sink: self.sink,
                        scope: self.scope,
                        root_has_production,
                        importer: package_id,
                        project_kind: self.project_kind,
                        locator: self.locator,
                    },
                );

                let has_production_file = package_files.iter().any(|file| !file.is_test());
                let package_exists = has_production_file
                    || self.store.has(package_id)
                    || is_go_import(package_id)
                    || (self.scope.has_project_root()
                        && semantics_loader::is_external_test_package(package_id));

                if !package_exists {
                    if let Some(span) = self.import_spans.get(package_id) {
                        let reason = self.missing_package_reason(package_id);
                        self.sink
                            .push(diagnostics::package_graph::package_not_found(
                                package_id, *span, reason,
                            ));
                    }
                    continue;
                }

                self.files.insert(package_id.clone(), package_files);

                for (import, dependency) in &imports {
                    if !self.visited.contains(import) {
                        to_visit.push(import.clone());
                    }
                    self.import_spans
                        .entry(import.clone())
                        .or_insert(dependency.span);
                }

                self.dependencies.insert(package_id.clone(), imports);
            }
        }
    }

    fn missing_package_reason(
        &self,
        package_id: &PackageId,
    ) -> diagnostics::package_graph::MissingPackageReason {
        let is_go_stdlib =
            stdlib::get_go_stdlib_typedef(package_id, self.locator.target()).is_some();

        let src_prefix_hint = package_id
            .strip_prefix("src/")
            .filter(|stripped| {
                self.loader
                    .is_some_and(|fs| !fs.scan_folder(stripped).is_empty())
            })
            .map(String::from);

        if let Some(stripped) = src_prefix_hint {
            diagnostics::package_graph::MissingPackageReason::UnnecessarySrcPrefix(stripped)
        } else if is_go_stdlib {
            diagnostics::package_graph::MissingPackageReason::GoStandardLibrary
        } else if let Some(unit) = self.scope.script_unit() {
            diagnostics::package_graph::MissingPackageReason::Script {
                inside_project: unit.inside_project,
            }
        } else {
            diagnostics::package_graph::MissingPackageReason::NotFound
        }
    }

    fn finish(self, primary_reachable: FxHashSet<PackageId>) -> PackageGraphResult {
        let (order, cycles) = kahn::topological_sort(&self.dependencies);

        PackageGraphResult {
            order,
            cycles,
            files: self.files,
            dependencies: self.dependencies,
            primary_reachable,
        }
    }
}
