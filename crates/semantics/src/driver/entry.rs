use crate::driver::*;
use crate::input::loader::{PackageFileAction, package_file_action};
use syntax::ParseError;
use syntax::program::SourceFileKind;

pub(super) struct EntryDeclaration {
    filename: Option<String>,
    errors: Vec<ParseError>,
}

impl EntryDeclaration {
    pub(super) fn filename(&self) -> Option<&str> {
        self.filename.as_deref()
    }

    pub(super) fn into_errors(self) -> Vec<ParseError> {
        self.errors
    }
}

pub(super) fn declare_entry_file(
    store: &mut Store,
    sink: &LocalSink,
    entry: Option<EntryFile>,
    include_tests: bool,
) -> EntryDeclaration {
    let Some(entry) = entry else {
        return EntryDeclaration {
            filename: None,
            errors: Vec::new(),
        };
    };

    let result = entry.parse_mode.parse(&entry.source, ENTRY_FILE_ID);

    if result.status != FileParseStatus::Failed {
        let kind = SourceFileKind::of(&entry.filename);
        if kind == SourceFileKind::MisnamedTest {
            sink.push(diagnostics::package_graph::wrong_test_file_suffix(
                &entry.display_path,
            ));
        } else if kind == SourceFileKind::Test && !include_tests {
            sink.push(diagnostics::package_graph::cannot_emit_test_file(
                &entry.display_path,
            ));
        }
    }

    let (file, errors) = File::from_parse(
        ENTRY_FILE_ID,
        ENTRY_PACKAGE_ID,
        entry.filename.clone(),
        entry.display_path,
        entry.source,
        result,
    );

    store.store_file(file);

    EntryDeclaration {
        filename: Some(entry.filename),
        errors,
    }
}

pub(super) fn load_sibling_files(
    store: &mut Store,
    sink: &LocalSink,
    loader: &dyn Loader,
    entry_filename: Option<&str>,
    include_tests: bool,
    mode: ParseMode,
) {
    for (filename, content) in loader.scan_folder(ENTRY_PACKAGE_ID) {
        if Some(filename.as_str()) == entry_filename {
            continue;
        }
        match package_file_action(&filename, include_tests) {
            PackageFileAction::Load => {}
            PackageFileAction::Skip => continue,
            PackageFileAction::Reject(rejection) => {
                sink.push(rejection.diagnostic(&content.display_path));
                continue;
            }
        }
        let file_id = store.new_file_id();
        let result = mode.parse(&content.source, file_id);
        let (file, errors) = File::from_parse(
            file_id,
            ENTRY_PACKAGE_ID,
            filename,
            content.display_path,
            content.source,
            result,
        );

        sink.extend_parse_errors(errors);
        store.store_file(file);
    }
}

pub(super) fn compute_roots(
    project_kind: ProjectKind,
    compile_phase: CompilePhase,
    discovered: &DiscoveredPackages,
) -> Roots {
    let include_test_roots = compile_phase.includes_tests();
    match project_kind {
        ProjectKind::Binary => {
            let mut additional = match compile_phase {
                CompilePhase::Check => discovered
                    .production_packages()
                    .map(|package_id| package_id.as_str().into())
                    .collect(),
                CompilePhase::Emit | CompilePhase::Test => Vec::new(),
            };

            if include_test_roots {
                additional.extend(
                    discovered
                        .test_roots()
                        .map(|package_id| package_id.as_str().into()),
                );
            }
            Roots {
                primary: vec![ENTRY_PACKAGE_ID.into()],
                additional,
            }
        }
        ProjectKind::Library => {
            let mut additional = Vec::new();
            if include_test_roots {
                additional.extend(
                    discovered
                        .test_roots()
                        .map(|package_id| package_id.as_str().into()),
                );
            }
            additional.push(ENTRY_PACKAGE_ID.into());
            Roots {
                primary: discovered
                    .production_packages()
                    .map(|package_id| package_id.as_str().into())
                    .collect(),
                additional,
            }
        }
    }
}

#[derive(Debug)]
pub struct UnreachablePackage {
    pub id: String,
    pub importers: Vec<String>,
}

pub(super) fn find_unreachable_packages(
    discovered: &DiscoveredPackages,
    graph_result: &PackageGraphResult,
) -> Vec<UnreachablePackage> {
    let mut unreachable: Vec<UnreachablePackage> = discovered
        .production_packages()
        .filter(|m| !graph_result.primary_reachable.contains(m.as_str()))
        .map(|id| UnreachablePackage {
            id: id.clone(),
            importers: graph_result.dependencies.production_importers(id),
        })
        .collect();
    unreachable.sort_by(|a, b| a.id.cmp(&b.id));
    unreachable
}
