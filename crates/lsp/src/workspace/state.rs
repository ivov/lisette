use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Duration;

use crate::protocol::Url;
use deps::BindgenSetup;
use semantics::Cancellation;

use crate::protocol::position::LineIndex;
use crate::runtime::cancellation::CancellationToken;
use crate::runtime::scheduler::Scheduler;
use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::packages::PackageIndex;
use crate::workspace::router::ProjectRouter;
use crate::workspace::snapshot::AnalysisSnapshot;

pub(crate) struct SharedState {
    pub(crate) projects: ProjectRouter,
    workspace: RwLock<Workspace>,
    pub(crate) bindgen_setup: Option<Arc<dyn BindgenSetup>>,
    pub(crate) packages: Arc<PackageIndex>,
    pub(crate) insert_replace_support: AtomicBool,
    pub(crate) watch_registration_supported: AtomicBool,
    pub(crate) scheduler: Scheduler,
}

impl SharedState {
    pub(crate) fn new(bindgen_setup: Option<Arc<dyn BindgenSetup>>) -> Self {
        Self {
            projects: ProjectRouter::default(),
            workspace: RwLock::default(),
            bindgen_setup,
            packages: Arc::default(),
            insert_replace_support: AtomicBool::new(false),
            watch_registration_supported: AtomicBool::new(false),
            scheduler: Scheduler::default(),
        }
    }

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
        #[expect(clippy::iter_over_hash_type)]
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

    pub(crate) fn install(&mut self, key: &AnalysisKey, snapshot: Arc<AnalysisSnapshot>) -> bool {
        let Some(analysis) = self.analyses.get_mut(key) else {
            return false;
        };
        analysis.current = Some(snapshot);
        true
    }

    pub(crate) fn invalidate_all(&mut self) {
        self.advance_generation();
        self.prepare_dependencies = false;
        #[expect(clippy::iter_over_hash_type)]
        for analysis in self.analyses.values_mut() {
            analysis.current = None;
        }
    }

    pub(crate) fn invalidate_package(&mut self, changed: Option<&AnalysisKey>) {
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
        #[expect(clippy::iter_over_hash_type)]
        for (key, analysis) in &mut self.analyses {
            let keep = analysis
                .current
                .as_ref()
                .is_some_and(|snapshot| still_current(snapshot, key, changed, opened));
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

fn still_current(
    snapshot: &AnalysisSnapshot,
    key: &AnalysisKey,
    changed: Option<&AnalysisKey>,
    opened: Option<(&Url, &str)>,
) -> bool {
    changed.is_some_and(|changed| !snapshot.depends_on(key, changed))
        || opened.is_some_and(|(uri, content)| {
            snapshot
                .document(uri)
                .is_some_and(|document| document.file.source == content)
        })
}
