use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Duration;

use crate::protocol::{Client, Url};
use deps::BindgenSetup;
use semantics::Cancellation;

use crate::imports::PackageIndex;
use crate::position::LineIndex;
use crate::router::ProjectRouter;
use crate::scheduler::Scheduler;
use crate::snapshot::AnalysisSnapshot;
use std::ops::Deref;

pub struct SharedState {
    pub(crate) client: Client,
    pub(crate) projects: ProjectRouter,
    workspace: RwLock<Workspace>,
    pub(crate) bindgen_setup: Option<Arc<dyn BindgenSetup>>,
    pub(crate) packages: Arc<PackageIndex>,
    pub(crate) insert_replace_support: AtomicBool,
    pub(crate) watch_registration_supported: AtomicBool,
    pub(crate) scheduler: Arc<Scheduler>,
}

impl SharedState {
    pub(crate) fn workspace(&self) -> RwLockReadGuard<'_, Workspace> {
        self.workspace
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn workspace_mut(&self) -> RwLockWriteGuard<'_, Workspace> {
        self.workspace
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Under one lock so a build installs against a document set that cannot
/// shift underneath it.
pub(crate) struct Workspace {
    pub(crate) documents: HashMap<Url, DocumentState>,
    analyses: HashMap<AnalysisKey, SharedAnalysis>,
    generation: u64,
    cancellation: Cancellation,
    prepare_dependencies: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            documents: HashMap::default(),
            analyses: HashMap::default(),
            generation: 0,
            cancellation: Cancellation::new(),
            prepare_dependencies: false,
        }
    }
}

/// What an analysis is determined by, and so what it can be shared across.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum AnalysisKey {
    Package {
        /// Package names are only unique within a project.
        project_root: PathBuf,
        external_test: bool,
        package_id: String,
    },
    /// Scripts, and files the package loader excludes from sibling loading.
    Document { uri: Url },
}

#[derive(Default)]
struct SharedAnalysis {
    current: Option<Arc<AnalysisSnapshot>>,
    pending_diagnostics: Option<CancellationToken>,
    build: Arc<Mutex<()>>,
    last_analysis_duration: Duration,
}

impl Workspace {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn cancellation(&self) -> Cancellation {
        self.cancellation.clone()
    }

    fn advance_generation(&mut self) {
        self.generation += 1;
        self.cancellation.cancel();
        self.cancellation = Cancellation::new();
    }

    pub(crate) fn prepare_dependencies(&self) -> bool {
        self.prepare_dependencies
    }

    pub(crate) fn allow_dependency_preparation(&mut self) {
        self.prepare_dependencies = true;
    }

    pub(crate) fn cancel_diagnostics(&mut self) {
        for analysis in self.analyses.values_mut() {
            if let Some(token) = analysis.pending_diagnostics.take() {
                token.cancel();
            }
        }
    }

    pub(crate) fn keys(&self) -> Vec<AnalysisKey> {
        self.analyses.keys().cloned().collect()
    }

    pub(crate) fn keys_needing_diagnostics(&self) -> Vec<AnalysisKey> {
        self.analyses
            .iter()
            .filter(|(_, analysis)| {
                analysis.current.is_none() || analysis.pending_diagnostics.is_some()
            })
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub(crate) fn snapshot(&self, key: &AnalysisKey) -> Option<Arc<AnalysisSnapshot>> {
        self.analyses.get(key)?.current.clone()
    }

    pub(crate) fn ensure(&mut self, key: &AnalysisKey) {
        self.analyses.entry(key.clone()).or_default();
    }

    pub(crate) fn build_lock(&self, key: &AnalysisKey) -> Option<Arc<Mutex<()>>> {
        Some(Arc::clone(&self.analyses.get(key)?.build))
    }

    pub(crate) fn install(
        &mut self,
        key: &AnalysisKey,
        generation: u64,
        snapshot: Arc<AnalysisSnapshot>,
    ) -> bool {
        if self.generation != generation {
            return false;
        }
        let Some(analysis) = self.analyses.get_mut(key) else {
            return false;
        };
        analysis.current = Some(snapshot);
        true
    }

    pub(crate) fn invalidate_all(&mut self) {
        self.advance_generation();
        self.prepare_dependencies = false;
        for analysis in self.analyses.values_mut() {
            analysis.current = None;
        }
    }

    pub(crate) fn invalidate_package(&mut self, changed: Option<&AnalysisKey>) {
        // Reject older builds even when unrelated snapshots survive.
        self.advance_generation();
        self.prepare_dependencies = false;
        self.invalidate_affected(changed, None);
    }

    pub(crate) fn invalidate_unseen(
        &mut self,
        uri: &Url,
        content: &str,
        changed: Option<&AnalysisKey>,
    ) {
        if self.invalidate_affected(changed, Some((uri, content))) {
            self.advance_generation();
        }
    }

    fn invalidate_affected(
        &mut self,
        changed: Option<&AnalysisKey>,
        opened: Option<(&Url, &str)>,
    ) -> bool {
        let changed = changed.filter(|key| matches!(key, AnalysisKey::Package { .. }));
        let mut dropped = false;
        for (key, analysis) in &mut self.analyses {
            let keep = analysis.current.as_ref().is_some_and(|snapshot| {
                changed.is_some_and(|changed| !snapshot.depends_on(key, changed))
                    || opened.is_some_and(|(uri, content)| {
                        snapshot
                            .document(uri)
                            .is_some_and(|document| document.file.source == content)
                    })
            });
            if !keep {
                analysis.current = None;
                dropped = true;
            }
        }
        dropped
    }

    pub(crate) fn set_pending_diagnostics(&mut self, key: &AnalysisKey, token: CancellationToken) {
        let Some(analysis) = self.analyses.get_mut(key) else {
            token.cancel();
            return;
        };
        if let Some(previous) = analysis.pending_diagnostics.replace(token) {
            previous.cancel();
        }
    }

    pub(crate) fn record_analysis_duration(&mut self, key: &AnalysisKey, duration: Duration) {
        if let Some(analysis) = self.analyses.get_mut(key) {
            analysis.last_analysis_duration = duration;
        }
    }

    pub(crate) fn diagnostics_delay(&self, key: &AnalysisKey) -> Duration {
        self.analyses
            .get(key)
            .map(|analysis| analysis.last_analysis_duration)
            .unwrap_or_default()
            .max(Duration::from_millis(50))
    }

    pub(crate) fn finish_diagnostics(&mut self, key: &AnalysisKey, token: &CancellationToken) {
        if let Some(analysis) = self.analyses.get_mut(key)
            && analysis.pending_diagnostics.as_ref() == Some(token)
        {
            analysis.pending_diagnostics = None;
        }
    }

    pub(crate) fn evict(&mut self, key: &AnalysisKey) {
        if let Some(analysis) = self.analyses.remove(key)
            && let Some(token) = analysis.pending_diagnostics
        {
            token.cancel();
        }
    }
}

/// Identity of one scheduled diagnostics run: cancelling it makes the
/// debounce thread return without publishing.
#[derive(Clone)]
pub(crate) struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub(crate) fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl PartialEq for CancellationToken {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub struct Backend {
    pub(crate) shared_state: Arc<SharedState>,
}

impl Deref for Backend {
    type Target = SharedState;
    fn deref(&self) -> &SharedState {
        &self.shared_state
    }
}

pub(crate) struct DocumentState {
    content: String,
    line_index: LineIndex,
    version: i32,
    last_usable: Option<Arc<AnalysisSnapshot>>,
}

impl DocumentState {
    pub(crate) fn new(content: String, version: i32) -> Self {
        Self {
            line_index: LineIndex::new(&content),
            content,
            version,
            last_usable: None,
        }
    }

    pub(crate) fn update(&mut self, content: String, version: i32) {
        self.line_index = LineIndex::new(&content);
        self.content = content;
        self.version = version;
    }

    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn line_index(&self) -> &LineIndex {
        &self.line_index
    }

    pub(crate) fn version(&self) -> i32 {
        self.version
    }

    pub(crate) fn last_usable(&self) -> Option<Arc<AnalysisSnapshot>> {
        self.last_usable.clone()
    }

    pub(crate) fn set_last_usable(&mut self, snapshot: Arc<AnalysisSnapshot>) {
        self.last_usable = Some(snapshot);
    }
}

impl Backend {
    pub(crate) fn new(client: Client, bindgen_setup: Option<Arc<dyn BindgenSetup>>) -> Self {
        Self {
            shared_state: Arc::new(SharedState {
                client,
                projects: ProjectRouter::default(),
                workspace: RwLock::default(),
                bindgen_setup,
                packages: Arc::default(),
                insert_replace_support: AtomicBool::new(false),
                watch_registration_supported: AtomicBool::new(false),
                scheduler: Arc::default(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn key() -> AnalysisKey {
        AnalysisKey::Package {
            project_root: PathBuf::from("/project"),
            external_test: false,
            package_id: "_entry_".to_string(),
        }
    }

    const MAIN: &str = "fn main() {}\n";
    const UTIL: &str = "pub fn util() -> int { 1 }\n";

    fn uri(name: &str) -> Url {
        Url::from_file_path(format!("/project/src/{name}")).unwrap()
    }

    fn installed(
        workspace: &mut Workspace,
        key: &AnalysisKey,
        files: &[(&str, &str)],
    ) -> Arc<AnalysisSnapshot> {
        let snapshot = Arc::new(AnalysisSnapshot::from_sources(Path::new("/project"), files));
        workspace.ensure(key);
        assert!(workspace.install(key, workspace.generation(), Arc::clone(&snapshot)));
        snapshot
    }

    #[test]
    fn opening_a_file_with_the_analyzed_text_keeps_the_snapshot() {
        let mut workspace = Workspace::default();
        let snapshot = installed(
            &mut workspace,
            &key(),
            &[("main.lis", MAIN), ("util.lis", UTIL)],
        );
        let generation = workspace.generation();
        let cancellation = workspace.cancellation();

        workspace.invalidate_unseen(&uri("util.lis"), UTIL, Some(&key()));

        assert!(
            workspace
                .snapshot(&key())
                .is_some_and(|current| Arc::ptr_eq(&current, &snapshot))
        );
        assert_eq!(workspace.generation(), generation);
        assert!(!cancellation.is_cancelled());
    }

    #[test]
    fn opening_a_file_with_other_text_drops_the_snapshot() {
        let mut workspace = Workspace::default();
        installed(
            &mut workspace,
            &key(),
            &[("main.lis", MAIN), ("util.lis", UTIL)],
        );
        let generation = workspace.generation();

        workspace.invalidate_unseen(
            &uri("util.lis"),
            "pub fn util() -> int { 2 }\n",
            Some(&key()),
        );

        assert!(workspace.snapshot(&key()).is_none());
        assert_ne!(workspace.generation(), generation);
    }

    #[test]
    fn opening_an_analyzed_file_also_keeps_unrelated_snapshots() {
        let other_key = AnalysisKey::Package {
            project_root: PathBuf::from("/project"),
            external_test: false,
            package_id: "other".to_string(),
        };
        let mut workspace = Workspace::default();
        let seen = installed(
            &mut workspace,
            &key(),
            &[("main.lis", MAIN), ("util.lis", UTIL)],
        );
        installed(&mut workspace, &other_key, &[("main.lis", MAIN)]);
        let generation = workspace.generation();

        workspace.invalidate_unseen(&uri("util.lis"), UTIL, Some(&key()));

        assert!(
            workspace
                .snapshot(&key())
                .is_some_and(|current| Arc::ptr_eq(&current, &seen))
        );
        assert!(workspace.snapshot(&other_key).is_some());
        assert_eq!(
            workspace.generation(),
            generation,
            "opening known text does not invalidate any package"
        );
    }

    #[test]
    fn diagnostics_delay_tracks_each_analysis_across_invalidations() {
        let mut workspace = Workspace::default();
        workspace.ensure(&key());
        assert_eq!(
            workspace.diagnostics_delay(&key()),
            Duration::from_millis(50)
        );

        workspace.record_analysis_duration(&key(), Duration::from_millis(240));
        workspace.invalidate_all();
        assert_eq!(
            workspace.diagnostics_delay(&key()),
            Duration::from_millis(240)
        );

        let other = AnalysisKey::Document {
            uri: uri("other.lis"),
        };
        workspace.ensure(&other);
        assert_eq!(
            workspace.diagnostics_delay(&other),
            Duration::from_millis(50)
        );

        workspace.record_analysis_duration(&key(), Duration::from_millis(8));
        assert_eq!(
            workspace.diagnostics_delay(&key()),
            Duration::from_millis(50)
        );
    }

    #[test]
    fn replacing_pending_diagnostics_cancels_previous_run() {
        let old_token = CancellationToken::new();
        let new_token = CancellationToken::new();
        let mut workspace = Workspace::default();
        workspace.ensure(&key());
        workspace.set_pending_diagnostics(&key(), old_token.clone());

        workspace.set_pending_diagnostics(&key(), new_token.clone());

        assert!(old_token.is_cancelled());
        assert!(!new_token.is_cancelled());
    }

    #[test]
    fn eviction_cancels_pending_diagnostics() {
        let token = CancellationToken::new();
        let mut workspace = Workspace::default();
        workspace.ensure(&key());
        workspace.set_pending_diagnostics(&key(), token.clone());

        workspace.evict(&key());

        assert!(token.is_cancelled());
    }

    #[test]
    fn invalidation_moves_the_generation_an_in_flight_build_captured() {
        let mut workspace = Workspace::default();
        workspace.ensure(&key());
        let generation = workspace.generation();
        let cancellation = workspace.cancellation();

        workspace.invalidate_all();

        assert_ne!(workspace.generation(), generation);
        assert!(cancellation.is_cancelled());
        assert!(!workspace.cancellation().is_cancelled());
    }

    #[test]
    fn selective_invalidation_keeps_unrelated_snapshots_but_rejects_older_builds() {
        let other = AnalysisKey::Package {
            project_root: PathBuf::from("/project"),
            external_test: false,
            package_id: "other".to_string(),
        };
        let mut workspace = Workspace::default();
        let snapshot = installed(&mut workspace, &key(), &[("main.lis", MAIN)]);
        installed(&mut workspace, &other, &[("main.lis", MAIN)]);
        let generation = workspace.generation();

        workspace.invalidate_package(Some(&other));

        assert!(workspace.snapshot(&other).is_none());
        assert!(!workspace.install(&key(), generation, Arc::clone(&snapshot)));
        assert!(Arc::ptr_eq(&workspace.snapshot(&key()).unwrap(), &snapshot));
        assert_eq!(workspace.keys_needing_diagnostics(), vec![other]);
    }

    #[test]
    fn reopening_an_evicted_key_installs_a_different_build_lock() {
        let mut workspace = Workspace::default();
        workspace.ensure(&key());
        let held = workspace.build_lock(&key()).unwrap();

        workspace.evict(&key());
        workspace.ensure(&key());

        let current = workspace.build_lock(&key()).unwrap();
        assert!(
            !Arc::ptr_eq(&current, &held),
            "a waiter on the old lock must be able to tell it is stale"
        );
    }

    #[test]
    fn an_evicted_key_is_not_recreated_by_a_late_caller() {
        let mut workspace = Workspace::default();
        workspace.ensure(&key());
        workspace.evict(&key());

        let token = CancellationToken::new();
        workspace.set_pending_diagnostics(&key(), token.clone());

        assert!(workspace.build_lock(&key()).is_none());
        assert!(workspace.keys().is_empty());
        assert!(token.is_cancelled());
    }
}
