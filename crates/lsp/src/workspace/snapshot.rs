use rustc_hash::FxHashMap;
use syntax::collections::DenseMap;

use std::sync::Arc;

use crate::protocol::{Position, Url};
use semantics::Analysis;
use semantics::{BindingFact, UsageIndex};
use syntax::FileParseStatus::Failed;
use syntax::ast::BindingId;
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};
use syntax::program::{Definition, File};
use syntax::types::Symbol;

use crate::protocol::position::LineIndex;
use crate::protocol::position::offset_in_span;
use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::packages::{Importable, PackageResolver};
use crate::workspace::paths::{ENTRY_PACKAGE_ID, package_file_to_path};
use crate::workspace::project::ProjectConfig;
use semantics::is_external_test_package;
use std::path::Path;

pub(crate) struct AnalysisSnapshot {
    pub(crate) analysis: Analysis,
    sources: FxHashMap<u32, SnapshotSource>,
    file_ids_by_uri: FxHashMap<Url, u32>,
    binding_ids_by_file: FxHashMap<u32, Vec<BindingId>>,
    packages: PackageResolver,
}

pub(crate) struct SnapshotSource {
    pub(crate) uri: Url,
    pub(crate) line_index: LineIndex,
}

pub(crate) struct SnapshotDocument<'a> {
    pub(crate) file_id: u32,
    pub(crate) file: &'a File,
    pub(crate) line_index: &'a LineIndex,
}

pub(crate) struct SnapshotPosition<'a> {
    pub(crate) document: SnapshotDocument<'a>,
    pub(crate) offset: u32,
}

impl AnalysisSnapshot {
    pub(crate) fn depends_on(&self, analyzed: &AnalysisKey, changed: &AnalysisKey) -> bool {
        let (
            AnalysisKey::Package {
                project_root,
                external_test,
                ..
            },
            AnalysisKey::Package {
                project_root: changed_root,
                external_test: changed_external_test,
                package_id,
            },
        ) = (analyzed, changed)
        else {
            return true;
        };
        if project_root != changed_root {
            return false;
        }
        if analyzed == changed {
            return true;
        }
        let Some(dependencies) = self.analysis.dependencies() else {
            return true;
        };
        if package_id == ENTRY_PACKAGE_ID {
            return *external_test && dependencies.contains_package(ENTRY_PACKAGE_ID);
        }
        *changed_external_test == is_external_test_package(package_id)
            && dependencies.contains_package(package_id)
    }

    pub(crate) fn new(
        mut analysis: Analysis,
        config: &ProjectConfig,
        entry_dir: &Path,
        external_test: bool,
        packages: PackageResolver,
    ) -> Self {
        analysis.emit_input.checked_bodies = Default::default();
        let mut sources = FxHashMap::default();

        #[expect(clippy::iter_over_hash_type)]
        for (file_id, file) in &analysis.emit_input.files {
            let uri = if !external_test && file.package_id == ENTRY_PACKAGE_ID {
                match Url::from_file_path(entry_dir.join(&file.name)) {
                    Ok(uri) => uri,
                    Err(_) => continue,
                }
            } else if let Some(typedef_path) = &file.source_path {
                match Url::from_file_path(typedef_path) {
                    Ok(uri) => uri,
                    Err(_) => continue,
                }
            } else if is_go_import(&file.package_id) || file.package_id == PRELUDE_PACKAGE_ID {
                continue;
            } else {
                let path = package_file_to_path(config, &file.package_id, &file.name);
                match Url::from_file_path(&path) {
                    Ok(uri) => uri,
                    Err(_) => continue,
                }
            };

            sources.insert(
                *file_id,
                SnapshotSource {
                    uri,
                    line_index: LineIndex::new(&file.source),
                },
            );
        }

        let mut file_ids_by_uri = FxHashMap::default();
        #[expect(clippy::iter_over_hash_type)]
        for (file_id, source) in &sources {
            file_ids_by_uri
                .entry(source.uri.clone())
                .or_insert(*file_id);
        }

        let bindings = analysis.bindings();
        let mut binding_ids_by_file: FxHashMap<u32, Vec<BindingId>> = FxHashMap::default();
        for (&binding_id, binding) in bindings {
            binding_ids_by_file
                .entry(binding.span.file_id)
                .or_default()
                .push(binding_id);
        }
        let sort_bindings = |binding_ids: &mut Vec<BindingId>| {
            binding_ids.sort_unstable_by_key(|binding_id| {
                let binding = &bindings[binding_id];
                (
                    binding.span.byte_offset,
                    binding.span.byte_length,
                    *binding_id,
                )
            });
        };
        binding_ids_by_file.values_mut().for_each(sort_bindings);

        Self {
            analysis,
            sources,
            file_ids_by_uri,
            binding_ids_by_file,
            packages,
        }
    }

    pub(crate) fn importable_packages(&self) -> Arc<Vec<Importable>> {
        self.packages.packages()
    }

    pub(crate) fn document(&self, uri: &Url) -> Option<SnapshotDocument<'_>> {
        let file_id = self.file_ids_by_uri.get(uri)?;
        let source = self.sources.get(file_id)?;
        Some(SnapshotDocument {
            file_id: *file_id,
            file: self.analysis.emit_input.files.get(file_id)?,
            line_index: &source.line_index,
        })
    }

    pub(crate) fn position(&self, uri: &Url, position: Position) -> Option<SnapshotPosition<'_>> {
        let document = self.document(uri)?;
        let offset = document.line_index.position_to_offset(position)?;
        Some(SnapshotPosition { document, offset })
    }

    pub(crate) fn source(&self, file_id: u32) -> Option<&SnapshotSource> {
        self.sources.get(&file_id)
    }

    pub(crate) fn typedef_path(&self, file_id: u32) -> Option<&Path> {
        self.analysis
            .emit_input
            .files
            .get(&file_id)?
            .source_path
            .as_deref()
    }

    pub(crate) fn files(&self) -> &FxHashMap<u32, File> {
        &self.analysis.emit_input.files
    }

    pub(crate) fn bindings(&self) -> &DenseMap<BindingId, BindingFact> {
        self.analysis.bindings()
    }

    pub(crate) fn bindings_in_file(&self, file_id: u32) -> impl Iterator<Item = &BindingFact> {
        self.binding_ids_by_file
            .get(&file_id)
            .into_iter()
            .flatten()
            .filter_map(|binding_id| self.bindings().get(binding_id))
    }

    pub(crate) fn binding_at(&self, file_id: u32, offset: u32) -> Option<&BindingFact> {
        let binding_ids = self.binding_ids_by_file.get(&file_id)?;
        let end = binding_ids.partition_point(|binding_id| {
            self.bindings()
                .get(binding_id)
                .is_some_and(|binding| binding.span.byte_offset <= offset)
        });
        binding_ids
            .get(..end)?
            .iter()
            .rev()
            .filter_map(|binding_id| self.bindings().get(binding_id))
            .find(|binding| offset_in_span(offset, &binding.span))
    }

    pub(crate) fn usages(&self) -> &UsageIndex {
        self.analysis.usages()
    }

    pub(crate) fn definitions(&self) -> &FxHashMap<Symbol, Definition> {
        &self.analysis.emit_input.definitions
    }

    pub(crate) fn is_usable(&self, uri: &Url) -> bool {
        self.document(uri)
            .is_some_and(|document| self.analysis.parse_status(document.file_id) != Failed)
    }
}
