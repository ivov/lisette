use std::sync::Arc;

use crate::protocol::{Diagnostic, Url};
use crate::runtime::heap;

use crate::runtime::cancellation::CancellationToken;
use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::state::{DocumentState, SharedState};

impl SharedState {
    pub(crate) fn open_document(self: &Arc<Self>, uri: Url, content: String, version: i32) {
        let mut workspace = self.workspace_mut();
        self.projects.update_overlay(&uri, content.clone());
        let key = self.key_for(&uri);
        workspace.invalidate_unseen(&uri, &content, key.as_ref());
        let mut document = DocumentState::new(content, version);
        if let Some(key) = &key
            && let Some(snapshot) = workspace.snapshot(key)
            && self.validate(&uri).is_none()
            && snapshot.is_usable(&uri)
        {
            document.set_last_usable(snapshot);
        }
        workspace.documents.insert(uri, document);
        if let Some(key) = &key {
            workspace.ensure(key);
        }
        workspace.allow_dependency_preparation();
        let mut keys = workspace.keys_needing_diagnostics();
        if let Some(key) = key
            && !keys.contains(&key)
        {
            keys.push(key);
        }
        drop(workspace);

        self.reschedule(keys);
    }

    pub(crate) fn change_document(self: &Arc<Self>, uri: Url, content: String, version: i32) {
        let mut workspace = self.workspace_mut();
        self.projects.update_overlay(&uri, content.clone());
        let key = self.key_for(&uri);
        match workspace.documents.get_mut(&uri) {
            Some(document) => document.update(content, version),
            None => {
                workspace
                    .documents
                    .insert(uri.clone(), DocumentState::new(content, version));
            }
        }
        if let Some(key) = &key {
            workspace.ensure(key);
        }
        workspace.invalidate_package(key.as_ref());
        let keys = workspace.keys_needing_diagnostics();
        drop(workspace);

        self.reschedule(keys);
    }

    pub(crate) fn close_document(self: &Arc<Self>, uri: &Url) {
        let mut workspace = self.workspace_mut();
        let key = self.key_for(uri);
        self.projects.remove_overlay(uri);
        workspace.documents.remove(uri);
        let evicted = key.as_ref().is_some_and(|key| {
            let still_open = workspace
                .documents
                .keys()
                .any(|open| self.key_for(open).as_ref() == Some(key));
            if still_open {
                return false;
            }
            workspace.evict(key);
            true
        });
        workspace.invalidate_package(key.as_ref());
        let keys = workspace.keys_needing_diagnostics();
        drop(workspace);

        if evicted {
            heap::release_freed_pages();
        }
        self.reschedule(keys);
    }

    fn diagnose_document(
        &self,
        uri: Url,
        token: &CancellationToken,
        publish: &mut impl FnMut(Url, Vec<Diagnostic>, Option<i32>),
    ) {
        if token.is_cancelled() {
            return;
        }
        if uri
            .to_file_path()
            .is_ok_and(|p| deps::is_generated_typedef_path(&p))
        {
            publish(uri, vec![], None);
            return;
        }

        let (version, generation) = {
            let workspace = self.workspace();
            let Some(document) = workspace.documents.get(&uri) else {
                return;
            };
            (document.version(), workspace.generation())
        };

        let Some(diagnostics) = self.diagnostics_for(&uri) else {
            return;
        };

        let workspace = self.workspace();
        if token.is_cancelled()
            || workspace.generation() != generation
            || !workspace.documents.contains_key(&uri)
        {
            return;
        }
        publish(uri, diagnostics, Some(version));
    }

    pub(crate) fn reschedule_all(self: &Arc<Self>) {
        let keys = self.workspace().keys();
        self.reschedule(keys);
    }

    fn reschedule(self: &Arc<Self>, keys: Vec<AnalysisKey>) {
        for key in keys {
            self.schedule_diagnostics(key);
        }
    }

    fn schedule_diagnostics(self: &Arc<Self>, key: AnalysisKey) {
        let token = CancellationToken::new();
        let delay = {
            let mut workspace = self.workspace_mut();
            workspace.set_pending_diagnostics(&key, token.clone());
            workspace.diagnostics_delay(&key)
        };
        self.scheduler.diagnostics(key, token, delay);
    }

    pub(crate) fn diagnose(
        &self,
        key: &AnalysisKey,
        token: &CancellationToken,
        mut publish: impl FnMut(Url, Vec<Diagnostic>, Option<i32>),
    ) {
        for uri in self.documents_for(key) {
            if token.is_cancelled() {
                return;
            }
            self.diagnose_document(uri, token, &mut publish);
        }
    }

    fn documents_for(&self, key: &AnalysisKey) -> Vec<Url> {
        let uris: Vec<Url> = self.workspace().documents.keys().cloned().collect();
        uris.into_iter()
            .filter(|uri| self.key_for(uri).as_ref() == Some(key))
            .collect()
    }
}
