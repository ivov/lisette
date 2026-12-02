use super::*;
use crate::driver::package_graph::imports::{
    ClassifiedImport, ImportCheckInputs, check_imports_and_collect_dependencies,
};
use std::path::PathBuf;
use syntax::ast::ImportAlias;

const DIRECTORY_SCOPE: AnalysisScope = AnalysisScope::Directory;
const PROJECT_SCOPE: AnalysisScope = AnalysisScope::Project(PathBuf::new());

#[test]
fn reverse_dependency_closure_follows_importers_and_stops_at_cycles() {
    let graph = DependencyGraph::from(FxHashMap::from_iter([
        ("base", FxHashSet::from_iter(["support", "middle"])),
        ("middle", FxHashSet::from_iter(["base"])),
        ("main", FxHashSet::from_iter(["middle"])),
        ("unrelated", FxHashSet::from_iter(["support"])),
    ]));
    let closure = graph.reverse_dependency_closure("base");
    let names: FxHashSet<_> = closure.iter().map(PackageId::as_str).collect();
    assert_eq!(names, FxHashSet::from_iter(["base", "middle", "main"]));
}

fn go_import(is_blank: bool, offset: u32) -> FileImport {
    let span = Span::new(0, offset, 1);
    FileImport {
        name: "go:fmt".into(),
        name_span: span,
        alias: is_blank.then_some(ImportAlias::Blank(span)),
        span,
    }
}

fn classified(imports: Vec<FileImport>, kind: DependencyKind) -> Vec<ClassifiedImport> {
    imports
        .into_iter()
        .map(|import| ClassifiedImport { import, kind })
        .collect()
}

fn is_link_only(imports: Vec<FileImport>) -> bool {
    let sink = LocalSink::new();
    let resolved = check_imports_and_collect_dependencies(
        classified(imports, DependencyKind::Production),
        ImportCheckInputs {
            sink: &sink,
            scope: &DIRECTORY_SCOPE,
            root_has_production: false,
            importer: "caller",
            project_kind: ProjectKind::Binary,
            locator: &TypedefLocator::default(),
        },
    );

    resolved
        .get("go:fmt")
        .is_some_and(|dependency| dependency.usage == ImportUse::LinkOnly)
}

#[test]
fn blank_only_import_is_link_only() {
    assert!(is_link_only(vec![go_import(true, 0)]));
}

#[test]
fn referenced_import_wins_regardless_of_order() {
    assert!(!is_link_only(
        vec![go_import(true, 0), go_import(false, 1),]
    ));
    assert!(!is_link_only(
        vec![go_import(false, 0), go_import(true, 1),]
    ));
}

#[test]
fn external_test_imports_are_rejected() {
    for name in ["tests", "tests/integration"] {
        let span = Span::new(0, 0, 1);
        let sink = LocalSink::new();
        let resolved = check_imports_and_collect_dependencies(
            classified(
                vec![FileImport {
                    name: name.into(),
                    name_span: span,
                    alias: None,
                    span,
                }],
                DependencyKind::TestOnly,
            ),
            ImportCheckInputs {
                sink: &sink,
                scope: &PROJECT_SCOPE,
                root_has_production: true,
                importer: "caller",
                project_kind: ProjectKind::Binary,
                locator: &TypedefLocator::default(),
            },
        );

        assert!(sink.has_errors(), "`import \"{name}\"` should be rejected");
        assert!(resolved.is_empty());
    }
}

#[test]
fn external_test_reservation_is_project_only() {
    let span = Span::new(0, 0, 1);
    let sink = LocalSink::new();
    let resolved = check_imports_and_collect_dependencies(
        classified(
            vec![FileImport {
                name: "tests".into(),
                name_span: span,
                alias: None,
                span,
            }],
            DependencyKind::Production,
        ),
        ImportCheckInputs {
            sink: &sink,
            scope: &DIRECTORY_SCOPE,
            root_has_production: false,
            importer: "caller",
            project_kind: ProjectKind::Binary,
            locator: &TypedefLocator::default(),
        },
    );

    assert!(
        !sink.has_errors(),
        "a non-project check has no `tests/` to reserve"
    );
    assert!(resolved.contains_key("tests"));
}

#[test]
fn root_import_resolves_only_for_library_external_tests() {
    assert_eq!(
        root_import_target("root", "tests", ProjectKind::Library),
        Some(ENTRY_PACKAGE_ID)
    );
    assert_eq!(
        root_import_target("root", "tests/integration", ProjectKind::Library),
        Some(ENTRY_PACKAGE_ID)
    );
    assert_eq!(
        root_import_target("root", "geometry", ProjectKind::Library),
        None,
        "src packages cannot import the root"
    );
    assert_eq!(
        root_import_target("root", "tests", ProjectKind::Binary),
        None,
        "a binary has no importable root"
    );
    assert_eq!(
        root_import_target("routes", "tests", ProjectKind::Library),
        None
    );
}

#[test]
fn referenced_edge_wins_across_importing_packages() {
    let dependency = |usage| Dependency {
        kind: DependencyKind::Production,
        usage,
        span: Span::dummy(),
    };
    let mut graph = DependencyGraph::default();
    graph.insert(
        "blank_importer".into(),
        FxHashMap::from_iter([("go:fmt".into(), dependency(ImportUse::LinkOnly))]),
    );
    graph.insert(
        "referencing_importer".into(),
        FxHashMap::from_iter([("go:fmt".into(), dependency(ImportUse::Referenced))]),
    );

    assert!(!graph.is_link_only_package("go:fmt"));
}
