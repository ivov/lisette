use diagnostics::resolve;
use semantics::{external_test_file_rejection, is_typedef_file};
use std::path::Path;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use crate::protocol::*;

use deps::TypedefLocator;
use diagnostics::LisetteDiagnostic;
use semantics::analyze;
use semantics::{
    Analysis, AnalysisScope, AnalyzeInput, Cancellation, CompilePhase, EntryFile, ProjectKind,
    RecoverTarget,
};

use crate::protocol::position::LineIndex;
use crate::runtime::clock::Instant;
use crate::runtime::heap;
use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::loader::ProjectAnalysis;
use crate::workspace::packages::PackageResolver;
use crate::workspace::paths;
use crate::workspace::paths::uri_to_package_file;
use crate::workspace::snapshot::AnalysisSnapshot;
use crate::workspace::state::{SharedState, Workspace};
use semantics::ExternalTestFileRejection;
use std::fs;
use syntax::program::SourceFileKind;

pub(crate) enum AnalysisError {
    Diagnostics(Vec<Diagnostic>),
    Superseded,
}

struct BuildInput {
    project: ProjectAnalysis,
    entry: Option<(String, String)>,
    uri: Option<Url>,
    prepare_dependencies: bool,
}

fn entry_parse_errors(analysis: &Analysis) -> Vec<Diagnostic> {
    let line_index = LineIndex::new(
        analysis
            .emit_input
            .files
            .get(&0)
            .map(|file| file.source.as_str())
            .unwrap_or_default(),
    );
    analysis
        .errors()
        .iter()
        .map(|diagnostic| convert_diagnostic(diagnostic, &line_index, None))
        .collect()
}

#[expect(clippy::print_stderr)]
fn log_cache_write_failures(analysis: &Analysis) {
    for failure in &analysis.cache_write_failures {
        eprintln!(
            "warning: failed to write cache for {}: {}",
            failure.package_id, failure.error
        );
    }
}

fn push_setup_errors(
    analysis: &mut Analysis,
    manifest_error: Option<String>,
    script_error: Option<String>,
    bindgen_error: Option<String>,
) {
    if let Some(message) = manifest_error {
        analysis.push_error(LisetteDiagnostic::error(message).resolve_code("manifest_error"));
    }

    if let Some(message) = script_error {
        analysis.push_error(
            LisetteDiagnostic::error(format!(
                "Could not resolve this script's dependencies: {message}"
            ))
            .resolve_code("script_setup_failed"),
        );
    }

    if let Some(message) = bindgen_error {
        analysis.push_error(
            LisetteDiagnostic::error(format!(
                "Could not start bindgen for this project: {message}"
            ))
            .resolve_code("bindgen_setup_failed"),
        );
    }
}

fn dotted_directory_reaches_package_graph(uri: &Url, filename: &str, root: &Path) -> bool {
    if !is_typedef_file(filename) {
        return true;
    }

    let Ok(file) = uri.to_file_path() else {
        return true;
    };

    let mut outermost = None;
    let mut walk = file.parent();
    while let Some(dir) = walk.filter(|dir| *dir != root && dir.starts_with(root)) {
        if dir
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.contains('.'))
        {
            outermost = Some(dir);
        }
        walk = dir.parent();
    }

    outermost.is_none_or(tree_has_compiled_source)
}

fn tree_has_compiled_source(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return true;
    };
    entries.flatten().any(|entry| {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            return tree_has_compiled_source(&entry.path());
        }
        entry.file_name().to_str().is_some_and(|name| {
            matches!(
                SourceFileKind::of(name),
                SourceFileKind::Production | SourceFileKind::Test | SourceFileKind::MisnamedTest
            )
        })
    })
}

impl SharedState {
    pub(crate) fn analyze_search_package(
        &self,
        key: &AnalysisKey,
        project: ProjectAnalysis,
    ) -> Result<Arc<AnalysisSnapshot>, AnalysisError> {
        self.run_analysis(
            key,
            BuildInput {
                project,
                entry: None,
                uri: None,
                prepare_dependencies: false,
            },
            Cancellation::default(),
        )
        .map(Arc::new)
        .map_err(AnalysisError::Diagnostics)
    }

    pub(crate) fn analyze_with_sources(
        &self,
        key: &AnalysisKey,
        sources: &[(Url, String)],
    ) -> Option<Result<AnalysisSnapshot, Vec<Diagnostic>>> {
        let mut input = {
            let workspace = self.workspace();
            self.capture_build_input(key, &workspace)?
        };
        for (uri, source) in sources {
            input.project.loader.set_overlay(uri, source.clone());
            if input.uri.as_ref() == Some(uri)
                && let Some((entry, _)) = input.entry.as_mut()
            {
                entry.clone_from(source);
            }
        }
        input.prepare_dependencies = false;
        Some(self.run_analysis(key, input, Cancellation::default()))
    }

    pub(crate) fn key_for(&self, uri: &Url) -> Option<AnalysisKey> {
        let config = self.projects.config_for(uri)?;
        let (package_id, filename, external_test) = uri_to_package_file(&config, uri)?;
        let filtered_from_package = !external_test
            && matches!(
                SourceFileKind::of(&filename),
                SourceFileKind::MisnamedTest | SourceFileKind::Typedef
            );
        if config.is_script() || filtered_from_package {
            return Some(AnalysisKey::Document { uri: uri.clone() });
        }
        Some(AnalysisKey::Package {
            project_root: config.root().to_path_buf(),
            external_test,
            package_id,
        })
    }

    pub(crate) fn validate(&self, uri: &Url) -> Option<LisetteDiagnostic> {
        let config = self.projects.config_for(uri)?;
        let (package_id, filename, external_test) = uri_to_package_file(&config, uri)?;

        if let Some(dotted) = package_id
            .split('/')
            .find(|segment| segment.contains('.'))
            .filter(|_| dotted_directory_reaches_package_graph(uri, &filename, config.root()))
        {
            return Some(resolve::dotted_package_directory(dotted));
        }

        if external_test {
            return external_test_file_rejection(&filename).map(|issue| match issue {
                ExternalTestFileRejection::WrongSuffix => {
                    resolve::wrong_test_file_suffix(&filename)
                }
                ExternalTestFileRejection::NotATestFile => {
                    resolve::non_test_file_under_tests(&filename)
                }
            });
        }

        None
    }

    fn capture_build_input(&self, key: &AnalysisKey, workspace: &Workspace) -> Option<BuildInput> {
        let project = self.projects.for_key(key)?;
        let (entry, uri) = match key {
            AnalysisKey::Document { uri } => {
                let config = self.projects.config_for(uri)?;
                let (_, filename, _) = uri_to_package_file(&config, uri)?;
                let source = workspace.documents.get(uri)?.content().to_string();
                (Some((source, filename)), Some(uri.clone()))
            }
            AnalysisKey::Package { .. } => (None, None),
        };
        Some(BuildInput {
            project,
            entry,
            uri,
            prepare_dependencies: workspace.prepare_dependencies(),
        })
    }

    fn run_analysis(
        &self,
        key: &AnalysisKey,
        input: BuildInput,
        cancellation: Cancellation,
    ) -> Result<AnalysisSnapshot, Vec<Diagnostic>> {
        let BuildInput {
            project,
            entry,
            uri,
            prepare_dependencies,
        } = input;
        let config = project.config;
        let loader = project.loader;
        let external_test = project.external_test;
        let entry_dir = project.entry_dir;

        let script = config.is_script();
        let (locator, manifest_error) = if script {
            (TypedefLocator::default(), None)
        } else {
            match TypedefLocator::from_project(config.root()) {
                Ok(locator) => (locator, None),
                Err(message) => (TypedefLocator::default(), Some(message)),
            }
        };

        let script_path = uri.as_ref().and_then(|uri| uri.to_file_path().ok());
        let script_setup = self
            .bindgen_setup
            .as_ref()
            .filter(|_| script && manifest_error.is_none())
            .zip(script_path.as_deref())
            .zip(entry.as_ref());
        let (locator, script_session, script_error) = match script_setup {
            Some(((setup, path), (source, _))) => match setup.for_script(source, path) {
                Ok((resolved, session)) => (resolved, session, None),
                Err(message) => (locator, None, Some(message)),
            },
            None => (locator, None, None),
        };

        let packages = PackageResolver::new(locator.clone(), Arc::clone(&self.packages));

        let project_session = self
            .bindgen_setup
            .as_ref()
            .filter(|_| !script && manifest_error.is_none())
            .map(|setup| setup.for_project(config.root(), locator.target()));
        let (session, bindgen_error) = match project_session {
            Some(Ok(session)) => (Some(session), None),
            Some(Err(message)) => (None, Some(message)),
            None => (None, None),
        };
        let locator = match &session {
            Some(session) if prepare_dependencies => {
                locator.with_bindgen(Arc::clone(&session.bindgen))
            }
            _ => locator,
        };

        let project_kind = if script || config.root().join("src/main.lis").exists() {
            ProjectKind::Binary
        } else {
            ProjectKind::Library
        };

        let mut analysis = analyze(AnalyzeInput {
            cancellation: cancellation.clone(),
            load_siblings: !script,
            scope: if script {
                AnalysisScope::Script {
                    inside_project: false,
                }
            } else {
                AnalysisScope::Project(config.root().to_path_buf())
            },
            loader: &loader,
            entry: entry.map(|(source, filename)| {
                EntryFile::recovering(source, filename.clone(), filename)
            }),
            compile_phase: CompilePhase::Check,
            project_kind,
            locator: &locator,
            go_module: "",
            disable_cache: external_test,
            recover_target: recover_target(key),
        });
        log_cache_write_failures(&analysis);
        if cancellation.is_cancelled() {
            return Err(Vec::new());
        }
        if analysis.entry_parse_failed() {
            return Err(entry_parse_errors(&analysis));
        }

        push_setup_errors(&mut analysis, manifest_error, script_error, bindgen_error);

        drop(session);
        drop(script_session);

        Ok(AnalysisSnapshot::new(
            analysis,
            &config,
            &entry_dir,
            external_test,
            packages,
        ))
    }

    pub(crate) fn analysis_for(
        &self,
        key: &AnalysisKey,
    ) -> Result<Arc<AnalysisSnapshot>, AnalysisError> {
        if let Some(snapshot) = self.workspace().snapshot(key) {
            return Ok(snapshot);
        }

        let build = self
            .workspace()
            .build_lock(key)
            .ok_or(AnalysisError::Superseded)?;
        let guard = build.lock().unwrap_or_else(PoisonError::into_inner);

        let (generation, cancellation, input) = {
            let workspace = self.workspace();
            if !workspace
                .build_lock(key)
                .is_some_and(|current| Arc::ptr_eq(&current, &build))
            {
                return Err(AnalysisError::Superseded);
            }
            if let Some(snapshot) = workspace.snapshot(key) {
                return Ok(snapshot);
            }
            let input = self
                .capture_build_input(key, &workspace)
                .ok_or(AnalysisError::Superseded)?;
            (workspace.generation(), workspace.cancellation(), input)
        };

        let started = Instant::now();
        let built = self.run_analysis(key, input, cancellation);
        let installed = self.install_build(key, generation, built, started.elapsed());
        drop(guard);
        heap::release_freed_pages();
        installed
    }

    fn install_build(
        &self,
        key: &AnalysisKey,
        generation: u64,
        built: Result<AnalysisSnapshot, Vec<Diagnostic>>,
        duration: Duration,
    ) -> Result<Arc<AnalysisSnapshot>, AnalysisError> {
        let mut workspace = self.workspace_mut();
        if workspace.generation() != generation {
            return Err(AnalysisError::Superseded);
        }
        workspace.record_analysis_duration(key, duration);
        let snapshot = Arc::new(built.map_err(AnalysisError::Diagnostics)?);
        if !workspace.install(key, Arc::clone(&snapshot)) {
            return Err(AnalysisError::Superseded);
        }

        let recipients: Vec<Url> = workspace
            .documents
            .keys()
            .filter(|uri| self.key_for(uri).as_ref() == Some(key))
            .filter(|uri| self.validate(uri).is_none())
            .filter(|uri| snapshot.is_usable(uri))
            .cloned()
            .collect();
        for uri in recipients {
            if let Some(document) = workspace.documents.get_mut(&uri) {
                document.set_last_usable(Arc::clone(&snapshot));
            }
        }
        Ok(snapshot)
    }

    pub(crate) fn get_snapshot(&self, uri: &Url) -> Option<Arc<AnalysisSnapshot>> {
        let fallback = || self.workspace().documents.get(uri)?.last_usable();

        if self.validate(uri).is_some() {
            return fallback();
        }

        let key = self.key_for(uri)?;
        match self.analysis_for(&key) {
            Ok(snapshot) if snapshot.is_usable(uri) => Some(snapshot),
            _ => fallback(),
        }
    }

    pub(crate) fn diagnostics_for(&self, uri: &Url) -> Option<Vec<Diagnostic>> {
        if let Some(diagnostic) = self.validate(uri) {
            let source = self.workspace().documents.get(uri)?.content().to_string();
            return Some(vec![convert_diagnostic(
                &diagnostic,
                &LineIndex::new(&source),
                None,
            )]);
        }

        let key = self.key_for(uri)?;
        let snapshot = match self.analysis_for(&key) {
            Ok(snapshot) => snapshot,
            Err(AnalysisError::Diagnostics(diagnostics)) => return Some(diagnostics),
            Err(AnalysisError::Superseded) => return None,
        };

        let Some(document) = snapshot.document(uri) else {
            return Some(vec![]);
        };

        Some(
            snapshot
                .analysis
                .diagnostics()
                .iter()
                .filter(|d| {
                    let fid = d.file_id();
                    fid == Some(document.file_id) || fid.is_none()
                })
                .map(|d| convert_diagnostic(d, document.line_index, Some(uri)))
                .collect(),
        )
    }

    pub(crate) fn open_document_snapshots(&self) -> Vec<Arc<AnalysisSnapshot>> {
        let uris: Vec<Url> = self.workspace().documents.keys().cloned().collect();
        let mut keys: Vec<AnalysisKey> = Vec::new();
        for uri in uris {
            if self.validate(&uri).is_some() {
                continue;
            }
            if let Some(key) = self.key_for(&uri)
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        keys.iter()
            .filter_map(|key| self.analysis_for(key).ok())
            .collect()
    }
}

fn recover_target(key: &AnalysisKey) -> RecoverTarget {
    match key {
        AnalysisKey::Package {
            external_test: true,
            package_id,
            ..
        } => RecoverTarget::Package(package_id.clone()),
        AnalysisKey::Package {
            external_test: false,
            ..
        } => RecoverTarget::Package(paths::ENTRY_PACKAGE_ID.to_string()),
        AnalysisKey::Document { .. } => RecoverTarget::None,
    }
}

fn related_information(
    diagnostic: &LisetteDiagnostic,
    index: &LineIndex,
    uri: &Url,
    anchor_file: Option<u32>,
) -> Option<Vec<serde_json::Value>> {
    let related: Vec<serde_json::Value> = diagnostic
        .secondary_labels()
        .filter(|(span, text)| !text.is_empty() && Some(span.file_id) == anchor_file)
        .map(|(span, text)| {
            serde_json::json!({
                "location": {
                    "uri": uri.to_string(),
                    "range": index.span_to_range(span),
                },
                "message": text,
            })
        })
        .collect();
    (!related.is_empty()).then_some(related)
}

pub(crate) fn convert_diagnostic(
    diagnostic: &LisetteDiagnostic,
    index: &LineIndex,
    uri: Option<&Url>,
) -> Diagnostic {
    let range = diagnostic
        .first_label_span()
        .map(|(offset, length)| index.offset_len_to_range(offset, length))
        .unwrap_or_default();
    let related =
        uri.and_then(|uri| related_information(diagnostic, index, uri, diagnostic.file_id()));

    Diagnostic {
        related_information: related,
        range,
        severity: Some(if diagnostic.is_error() {
            DiagnosticSeverity::ERROR
        } else if diagnostic.is_info() {
            DiagnosticSeverity::INFORMATION
        } else {
            DiagnosticSeverity::WARNING
        }),
        message: {
            let structured = diagnostic.label_count() >= 2
                || diagnostic
                    .plain_help()
                    .is_some_and(|help| help.contains('\n'));
            let mut text = match diagnostic.plain_label() {
                Some(label) if !structured => label.to_string(),
                _ => diagnostic.plain_message().to_string(),
            };
            if let Some(first) = text.chars().next()
                && first.is_ascii_lowercase()
            {
                text.replace_range(0..1, &first.to_ascii_uppercase().to_string());
            }
            if let Some(help) = diagnostic.rendered_help() {
                text.push_str(" · ");
                text.push_str(help);
            }
            text
        },
        source: Some("lisette".into()),
        code: diagnostic
            .code_str()
            .map(|s| NumberOrString::String(s.to_string())),
        ..Default::default()
    }
}
