use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use crate::protocol::{FileEvent, Url};
use crate::workspace::state::SharedState;
use syntax::program::SourceFileKind;

impl SharedState {
    pub(crate) fn watched_files_changed(self: &Arc<Self>, changes: Vec<FileEvent>) {
        let inputs: Vec<_> = changes
            .iter()
            .filter_map(|event| event.uri.to_file_path().ok())
            .filter(|path| is_analysis_input(path))
            .collect();
        if inputs.is_empty() {
            return;
        }
        let configuration_changed = inputs
            .iter()
            .any(|path| path.file_name().is_some_and(|name| name == "lisette.toml"));
        self.refresh_from_disk(configuration_changed);
    }

    pub(crate) fn save_document(self: &Arc<Self>, uri: &Url) {
        if uri
            .to_file_path()
            .is_ok_and(|path| is_analysis_input(&path))
        {
            self.refresh_from_disk(true);
        }
    }

    pub(crate) fn refresh_from_disk(self: &Arc<Self>, reload_projects: bool) {
        let mut workspace = self.workspace_mut();
        if workspace.documents.is_empty() {
            return;
        }
        if reload_projects {
            self.projects.clear();
            #[expect(clippy::iter_over_hash_type)]
            for (uri, document) in &workspace.documents {
                self.projects
                    .update_overlay(uri, document.content().to_string());
            }
            let keys: HashSet<_> = workspace
                .documents
                .keys()
                .filter_map(|uri| self.key_for(uri))
                .collect();
            let removed = workspace
                .keys()
                .into_iter()
                .filter(|key| !keys.contains(key));
            for previous in removed {
                workspace.evict(&previous);
            }
            #[expect(clippy::iter_over_hash_type)]
            for key in keys {
                workspace.ensure(&key);
            }
        }
        workspace.invalidate_all();
        workspace.allow_dependency_preparation();
        drop(workspace);
        self.reschedule_all();
    }
}

fn is_analysis_input(path: &Path) -> bool {
    if deps::is_generated_typedef_path(path) {
        return false;
    }
    if path.ancestors().any(|ancestor| {
        ancestor.file_name().is_some_and(|name| name == ".lisette")
            && ancestor
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "target")
    }) {
        return false;
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SourceFileKind::of(name).is_lis())
        || path.file_name().is_some_and(|name| name == "lisette.toml")
}
