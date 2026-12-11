use rustc_hash::FxHashMap;
use std::cmp::Ordering;
use std::fs::{read_dir, read_to_string};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockWriteGuard};

use crate::protocol::Url;
use semantics::{DiscoveredPackages, FileContent, Files, Loader, is_production_package_file};

use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::paths::{
    ENTRY_PACKAGE_ID, package_id_to_dir, source_package_dir, uri_to_package_file,
};
use crate::workspace::project::ProjectConfig;
use syntax::program::SourceFileKind;
use syntax::program::is_test_file;

pub(crate) struct ProjectState {
    loader: RwLock<OverlayLoader>,
}

pub(crate) struct ProjectAnalysis {
    pub(crate) config: ProjectConfig,
    pub(crate) entry_dir: PathBuf,
    pub(crate) external_test: bool,
    pub(crate) loader: AnalysisLoader,
}

impl ProjectState {
    pub(crate) fn new(config: ProjectConfig) -> Self {
        Self {
            loader: RwLock::new(OverlayLoader::new(config)),
        }
    }

    fn loader(&self) -> RwLockWriteGuard<'_, OverlayLoader> {
        self.loader.write().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn update_overlay(&self, uri: &Url, content: String) {
        let mut project = self.loader();
        let Some((package_id, filename, external_test)) = uri_to_package_file(&project.config, uri)
        else {
            return;
        };
        project.set_overlay(external_test, &package_id, &filename, content);
    }

    pub(crate) fn remove_overlay(&self, uri: &Url) -> bool {
        let mut project = self.loader();
        let Some((package_id, filename, external_test)) = uri_to_package_file(&project.config, uri)
        else {
            return false;
        };
        project.remove_overlay(external_test, &package_id, &filename);
        true
    }

    pub(crate) fn config(&self) -> ProjectConfig {
        self.loader().config.clone()
    }

    pub(crate) fn for_key(&self, key: &AnalysisKey) -> Option<ProjectAnalysis> {
        let project = self.loader();
        let (entry_dir, external_test_root, external_test) = match key {
            AnalysisKey::Package {
                external_test: true,
                package_id,
                ..
            } => (
                source_package_dir(&project.config, ENTRY_PACKAGE_ID),
                Some(package_id.clone()),
                true,
            ),
            AnalysisKey::Package {
                external_test: false,
                package_id,
                ..
            } => (source_package_dir(&project.config, package_id), None, false),
            AnalysisKey::Document { uri } => {
                let dir = uri
                    .to_file_path()
                    .ok()
                    .and_then(|path| path.parent().map(Path::to_path_buf))?;
                (dir, None, false)
            }
        };

        Some(ProjectAnalysis {
            config: project.config.clone(),
            entry_dir: entry_dir.clone(),
            external_test,
            loader: project.for_analysis(entry_dir, external_test_root),
        })
    }
}

struct OverlayLoader {
    config: ProjectConfig,
    overlays: Arc<Overlays>,
}

#[derive(Clone, Default)]
struct Overlays {
    production: FxHashMap<String, FxHashMap<String, String>>,
    external_tests: FxHashMap<String, FxHashMap<String, String>>,
}

impl Overlays {
    fn packages(&self, external_test: bool) -> &FxHashMap<String, FxHashMap<String, String>> {
        if external_test {
            &self.external_tests
        } else {
            &self.production
        }
    }

    fn packages_mut(
        &mut self,
        external_test: bool,
    ) -> &mut FxHashMap<String, FxHashMap<String, String>> {
        if external_test {
            &mut self.external_tests
        } else {
            &mut self.production
        }
    }
}

impl OverlayLoader {
    pub(crate) fn new(config: ProjectConfig) -> Self {
        Self {
            config,
            overlays: Arc::default(),
        }
    }

    pub(crate) fn set_overlay(
        &mut self,
        external_test: bool,
        package_id: &str,
        filename: &str,
        content: String,
    ) {
        Arc::make_mut(&mut self.overlays)
            .packages_mut(external_test)
            .entry(package_id.to_string())
            .or_default()
            .insert(filename.to_string(), content);
    }

    pub(crate) fn remove_overlay(&mut self, external_test: bool, package_id: &str, filename: &str) {
        let overlays = Arc::make_mut(&mut self.overlays).packages_mut(external_test);
        let Some(files) = overlays.get_mut(package_id) else {
            return;
        };
        files.remove(filename);
        if files.is_empty() {
            overlays.remove(package_id);
        }
    }

    fn for_analysis(
        &self,
        entry_package_path: PathBuf,
        external_test_root: Option<String>,
    ) -> AnalysisLoader {
        AnalysisLoader {
            config: self.config.clone(),
            overlays: Arc::clone(&self.overlays),
            entry_package_path,
            external_test_root,
            captured: None,
        }
    }
}

#[derive(Clone)]
pub(crate) struct AnalysisLoader {
    config: ProjectConfig,
    overlays: Arc<Overlays>,
    entry_package_path: PathBuf,
    external_test_root: Option<String>,
    captured: Option<Arc<FxHashMap<PathBuf, Files>>>,
}

impl AnalysisLoader {
    pub(crate) fn set_overlay(&mut self, uri: &Url, content: String) {
        let Some((package_id, filename, external_test)) = uri_to_package_file(&self.config, uri)
        else {
            return;
        };
        Arc::make_mut(&mut self.overlays)
            .packages_mut(external_test)
            .entry(package_id)
            .or_default()
            .insert(filename, content);
    }

    pub(crate) fn capture_project(&self) -> io::Result<Self> {
        let mut captured: FxHashMap<PathBuf, Files> = FxHashMap::default();
        let production = self
            .overlays
            .production
            .iter()
            .map(|(package, files)| (source_package_dir(&self.config, package), files));
        let external_tests = self
            .overlays
            .external_tests
            .iter()
            .map(|(package, files)| (self.config.root().join(package), files));
        for (directory, files) in production.chain(external_tests) {
            captured
                .entry(directory)
                .or_default()
                .extend(files.iter().map(overlay_file));
        }
        for root in [self.config.source_root(), self.config.root().join("tests")] {
            match root.try_exists() {
                Ok(false) => {}
                Ok(true) => capture_directory(&root, &mut captured, &mut Vec::new())?,
                Err(error) => return Err(error),
            }
        }
        Ok(Self {
            captured: Some(Arc::new(captured)),
            ..self.clone()
        })
    }

    pub(crate) fn project_keys(&self) -> io::Result<Vec<AnalysisKey>> {
        let mut keys = Vec::new();
        let Some(captured) = &self.captured else {
            return Ok(keys);
        };
        #[expect(clippy::iter_over_hash_type)]
        for (directory, files) in captured.iter() {
            let Some(name) = files.keys().next() else {
                continue;
            };
            let path = directory.join(name);
            let uri = Url::from_file_path(&path).map_err(|error| {
                io::Error::other(format!(
                    "Cannot identify the project source file `{}`: {}",
                    path.display(),
                    error
                ))
            })?;
            let (package_id, _, external_test) = uri_to_package_file(&self.config, &uri)
                .ok_or_else(|| io::Error::other("Cannot identify a project package"))?;
            let has_tests = files.keys().any(|name| is_test_file(name));
            let included = if external_test {
                has_tests
            } else {
                files.keys().any(|name| is_production_package_file(name))
                    || (has_tests && files.keys().any(|name| !is_test_file(name)))
            };
            if included {
                keys.push(AnalysisKey::Package {
                    project_root: self.config.root().to_path_buf(),
                    external_test,
                    package_id,
                });
            }
        }
        keys.sort_by(|left, right| match (left, right) {
            (
                AnalysisKey::Package {
                    package_id: left, ..
                },
                AnalysisKey::Package {
                    package_id: right, ..
                },
            ) => left.cmp(right),
            _ => Ordering::Equal,
        });
        Ok(keys)
    }

    pub(crate) fn focus(&self, key: &AnalysisKey) -> Option<ProjectAnalysis> {
        let AnalysisKey::Package {
            package_id,
            external_test,
            ..
        } = key
        else {
            return None;
        };
        let entry_dir = source_package_dir(
            &self.config,
            if *external_test {
                ENTRY_PACKAGE_ID
            } else {
                package_id
            },
        );
        Some(ProjectAnalysis {
            config: self.config.clone(),
            entry_dir: entry_dir.clone(),
            external_test: *external_test,
            loader: Self {
                entry_package_path: entry_dir,
                external_test_root: external_test.then(|| package_id.clone()),
                ..self.clone()
            },
        })
    }

    pub(crate) fn captured_files(&self) -> impl Iterator<Item = (&PathBuf, &Files)> {
        self.captured.iter().flat_map(|captured| captured.iter())
    }

    pub(crate) fn captured_source(&self, path: &Path) -> Option<&str> {
        self.captured
            .as_ref()?
            .get(path.parent()?)?
            .get(path.file_name()?.to_str()?)
            .map(|file| file.source.as_str())
    }

    pub(crate) fn unchanged(&self) -> io::Result<bool> {
        let current = self.capture_project()?;
        Ok(
            self.captured_files().count() == current.captured_files().count()
                && self.captured_files().all(|(directory, files)| {
                    current
                        .captured
                        .as_ref()
                        .and_then(|captured| captured.get(directory))
                        .is_some_and(|now| same_files(files, now))
                }),
        )
    }

    fn package_path(&self, package_id: &str) -> PathBuf {
        if package_id == ENTRY_PACKAGE_ID {
            self.entry_package_path.clone()
        } else {
            package_id_to_dir(&self.config, package_id)
        }
    }

    fn derive_package_id(&self, path: &Path) -> Option<String> {
        let source_root = self.config.source_root();
        if path == source_root {
            Some(ENTRY_PACKAGE_ID.to_string())
        } else {
            path.strip_prefix(source_root)
                .ok()
                .and_then(|p| p.to_str())
                .map(|s| s.to_string())
        }
    }
}

impl Loader for AnalysisLoader {
    fn scan_folder(&self, package_id: &str) -> Files {
        let folder_path = self.package_path(package_id);
        if let Some(captured) = &self.captured {
            return captured.get(&folder_path).cloned().unwrap_or_default();
        }
        let mut files = FxHashMap::default();

        for entry in read_dir(&folder_path).into_iter().flatten().flatten() {
            let path = entry.path();
            if let Some(filename) = path.file_name().and_then(|name| name.to_str())
                && SourceFileKind::of(filename).is_lis()
                && let Ok(content) = read_to_string(&path)
            {
                files.insert(
                    filename.to_string(),
                    FileContent::new(content, filename.to_string()),
                );
            }
        }

        let overlay_key = if package_id == ENTRY_PACKAGE_ID {
            self.derive_package_id(&self.entry_package_path)
                .map(|id| (false, id))
        } else {
            let external = self.external_test_root.as_deref() == Some(package_id);
            Some((external, package_id.to_string()))
        };

        if let Some((external_test, overlay_package)) = overlay_key
            && let Some(overlays) = self
                .overlays
                .packages(external_test)
                .get(overlay_package.as_str())
        {
            #[expect(clippy::iter_over_hash_type)]
            for (filename, content) in overlays {
                files.insert(
                    filename.clone(),
                    FileContent::new(content.clone(), filename.clone()),
                );
            }
        }

        files
    }

    fn discover_packages(&self) -> DiscoveredPackages {
        let mut discovered = DiscoveredPackages::default();
        discovered.add_production(ENTRY_PACKAGE_ID.to_string(), false);
        if let Some(package_id) = &self.external_test_root {
            discovered.add_test_root(package_id.clone());
        }
        discovered
    }
}

fn capture_directory(
    directory: &Path,
    captured: &mut FxHashMap<PathBuf, Files>,
    ancestors: &mut Vec<PathBuf>,
) -> io::Result<()> {
    let canonical = directory.canonicalize()?;
    if ancestors.contains(&canonical) {
        return Err(io::Error::other(
            "Source directories contain a symlink cycle",
        ));
    }
    ancestors.push(canonical);
    for entry in read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            if !path.join("lisette.toml").is_file() {
                capture_directory(&path, captured, ancestors)?;
            }
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| SourceFileKind::of(name).is_lis())
        {
            let name = entry.file_name().into_string().map_err(|name| {
                io::Error::other(format!(
                    "Source filename `{}` is not valid UTF-8",
                    name.to_string_lossy()
                ))
            })?;
            if captured
                .get(directory)
                .is_some_and(|files| files.contains_key(&name))
            {
                continue;
            }
            let source = read_to_string(&path)?;
            captured
                .entry(directory.to_path_buf())
                .or_default()
                .insert(name.clone(), FileContent::new(source, name));
        }
    }
    ancestors.pop();
    Ok(())
}

fn overlay_file((name, source): (&String, &String)) -> (String, FileContent) {
    (name.clone(), FileContent::new(source.clone(), name.clone()))
}

fn same_files(before: &Files, now: &Files) -> bool {
    before.len() == now.len()
        && before.iter().all(|(name, file)| {
            now.get(name)
                .is_some_and(|current| current.source == file.source)
        })
}
