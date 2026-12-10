use crate::features::symbol::resolve_symbol;
use crate::protocol::*;

use std::collections::HashSet;
use std::sync::Arc;
use std::{fs, io};

use deps::TypedefLocator;
use diagnostics::LocalSink;
use rustc_hash::FxHashSet;
use semantics::Store;
use semantics::{AnalysisScope, ProjectKind};
use semantics::{PackageGraphOptions, Roots, build_package_graph};
use syntax::ast::Span;
use syntax::package_id::{PackageId, is_internal_package_id};

use crate::features::traversal::shorthand_field_at;
use crate::protocol::{Error, Location, RpcResult, Url};
use crate::workspace::analysis_key::AnalysisKey;
use crate::workspace::loader::AnalysisLoader;
use crate::workspace::paths::{ENTRY_PACKAGE_ID, uri_to_package_file};
use crate::workspace::project::ProjectConfig;
use crate::workspace::snapshot::AnalysisSnapshot;
use crate::workspace::state::SharedState;
use syntax::program::SourceFileKind;
use syntax::types::SELF_TYPE_NAME;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Completeness {
    Required,
    BestEffort,
}

struct ReferenceQuery<'a> {
    origin: &'a Arc<AnalysisSnapshot>,
    definition: Span,
    definition_uri: &'a Url,
    name: &'a str,
    completeness: Completeness,
}

pub(crate) fn reference_locations(
    state: &SharedState,
    uri: &Url,
    origin: &Arc<AnalysisSnapshot>,
    definition: Span,
    completeness: Completeness,
) -> RpcResult<Vec<ReferenceSite>> {
    let config = state
        .projects
        .config_for(uri)
        .ok_or_else(Error::content_modified)?;
    let definition_source = origin
        .source(definition.file_id)
        .ok_or_else(incomplete_search)?;
    let name = origin
        .files()
        .get(&definition.file_id)
        .and_then(|file| {
            file.source
                .get(definition.byte_offset as usize..definition.end() as usize)
        })
        .ok_or_else(incomplete_search)?;
    let query = ReferenceQuery {
        origin,
        definition,
        definition_uri: &definition_source.uri,
        name,
        completeness,
    };
    if config.is_script() {
        return script_reference_locations(state, &query);
    }
    project_reference_locations(state, uri, &config, &query)
}

fn script_reference_locations(
    state: &SharedState,
    query: &ReferenceQuery,
) -> RpcResult<Vec<ReferenceSite>> {
    let snapshots = state.open_document_snapshots();
    if query.completeness == Completeness::Required {
        snapshots
            .iter()
            .try_for_each(|snapshot| check_complete(snapshot, query.name))?;
    }
    let mut locations = usage_locations(snapshots, query.definition_uri, query.definition);
    let names_typedef = query
        .definition_uri
        .to_file_path()
        .is_ok_and(|path| deps::is_generated_typedef_path(&path));
    if !names_typedef {
        return Ok(locations);
    }
    for document in one_document_per_project(state) {
        locations.extend(reference_locations(
            state,
            &document,
            query.origin,
            query.definition,
            query.completeness,
        )?);
    }
    Ok(locations)
}

fn one_document_per_project(state: &SharedState) -> Vec<Url> {
    let documents: Vec<_> = state.workspace().documents.keys().cloned().collect();
    let mut projects = HashSet::new();
    documents
        .into_iter()
        .filter(|document| {
            state.projects.config_for(document).is_some_and(|config| {
                !config.is_script() && projects.insert(config.root().to_path_buf())
            })
        })
        .collect()
}

fn project_reference_locations(
    state: &SharedState,
    uri: &Url,
    config: &ProjectConfig,
    query: &ReferenceQuery,
) -> RpcResult<Vec<ReferenceSite>> {
    let origin = query.origin;
    let required = query.completeness == Completeness::Required;
    let target = uri_to_package_file(config, query.definition_uri);
    let external_definition = target.is_none();
    let target_package = target
        .map(|(package, _, _)| package)
        .or_else(|| {
            origin
                .files()
                .get(&query.definition.file_id)
                .map(|file| file.package_id.clone())
        })
        .ok_or_else(incomplete_search)?;
    let local = origin
        .bindings()
        .values()
        .any(|binding| binding.span == query.definition);
    let (generation, project) = {
        let workspace = state.workspace();
        if required
            && workspace.documents.get(uri).is_some_and(|document| {
                origin
                    .document(uri)
                    .is_none_or(|analyzed| analyzed.file.source != document.content())
            })
        {
            return Err(Error::content_modified());
        }
        if local {
            return local_reference_locations(query);
        }
        let root = AnalysisKey::Package {
            project_root: config.root().to_path_buf(),
            external_test: false,
            package_id: ENTRY_PACKAGE_ID.to_string(),
        };
        (
            workspace.generation(),
            state
                .projects
                .for_key(&root)
                .ok_or_else(Error::content_modified)?,
        )
    };
    let manifest_path = config.root().join("lisette.toml");
    let manifest = fs::read(&manifest_path).map_err(search_io_error)?;
    let loader = project.loader.capture_project().map_err(search_io_error)?;
    let keys = loader.project_keys().map_err(search_io_error)?;
    let (relevant, incomplete) = dependent_packages(config, &loader, &keys, &target_package);
    if required && incomplete {
        return Err(incomplete_search());
    }
    let mut locations = Vec::new();
    for key in keys {
        let AnalysisKey::Package { package_id, .. } = &key else {
            continue;
        };
        if !incomplete && !external_definition && !relevant.contains(package_id.as_str()) {
            continue;
        }
        check_search_generation(state, generation)?;
        locations.extend(package_reference_locations(
            state, &key, &loader, config, query,
        )?);
    }
    check_search_generation(state, generation)?;
    if !loader.unchanged().map_err(search_io_error)?
        || fs::read(&manifest_path).map_err(search_io_error)? != manifest
    {
        return Err(Error::content_modified());
    }
    check_search_generation(state, generation)?;
    Ok(locations)
}

fn package_reference_locations(
    state: &SharedState,
    key: &AnalysisKey,
    loader: &AnalysisLoader,
    config: &ProjectConfig,
    query: &ReferenceQuery,
) -> RpcResult<Vec<ReferenceSite>> {
    let current = state.workspace().snapshot(key);
    let current = current.filter(|snapshot| snapshot_matches(loader, config, key, snapshot));
    #[expect(
        clippy::map_err_ignore,
        reason = "the error holds package diagnostics, and `incomplete_search` tells the user to fix them"
    )]
    let snapshot = match current {
        Some(snapshot) => snapshot,
        None => state
            .analyze_search_package(key, loader.focus(key).ok_or_else(incomplete_search)?)
            .map_err(|_| incomplete_search())?,
    };
    if query.completeness == Completeness::Required {
        check_complete(&snapshot, query.name)?;
    }
    if let Some(document) = snapshot.document(query.definition_uri)
        && query
            .origin
            .document(query.definition_uri)
            .is_none_or(|original| original.file.source != document.file.source)
    {
        return Err(Error::content_modified());
    }
    Ok(usage_locations(
        [snapshot],
        query.definition_uri,
        query.definition,
    ))
}

fn check_search_generation(state: &SharedState, generation: u64) -> RpcResult<()> {
    if state.workspace().generation() == generation {
        Ok(())
    } else {
        Err(Error::content_modified())
    }
}

fn local_reference_locations(query: &ReferenceQuery) -> RpcResult<Vec<ReferenceSite>> {
    if query.completeness == Completeness::Required {
        check_complete(query.origin, query.name)?;
    }
    Ok(usage_locations(
        [Arc::clone(query.origin)],
        query.definition_uri,
        query.definition,
    ))
}

fn dependent_packages(
    config: &ProjectConfig,
    loader: &AnalysisLoader,
    keys: &[AnalysisKey],
    target_package: &str,
) -> (FxHashSet<PackageId>, bool) {
    let sink = LocalSink::new();
    let graph = build_package_graph(
        &mut Store::new(),
        Roots {
            primary: vec![ENTRY_PACKAGE_ID.into()],
            additional: keys
                .iter()
                .filter_map(|key| match key {
                    AnalysisKey::Package { package_id, .. } => Some(package_id.as_str().into()),
                    AnalysisKey::Document { .. } => None,
                })
                .collect(),
        },
        PackageGraphOptions {
            loader,
            sink: &sink,
            scope: &AnalysisScope::Project(config.root().to_path_buf()),
            locator: &TypedefLocator::from_project(config.root()).unwrap_or_default(),
            include_tests: true,
            project_kind: if config.root().join("src/main.lis").exists() {
                ProjectKind::Binary
            } else {
                ProjectKind::Library
            },
        },
    );
    let incomplete = sink.has_errors()
        || !graph.cycles.is_empty()
        || graph.files.values().flatten().any(|file| {
            !syntax::build_ast(&file.source, file.file_id)
                .errors
                .is_empty()
        });
    (
        graph
            .dependencies
            .reverse_dependency_closure(target_package),
        incomplete,
    )
}

fn snapshot_matches(
    loader: &AnalysisLoader,
    config: &ProjectConfig,
    key: &AnalysisKey,
    snapshot: &AnalysisSnapshot,
) -> bool {
    if snapshot.analysis.dependencies().is_none() {
        return false;
    }
    loader.captured_files().all(|(directory, files)| {
        files.iter().all(|(name, content)| {
            if matches!(
                SourceFileKind::of(name),
                SourceFileKind::Typedef | SourceFileKind::MisnamedTest
            ) {
                return true;
            }
            let Ok(uri) = Url::from_file_path(directory.join(name)) else {
                return false;
            };
            let Some((package_id, _, external_test)) = uri_to_package_file(config, &uri) else {
                return false;
            };
            let changed = AnalysisKey::Package {
                project_root: config.root().to_path_buf(),
                external_test,
                package_id,
            };
            !snapshot.depends_on(key, &changed)
                || snapshot
                    .document(&uri)
                    .is_some_and(|document| document.file.source == content.source)
        })
    }) && snapshot.files().iter().all(|(file_id, file)| {
        if is_internal_package_id(&file.package_id) {
            return true;
        }
        let Some(source) = snapshot.source(*file_id) else {
            return true;
        };
        let Ok(path) = source.uri.to_file_path() else {
            return false;
        };
        if uri_to_package_file(config, &source.uri).is_none() {
            return true;
        }
        loader.captured_source(&path) == Some(file.source.as_str())
    })
}

fn check_complete(snapshot: &AnalysisSnapshot, name: &str) -> RpcResult<()> {
    if snapshot.analysis.dependencies().is_none() {
        return Err(incomplete_search());
    }
    if snapshot.usages().is_unresolved(name) {
        return Err(Error::request_failed(format!(
            "Cannot rename `{name}`: the checker could not resolve a name `{name}`. Fix that error and try again."
        )));
    }
    Ok(())
}

fn incomplete_search() -> Error {
    Error::request_failed(
        "Cannot complete the reference search. Fix errors in the affected project and try again.",
    )
}

fn search_io_error(error: io::Error) -> Error {
    Error::request_failed(format!("Cannot read all project files: {error}"))
}

pub(crate) struct ReferenceSite {
    pub(crate) location: Location,
    pub(crate) shorthand_field: Option<String>,
    pub(crate) spelled_self: bool,
}

pub(crate) fn spells_self(snapshot: &AnalysisSnapshot, span: Span) -> bool {
    snapshot.files().get(&span.file_id).is_some_and(|file| {
        file.source
            .get(span.byte_offset as usize..span.end() as usize)
            == Some(SELF_TYPE_NAME)
    })
}

fn usage_locations(
    snapshots: impl IntoIterator<Item = Arc<AnalysisSnapshot>>,
    definition_uri: &Url,
    definition_span: Span,
) -> Vec<ReferenceSite> {
    let mut sites = Vec::new();
    for snapshot in snapshots {
        let Some(target_document) = snapshot.document(definition_uri) else {
            continue;
        };
        let target_span = Span::new(
            target_document.file_id,
            definition_span.byte_offset,
            definition_span.byte_length,
        );
        for usage in snapshot.usages() {
            if usage.definition_span == target_span
                && let Some(source) = snapshot.source(usage.usage_span.file_id)
            {
                let shorthand_field = snapshot
                    .files()
                    .get(&usage.usage_span.file_id)
                    .and_then(|file| shorthand_field_at(&file.items, usage.usage_span));
                sites.push(ReferenceSite {
                    location: Location {
                        uri: source.uri.clone(),
                        range: source.line_index.span_to_range(usage.usage_span),
                    },
                    shorthand_field: shorthand_field.map(str::to_string),
                    spelled_self: spells_self(&snapshot, usage.usage_span),
                });
            }
        }
    }
    sites
}

pub(crate) fn references(
    state: &SharedState,
    params: ReferenceParams,
) -> RpcResult<Option<Vec<Location>>> {
    let uri = &params.text_document_position.text_document.uri;
    let position = params.text_document_position.position;

    let Some(snapshot) = state.get_snapshot(uri) else {
        return Ok(None);
    };
    let Some(cursor) = snapshot.position(uri, position) else {
        return Ok(None);
    };
    let Some(symbol) = resolve_symbol(&snapshot, &cursor) else {
        return Ok(None);
    };
    let definition_span = symbol.reference_definition_span();

    let Some(definition_source) = snapshot.source(definition_span.file_id) else {
        return Ok(None);
    };
    let definition_uri = definition_source.uri.clone();

    let mut locations = Vec::new();

    if params.context.include_declaration {
        locations.push(Location {
            uri: definition_uri,
            range: definition_source.line_index.span_to_range(definition_span),
        });
    }

    locations.extend(
        reference_locations(
            state,
            uri,
            &snapshot,
            definition_span,
            Completeness::BestEffort,
        )?
        .into_iter()
        .map(|site| site.location),
    );

    locations.sort_by(|a, b| {
        a.uri
            .as_str()
            .cmp(b.uri.as_str())
            .then_with(|| a.range.start.line.cmp(&b.range.start.line))
            .then_with(|| a.range.start.character.cmp(&b.range.start.character))
    });
    locations.dedup_by(|a, b| a.uri == b.uri && a.range == b.range);

    if locations.is_empty() {
        Ok(None)
    } else {
        Ok(Some(locations))
    }
}
