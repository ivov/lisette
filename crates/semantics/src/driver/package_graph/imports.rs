use crate::declare::go_imports::{GoImportSite, report_unless_declared, report_unless_found};
use crate::driver::ScannedFile;
use crate::driver::package_graph::{Dependency, DependencyKind, ImportUse, root_import_target};
use crate::input::loader as semantics_loader;
use crate::input::{AnalysisScope, ProjectKind};
use crate::model::store::ENTRY_PACKAGE_ID;
use deps::TypedefLocator;
use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{ImportAlias, Span};
use syntax::dependency_block;
use syntax::dependency_block::DependencyBlock;
use syntax::program::{
    File, FileImport, PRELUDE_PACKAGE_ID, PackageId, is_go_import, strip_go_prefix,
};

#[derive(Clone)]
pub(super) struct ClassifiedImport {
    pub(super) import: FileImport,
    pub(super) kind: DependencyKind,
}

fn dependency_kind(is_test: bool) -> DependencyKind {
    if is_test {
        DependencyKind::TestOnly
    } else {
        DependencyKind::Production
    }
}

pub(super) fn classify_imports<'a>(
    files: impl IntoIterator<Item = &'a File>,
) -> Vec<ClassifiedImport> {
    files
        .into_iter()
        .flat_map(|file| {
            let kind = dependency_kind(file.is_test());
            file.imports()
                .into_iter()
                .map(move |import| ClassifiedImport { import, kind })
        })
        .collect()
}

pub(super) fn classify_scanned_imports(files: &[ScannedFile]) -> Vec<ClassifiedImport> {
    files
        .iter()
        .flat_map(|file| {
            let kind = dependency_kind(file.is_test());
            file.imports.iter().map(move |import| ClassifiedImport {
                import: import.clone(),
                kind,
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct ImportCheckInputs<'a> {
    pub(super) sink: &'a LocalSink,
    pub(super) scope: &'a AnalysisScope,
    pub(super) root_has_production: bool,
    pub(super) importer: &'a str,
    pub(super) project_kind: ProjectKind,
    pub(super) locator: &'a TypedefLocator,
}

fn check_go_import_paths<'a>(
    file_imports: &'a [ClassifiedImport],
    sink: &LocalSink,
) -> FxHashSet<&'a str> {
    let mut unresolvable = FxHashSet::default();

    for classified in file_imports {
        let file_import = &classified.import;
        let Some(go_pkg) = strip_go_prefix(&file_import.name) else {
            continue;
        };

        if go_pkg.is_empty() {
            sink.push(diagnostics::package_graph::empty_import_path(
                file_import.name_span,
            ));
            unresolvable.insert(file_import.name.as_str());
            continue;
        }

        if !deps::is_valid_package_path(go_pkg) {
            sink.push(diagnostics::package_graph::invalid_go_package_path(
                go_pkg,
                file_import.name_span,
            ));
            unresolvable.insert(file_import.name.as_str());
            continue;
        }
    }

    unresolvable
}

pub(crate) fn check_dependency_blocks(
    sources: &[(u32, &str)],
    scope: &AnalysisScope,
    sink: &LocalSink,
) {
    let script = scope.script_unit().is_some();

    for (file_id, source) in sources {
        let blocks = dependency_block::scan_dependency_blocks(source, *file_id);
        let Some((first, rest)) = blocks.split_first() else {
            continue;
        };
        for extra in rest {
            sink.push(diagnostics::package_graph::duplicate_dependency_table(
                extra.span,
            ));
        }
        if !script {
            sink.push(diagnostics::package_graph::dependency_table_in_project(
                first.span,
            ));
            continue;
        }

        let table = match deps::parse_dependency_table(&first.text) {
            Ok(table) => table,
            Err(error) => {
                let span = error
                    .range
                    .map_or(first.span, |range| first.map_span(range, *file_id));
                sink.push(diagnostics::package_graph::invalid_dependency_table(
                    &error.message,
                    span,
                ));
                continue;
            }
        };

        for (module_path, dep) in table.dependencies() {
            if let Err(message) = deps::validate_script_entry(module_path, dep) {
                let span = table_dependency_span(first, &table, module_path, *file_id);
                sink.push(diagnostics::package_graph::invalid_dependency_table(
                    &message, span,
                ));
            }
        }
    }
}

fn table_dependency_span(
    block: &DependencyBlock,
    table: &deps::DependencyTable,
    module_path: &str,
    file_id: u32,
) -> Span {
    match table.dependency_span(module_path) {
        Some(range) => block.map_span(range.clone(), file_id),
        None => block.span,
    }
}

pub(super) fn check_imports_and_collect_dependencies(
    file_imports: Vec<ClassifiedImport>,
    ctx: ImportCheckInputs<'_>,
) -> FxHashMap<PackageId, Dependency> {
    let ImportCheckInputs {
        sink,
        scope,
        locator,
        ..
    } = ctx;
    let unresolvable = check_go_import_paths(&file_imports, sink);

    let mut imports = FxHashMap::default();
    let mut pending_go_imports = collect_pending_go_imports(&file_imports);

    for classified in &file_imports {
        let file_import = &classified.import;
        if reject_reserved_import(file_import, scope, sink) {
            continue;
        }

        if scope.has_project_root() && file_import.name == semantics_loader::ROOT_IMPORT {
            collect_root_import(classified, ctx, &mut imports);
            continue;
        }

        if let Some(go_pkg) = strip_go_prefix(&file_import.name) {
            let Some(pending) = pending_go_imports.remove(file_import.name.as_str()) else {
                continue;
            };
            if unresolvable.contains(file_import.name.as_str()) {
                continue;
            }
            if check_go_import(go_pkg, pending, ctx) {
                imports.insert(file_import.name.to_string().into(), pending);
            }
            continue;
        }

        if reject_invalid_local_import(file_import, scope, locator, sink) {
            continue;
        }

        let dependency = Dependency {
            kind: classified.kind,
            usage: ImportUse::Referenced,
            span: file_import.name_span,
        };
        imports
            .entry(file_import.name.to_string().into())
            .and_modify(|existing: &mut Dependency| existing.merge(dependency))
            .or_insert(dependency);
    }

    imports
}

fn collect_pending_go_imports(file_imports: &[ClassifiedImport]) -> FxHashMap<&str, Dependency> {
    let mut pending_go_imports: FxHashMap<&str, Dependency> = FxHashMap::default();
    for classified in file_imports {
        let file_import = &classified.import;
        if !is_go_import(&file_import.name) {
            continue;
        }
        let usage = if matches!(file_import.alias, Some(ImportAlias::Blank(_))) {
            ImportUse::LinkOnly
        } else {
            ImportUse::Referenced
        };
        let dependency = Dependency {
            kind: classified.kind,
            usage,
            span: file_import.name_span,
        };
        pending_go_imports
            .entry(&file_import.name)
            .and_modify(|pending| pending.merge(dependency))
            .or_insert(dependency);
    }
    pending_go_imports
}

fn reject_reserved_import(
    file_import: &FileImport,
    scope: &AnalysisScope,
    sink: &LocalSink,
) -> bool {
    if file_import.name == PRELUDE_PACKAGE_ID {
        sink.push(diagnostics::package_graph::cannot_import_prelude(
            file_import.span,
        ));
        return true;
    }

    if file_import.name.starts_with("**") {
        sink.push(diagnostics::package_graph::reserved_package_import(
            file_import.span,
        ));
        return true;
    }

    if file_import.name == ENTRY_PACKAGE_ID {
        sink.push(diagnostics::package_graph::cannot_import_entry(
            file_import.name_span,
        ));
        return true;
    }

    if scope.has_project_root() && semantics_loader::is_external_test_package(&file_import.name) {
        sink.push(diagnostics::package_graph::cannot_import_external_tests(
            file_import.name_span,
        ));
        return true;
    }

    false
}

fn collect_root_import(
    classified: &ClassifiedImport,
    ctx: ImportCheckInputs<'_>,
    imports: &mut FxHashMap<PackageId, Dependency>,
) {
    let ImportCheckInputs {
        sink,
        root_has_production,
        importer,
        project_kind,
        ..
    } = ctx;
    let file_import = &classified.import;
    if let Some(ImportAlias::Blank(span)) = &file_import.alias {
        sink.push(diagnostics::infer::blank_import_non_go(*span));
        return;
    }
    match root_import_target(&file_import.name, importer, project_kind) {
        Some(_) if !root_has_production => {
            sink.push(
                diagnostics::package_graph::cannot_import_root_without_source(
                    file_import.name_span,
                ),
            );
        }
        Some(entry) => {
            let dependency = Dependency {
                kind: classified.kind,
                usage: ImportUse::Referenced,
                span: file_import.name_span,
            };
            imports
                .entry(entry.into())
                .and_modify(|existing: &mut Dependency| existing.merge(dependency))
                .or_insert(dependency);
        }
        None if project_kind == ProjectKind::Binary => {
            sink.push(diagnostics::package_graph::cannot_import_root_in_binary(
                file_import.name_span,
            ));
        }
        None => {
            sink.push(diagnostics::package_graph::cannot_import_root_from_src(
                file_import.name_span,
            ));
        }
    }
}

fn check_go_import(go_pkg: &str, pending: Dependency, ctx: ImportCheckInputs<'_>) -> bool {
    let ImportCheckInputs {
        sink,
        scope,
        locator,
        ..
    } = ctx;
    match pending.usage {
        ImportUse::Referenced => {
            let result = locator.find_typedef_content(go_pkg);
            report_unless_found(
                &result,
                &GoImportSite {
                    go_pkg,
                    name_span: Some(pending.span),
                    target: locator.target(),
                    script: scope.script_unit(),
                    replace_importer: None,
                    transitive_importer: None,
                },
                sink,
            )
        }
        ImportUse::LinkOnly => {
            let status = locator.validate_declaration(go_pkg);
            report_unless_declared(
                &status,
                &GoImportSite {
                    go_pkg,
                    name_span: Some(pending.span),
                    target: locator.target(),
                    script: scope.script_unit(),
                    replace_importer: None,
                    transitive_importer: None,
                },
                sink,
            )
        }
    }
}

fn reject_invalid_local_import(
    file_import: &FileImport,
    scope: &AnalysisScope,
    locator: &TypedefLocator,
    sink: &LocalSink,
) -> bool {
    let blank_span = match &file_import.alias {
        Some(ImportAlias::Blank(span)) => Some(*span),
        _ => None,
    };
    let is_dotted = file_import.name.contains('.');

    if is_dotted && locator.is_declared_go_dep(&file_import.name) {
        sink.push(diagnostics::package_graph::missing_go_prefix(
            &file_import.name,
            file_import.name_span,
            blank_span.is_some(),
        ));
        return true;
    }

    if is_dotted {
        sink.push(diagnostics::package_graph::invalid_package_path(
            &file_import.name,
            file_import.name_span,
            blank_span.is_some(),
            scope.script_unit().is_some(),
        ));
    }
    if let Some(span) = blank_span
        && !diagnostics::package_graph::is_go_package_shaped(&file_import.name)
    {
        sink.push(diagnostics::infer::blank_import_non_go(span));
    }
    is_dotted || blank_span.is_some()
}
