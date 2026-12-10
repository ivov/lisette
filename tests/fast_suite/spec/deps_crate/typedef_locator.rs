use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use deps::{
    DeclarationStatus, GoDependency, GoModule, GoPackage, ReplacementSource, ReplacementTarget,
    Target, TypedefLocator, TypedefLocatorResult, is_third_party, typedef_cache_dir,
};

fn write_typedef(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn importable_packages_walk_a_cached_module_tree() {
    let project = tempfile::tempdir().unwrap();
    let mut deps = BTreeMap::new();
    deps.insert(
        "github.com/example/go-lib".to_string(),
        GoDependency::Remote {
            version: "v1.2.0".to_string(),
            via: None,
        },
    );
    let locator = TypedefLocator::new(deps, Some(project.path().to_path_buf()), Target::host());

    let module_dir = typedef_cache_dir(project.path())
        .join(Target::host().cache_segment())
        .join("github.com/example/go-lib@v1.2.0");
    write_typedef(&module_dir.join("go-lib.d.lis"), "// Package: lib\n");
    write_typedef(&module_dir.join("mux/mux.d.lis"), "pub fn New() -> int\n");
    write_typedef(&module_dir.join("internal/hide/hide.d.lis"), "pub fn X()\n");

    let mut found: Vec<(String, Option<String>)> = locator
        .importable_packages()
        .into_iter()
        .filter(|package| is_third_party(&package.path))
        .map(|package| (package.path.clone(), package.declared_package_name()))
        .collect();
    found.sort();

    assert_eq!(
        found,
        vec![
            (
                "github.com/example/go-lib".to_string(),
                Some("lib".to_string())
            ),
            ("github.com/example/go-lib/mux".to_string(), None),
        ],
        "subpackages come along, another module's internal packages do not"
    );
}

#[test]
fn importable_packages_include_the_stdlib_with_its_embedded_typedef() {
    let locator = TypedefLocator::new(BTreeMap::new(), None, Target::host());

    let strings = locator
        .importable_packages()
        .into_iter()
        .find(|package| package.path == "strings")
        .expect("the stdlib is importable without a project");

    assert!(
        strings
            .typedef_source()
            .is_some_and(|source| source.contains("pub fn ToLower")),
        "the embedded typedef comes with the package"
    );
}

#[test]
fn replace_diagnostic_shows_replacement_version_not_synthetic() {
    let mut deps = BTreeMap::new();
    deps.insert(
        "github.com/df-mc/dragonfly".to_string(),
        GoDependency::Replaced {
            source: ReplacementSource::Module {
                path: "github.com/you/dragonfly".to_string(),
                version: "v1.9.0".to_string(),
            },
            via: None,
        },
    );
    let locator = TypedefLocator::new(deps, None, Target::host());

    match locator.find_typedef_content("github.com/df-mc/dragonfly") {
        TypedefLocatorResult::MissingTypedef {
            module,
            version,
            replacement_path,
            local,
        } => {
            assert_eq!(module, "github.com/df-mc/dragonfly");
            assert_eq!(version, "v1.9.0");
            assert_eq!(
                replacement_path.as_deref(),
                Some("github.com/you/dragonfly")
            );
            assert!(!local);
        }
        other => panic!("expected MissingTypedef, got {:?}", other),
    }
}

#[test]
fn internal_packages_are_rejected_at_classification() {
    let mut deps = BTreeMap::new();
    deps.insert(
        "github.com/gorilla/mux".to_string(),
        GoDependency::Remote {
            version: "v1.8.0".to_string(),
            via: None,
        },
    );
    deps.insert(
        "example.com/me/foo".to_string(),
        GoDependency::Replaced {
            source: ReplacementSource::Local {
                path: "../foo".to_string(),
            },
            via: None,
        },
    );
    let locator = TypedefLocator::new(deps, None, Target::host());

    for pkg in [
        "github.com/gorilla/mux/internal/x",
        "example.com/me/foo/internal",
        "golang.org/x/net/internal/socks",
    ] {
        assert!(
            matches!(
                locator.validate_declaration(pkg),
                DeclarationStatus::InternalPackage { .. }
            ),
            "{}",
            pkg
        );
    }
    assert!(!matches!(
        locator.validate_declaration("example.com/me/foo/internally"),
        DeclarationStatus::InternalPackage { .. }
    ));
}

fn local_project(module: &str, path: &str) -> (tempfile::TempDir, TypedefLocator) {
    let project = tempfile::tempdir().unwrap();
    let module_dir = project.path().join(path);
    fs::create_dir_all(&module_dir).unwrap();
    fs::write(
        module_dir.join("go.mod"),
        format!("module {}\n\ngo 1.25\n", module),
    )
    .unwrap();
    fs::write(module_dir.join("lib.go"), "package lib\n").unwrap();

    let mut deps = BTreeMap::new();
    deps.insert(
        module.to_string(),
        GoDependency::Replaced {
            source: ReplacementSource::Local {
                path: path.to_string(),
            },
            via: None,
        },
    );
    let locator = TypedefLocator::new(deps, Some(project.path().to_path_buf()), Target::host());
    (project, locator)
}

#[test]
fn local_stamp_gate_discards_typedef_when_local_source_changes() {
    let module = "example.com/me/foo";
    let (project, locator) = local_project(module, "foo");

    let pkg = GoPackage {
        module: GoModule {
            path: module,
            version: "v0.0.0",
            replacement: Some(ReplacementTarget::LocalDirectory),
        },
        package: module,
    };
    let typedef_path = pkg.typedef_path(&typedef_cache_dir(project.path()), Target::host());
    fs::create_dir_all(typedef_path.parent().unwrap()).unwrap();
    fs::write(&typedef_path, "// Generated\n").unwrap();

    match locator.find_typedef_content(module) {
        TypedefLocatorResult::MissingTypedef { local, .. } => assert!(local),
        other => panic!("expected MissingTypedef after gate, got {:?}", other),
    }

    fs::write(&typedef_path, "// Generated\n").unwrap();
    let same = TypedefLocator::new(
        locator.go_dependencies().clone(),
        Some(project.path().to_path_buf()),
        Target::host(),
    );
    assert!(matches!(
        same.find_typedef_content(module),
        TypedefLocatorResult::Found { .. }
    ));

    fs::write(project.path().join("foo/lib.go"), "package lib // edited\n").unwrap();
    let edited = TypedefLocator::new(
        locator.go_dependencies().clone(),
        Some(project.path().to_path_buf()),
        Target::host(),
    );
    assert!(matches!(
        edited.find_typedef_content(module),
        TypedefLocatorResult::MissingTypedef { local: true, .. }
    ));
}

#[test]
fn a_refreshed_locator_rereads_local_source_an_older_one_has_already_seen() {
    let module = "example.com/me/foo";
    let (project, locator) = local_project(module, "foo");

    let pkg = GoPackage {
        module: GoModule {
            path: module,
            version: "v0.0.0",
            replacement: Some(ReplacementTarget::LocalDirectory),
        },
        package: module,
    };
    let typedef_path = pkg.typedef_path(&typedef_cache_dir(project.path()), Target::host());
    write_typedef(&typedef_path, "pub fn Old() -> int\n");
    let stamp = locator
        .local_stamp_value()
        .expect("a local module is declared");
    fs::write(typedef_path.with_file_name("foo.stamp"), stamp).unwrap();

    let is_offered = |locator: &TypedefLocator| {
        locator
            .importable_packages()
            .iter()
            .any(|package| package.path == module)
    };
    assert!(is_offered(&locator));

    fs::write(project.path().join("foo/lib.go"), "package lib // edited\n").unwrap();
    assert!(
        is_offered(&locator),
        "this locator answered once already and holds that answer"
    );
    assert!(
        !is_offered(&locator.with_fresh_local_stamp()),
        "a copy that has yet to look sees the edit, so a periodic re-walk \
         cannot keep serving what an earlier analysis saw"
    );
}

#[test]
fn importable_packages_drop_a_local_module_whose_source_moved_on() {
    let module = "example.com/me/foo";
    let (project, locator) = local_project(module, "foo");

    let pkg = GoPackage {
        module: GoModule {
            path: module,
            version: "v0.0.0",
            replacement: Some(ReplacementTarget::LocalDirectory),
        },
        package: module,
    };
    let typedef_path = pkg.typedef_path(&typedef_cache_dir(project.path()), Target::host());
    write_typedef(&typedef_path, "pub fn Old() -> int\n");
    let stamp = locator
        .local_stamp_value()
        .expect("a declared local module has a stamp");
    fs::write(typedef_path.with_file_name("foo.stamp"), stamp).unwrap();

    let is_offered = |locator: &TypedefLocator| {
        locator
            .importable_packages()
            .iter()
            .any(|package| package.path == module)
    };
    assert!(is_offered(&locator), "a stamped typedef is current");

    fs::write(project.path().join("foo/lib.go"), "package lib // edited\n").unwrap();
    let edited = TypedefLocator::new(
        locator.go_dependencies().clone(),
        Some(project.path().to_path_buf()),
        Target::host(),
    );
    assert!(
        !is_offered(&edited),
        "the typedef describes source that no longer exists, so completing from it \
         would suggest gone packages and insert an import that fails to analyse"
    );
}
