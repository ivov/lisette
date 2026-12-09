use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use deps::{
    GoDependency, GoModule, GoPackage, ReplacementSource, ReplacementTarget, Target,
    TypedefLocator, TypedefLocatorResult, typedef_cache_dir,
};

const MODULE: &str = "example.com/me/foo";

fn local_dep(path: &str) -> GoDependency {
    GoDependency::Replaced {
        source: ReplacementSource::Local {
            path: path.to_string(),
        },
        via: None,
    }
}

fn deps_with(entries: Vec<(&str, GoDependency)>) -> BTreeMap<String, GoDependency> {
    entries
        .into_iter()
        .map(|(module, dependency)| (module.to_string(), dependency))
        .collect()
}

fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn stamp_hash(deps: &BTreeMap<String, GoDependency>, root: &Path) -> Option<String> {
    TypedefLocator::new(deps.clone(), Some(root.to_path_buf()), Target::host())
        .local_stamp_value()
        .map(str::to_string)
}

fn local_locator(root: &Path) -> TypedefLocator {
    write(root, "foo/go.mod", "module example.com/me/foo\n");
    write(root, "foo/foo.go", "package foo\n");
    let deps = deps_with(vec![(MODULE, local_dep("foo"))]);
    TypedefLocator::new(deps, Some(root.to_path_buf()), Target::host())
}

fn local_typedef_path(root: &Path) -> PathBuf {
    let package = GoPackage {
        module: GoModule {
            path: MODULE,
            version: "v0.0.0",
            replacement: Some(ReplacementTarget::LocalDirectory),
        },
        package: MODULE,
    };
    package.typedef_path(&typedef_cache_dir(root), Target::host())
}

fn stamp_path(typedef: &Path) -> PathBuf {
    typedef.with_file_name("foo.stamp")
}

#[test]
fn hash_changes_on_go_source_edit_and_ignores_tests_and_mtime() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    write(root, "foo/go.mod", "module example.com/me/foo\n");
    write(root, "foo/foo.go", "package foo\n");
    write(root, "foo/foo_test.go", "package foo\n");
    let deps = deps_with(vec![("example.com/me/foo", local_dep("foo"))]);

    let before = stamp_hash(&deps, root);

    write(root, "foo/foo_test.go", "package foo // edited\n");
    assert_eq!(before, stamp_hash(&deps, root), "test files ignored");

    write(root, "foo/foo.go", "package foo // edited\n");
    assert_ne!(before, stamp_hash(&deps, root), "source edits detected");
}

#[test]
fn hash_changes_on_go_mod_edit_and_on_remote_version_bump() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    write(root, "foo/go.mod", "module example.com/me/foo\n");
    write(root, "foo/foo.go", "package foo\n");

    let remote = |version: &str| GoDependency::Remote {
        version: version.to_string(),
        via: None,
    };
    let deps = deps_with(vec![
        ("example.com/me/foo", local_dep("foo")),
        ("github.com/google/uuid", remote("v1.6.0")),
    ]);
    let before = stamp_hash(&deps, root);

    let bumped = deps_with(vec![
        ("example.com/me/foo", local_dep("foo")),
        ("github.com/google/uuid", remote("v1.7.0")),
    ]);
    assert_ne!(before, stamp_hash(&bumped, root));

    write(root, "foo/go.mod", "module example.com/me/foo\n\ngo 1.25\n");
    assert_ne!(before, stamp_hash(&deps, root));
}

#[test]
fn hash_stops_at_nested_module_boundary() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    write(root, "foo/go.mod", "module example.com/me/foo\n");
    write(root, "foo/foo.go", "package foo\n");
    write(
        root,
        "foo/child/go.mod",
        "module example.com/me/foo/child\n",
    );
    write(root, "foo/child/child.go", "package child\n");
    let deps = deps_with(vec![("example.com/me/foo", local_dep("foo"))]);

    let before = stamp_hash(&deps, root);
    write(root, "foo/child/child.go", "package child // edited\n");
    assert_eq!(before, stamp_hash(&deps, root));
}

#[test]
fn gate_deletes_typedef_on_mismatch_and_keeps_it_on_match() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let locator = local_locator(root);
    let typedef = local_typedef_path(root);
    fs::create_dir_all(typedef.parent().unwrap()).unwrap();
    fs::write(&typedef, "typedef").unwrap();

    locator.find_typedef_content(MODULE);
    assert!(!typedef.exists(), "no stamp -> typedef discarded");
    assert_eq!(
        fs::read_to_string(stamp_path(&typedef)).unwrap(),
        locator.local_stamp_value().unwrap()
    );

    fs::write(&typedef, "typedef").unwrap();
    locator.find_typedef_content(MODULE);
    assert!(typedef.exists(), "matching stamp -> typedef kept");

    write(root, "foo/foo.go", "package foo // edited\n");
    locator
        .with_fresh_local_stamp()
        .find_typedef_content(MODULE);
    assert!(!typedef.exists(), "changed stamp -> typedef discarded");
}

#[test]
fn stamp_path_swaps_the_full_d_lis_suffix() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let locator = local_locator(root);

    locator.stamp_local_typedef(&root.join("cache/local/mux.d.lis"));

    assert!(root.join("cache/local/mux.stamp").exists());
}

#[cfg(unix)]
#[test]
fn gate_keeps_old_stamp_when_eviction_fails() {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let locator = local_locator(root);
    let typedef = local_typedef_path(root);
    let locked = typedef.parent().unwrap().to_path_buf();
    fs::create_dir_all(&locked).unwrap();
    fs::write(&typedef, "typedef").unwrap();
    fs::write(stamp_path(&typedef), "old").unwrap();
    fs::set_permissions(&locked, Permissions::from_mode(0o555)).unwrap();

    let outcome = locator.find_typedef_content(MODULE);

    fs::set_permissions(&locked, Permissions::from_mode(0o755)).unwrap();
    assert!(
        matches!(outcome, TypedefLocatorResult::UnreadableTypedef { .. }),
        "failed eviction is reported to the caller"
    );
    assert!(typedef.exists(), "typedef untouched when eviction fails");
    assert_eq!(
        fs::read_to_string(stamp_path(&typedef)).unwrap(),
        "old",
        "stale content is not blessed with the new stamp"
    );
}
