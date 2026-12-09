use std::collections::{BTreeMap, HashMap};
use std::fs;

use deps::{
    DocumentMut, GoDependency, ManifestDocument, ReplacementSource, ViaChanges, finalize_via,
    find_module_for_package, find_project_root, go_dependencies_of_document, parse_manifest,
    remove_unreachable, remove_unused_direct, upsert_go_dependency, validate_project_name,
};
use tempfile::TempDir;

fn project_with(manifest: &str) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("lisette.toml"), manifest).unwrap();
    dir
}

fn manifest_text(dir: &TempDir) -> String {
    fs::read_to_string(dir.path().join("lisette.toml")).unwrap()
}

fn finalize(dir: &TempDir, imported: &[&str]) -> ViaChanges {
    let imported: Vec<String> = imported.iter().map(|path| (*path).to_string()).collect();
    let mut manifest = ManifestDocument::open(dir.path()).unwrap();
    let changes = finalize_via(&mut manifest.document, &imported).unwrap();
    if !changes.is_empty() {
        manifest.save().unwrap();
    }
    changes
}

#[test]
fn project_root_is_found_from_a_file_a_directory_or_not_at_all() {
    let dir = project_with("[project]\nname = \"demo\"\nversion = \"0.1.0\"\n");
    let root = dir.path().canonicalize().unwrap();
    let nested = root.join("src/util");
    fs::create_dir_all(&nested).unwrap();
    let file = nested.join("util.lis");
    fs::write(&file, "pub fn f() {}\n").unwrap();

    assert_eq!(find_project_root(&file).as_deref(), Some(root.as_path()));
    assert_eq!(find_project_root(&nested).as_deref(), Some(root.as_path()));
    assert_eq!(find_project_root(&root).as_deref(), Some(root.as_path()));

    let outside = tempfile::tempdir().unwrap();
    let orphan = outside.path().join("loose.lis");
    fs::write(&orphan, "fn main() {}\n").unwrap();
    assert_eq!(find_project_root(&orphan), None);
}

#[test]
fn a_malformed_table_is_an_error_not_an_empty_one() {
    let document: DocumentMut = "[dependencies.go]\n\"a.b/c\" = { nonsense = 1 }\n"
        .parse()
        .unwrap();

    assert!(go_dependencies_of_document(&document).is_err());
}

#[test]
fn a_key_go_would_refuse_is_not_a_dependency() {
    for key in [
        "fmt",
        "github.com//x",
        "GitHub.com/x/y",
        "example.com/lib/v1",
    ] {
        let dir = project_with(&format!(
            "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n\"{}\" = \"v1.0.0\"\n",
            key
        ));
        let error = parse_manifest(dir.path()).unwrap_err();
        assert!(
            error.contains("not a Go module path"),
            "{key} gave: {error}"
        );
    }

    let dir = project_with(
        "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n\"gopkg.in/yaml.v3\" = \"v3.0.1\"\n\"example.com/lib/v2\" = \"v2.0.0\"\n",
    );
    assert!(parse_manifest(dir.path()).is_ok());
}

#[test]
fn a_replacement_is_held_to_the_same_module_path_rule() {
    for entry in [
        "\"github.com//x\" = { replacement = \"example.com/y@v1.0.0\" }",
        "\"example.com/lib/v1\" = { replacement = \"example.com/y@v1.0.0\" }",
        "\"example.com/lib\" = { replacement = \"github.com//y@v1.0.0\" }",
        "\"example.com/lib\" = { replacement = \"example.com/y/v1@v1.0.0\" }",
        "\"github.com//x\" = { path = \"../local\" }",
    ] {
        let dir = project_with(&format!(
            "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n{}\n",
            entry
        ));
        let error = parse_manifest(dir.path()).unwrap_err();
        assert!(
            error.contains("not a Go module path"),
            "{entry} gave: {error}"
        );
    }

    let dir = project_with(
        "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n\"example.com/lib\" = { replacement = \"github.com/you/lib@v1.0.0\" }\n\"example.com/other\" = { path = \"../local\" }\n",
    );
    assert!(parse_manifest(dir.path()).is_ok());
}

#[test]
fn a_directory_named_like_the_manifest_is_not_a_project_root() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("lisette.toml")).unwrap();

    assert_eq!(find_project_root(dir.path()), None);
}

#[test]
fn promotes_transitive_still_imported() {
    let dir = project_with(
        r#"[project]
name = "demo"
version = "0.1.0"

[dependencies.go]
"github.com/gorilla/context" = { version = "v1.1.1", via = ["github.com/gorilla/mux"] }
"#,
    );

    let changes = finalize(&dir, &["github.com/gorilla/context"]);

    assert_eq!(changes.promoted, vec!["github.com/gorilla/context"]);
    let after = manifest_text(&dir);
    assert!(after.contains(r#""github.com/gorilla/context" = "v1.1.1""#));
    assert!(!after.contains("via"));
}

#[test]
fn removes_transitive_no_longer_imported() {
    let dir = project_with(
        r#"[project]
name = "demo"
version = "0.1.0"

[dependencies.go]
"github.com/gorilla/context" = { version = "v1.1.1", via = ["github.com/gorilla/mux"] }
"#,
    );

    let changes = finalize(&dir, &[]);

    assert_eq!(changes.removed, vec!["github.com/gorilla/context"]);
    assert!(!manifest_text(&dir).contains("gorilla/context"));
}

#[test]
fn keeps_transitive_with_remaining_parents() {
    let dir = project_with(
        r#"[project]
name = "demo"
version = "0.1.0"

[dependencies.go]
"github.com/gorilla/mux" = "v1.8.0"
"github.com/gorilla/context" = { version = "v1.1.1", via = ["github.com/gorilla/mux", "github.com/old/dead"] }
"#,
    );

    finalize(&dir, &[]);

    let after = manifest_text(&dir);
    assert!(after.contains("gorilla/context"));
    assert!(after.contains("gorilla/mux"));
    assert!(!after.contains("old/dead"));
}

#[test]
fn promotes_subpackage_via_longest_prefix() {
    let dir = project_with(
        r#"[project]
name = "demo"
version = "0.1.0"

[dependencies.go]
"k8s.io/api" = { version = "v0.30.0", via = ["k8s.io/client-go"] }
"#,
    );

    let changes = finalize(&dir, &["k8s.io/api/core/v1"]);

    assert_eq!(changes.promoted, vec!["k8s.io/api"]);
    assert!(manifest_text(&dir).contains(r#""k8s.io/api" = "v0.30.0""#));
}

#[test]
fn no_op_on_clean_manifest_is_byte_identical() {
    let dir = project_with(
        r#"[project]
name = "demo"
version = "0.1.0"

[dependencies.go]
"github.com/gorilla/mux" = "v1.8.0"
"#,
    );
    let before = manifest_text(&dir);

    let changes = finalize(&dir, &["github.com/gorilla/mux"]);

    assert!(changes.is_empty());
    assert_eq!(before, manifest_text(&dir));
}

fn go_table_of(dependencies: &str) -> DocumentMut {
    format!("[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n{dependencies}")
        .parse()
        .unwrap()
}

fn go_table_text(document: &DocumentMut) -> String {
    let text = document.to_string();
    let start = text.find("[dependencies.go]\n").unwrap() + "[dependencies.go]\n".len();
    text[start..].to_string()
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[test]
fn remove_unreachable_removes_an_orphan_cycle() {
    let mut document = go_table_of(
        r#""example.com/kept" = "v1.0.0"
"example.com/b" = { version = "v1.0.0", via = ["example.com/c"] }
"example.com/c" = { version = "v1.0.0", via = ["example.com/b"] }
"example.com/leaf" = { version = "v1.0.0", via = ["example.com/c"] }
"#,
    );

    let changes = remove_unreachable(&mut document, &[]).unwrap();

    assert_eq!(
        changes.removed,
        strings(&["example.com/b", "example.com/c", "example.com/leaf"])
    );
    assert_eq!(
        go_table_text(&document),
        "\"example.com/kept\" = \"v1.0.0\"\n"
    );
}

#[test]
fn remove_unreachable_keeps_an_imported_cycle_without_promoting_it() {
    let dependencies = r#""example.com/b" = { version = "v1.0.0", via = ["example.com/c"] }
"example.com/c" = { version = "v1.0.0", via = ["example.com/b"] }
"#;
    let mut document = go_table_of(dependencies);

    let changes = remove_unreachable(&mut document, &strings(&["example.com/c/sub"])).unwrap();

    assert!(changes.is_empty());
    assert_eq!(go_table_text(&document), dependencies);
}

#[test]
fn remove_unreachable_trims_an_imported_entry_and_keeps_its_live_parent() {
    let mut document = go_table_of(
        r#""example.com/a" = "v1.0.0"
"example.com/x" = { version = "v1.0.0", via = [] }
"example.com/b" = { version = "v1.0.0", via = ["example.com/a", "example.com/x"] }
"#,
    );

    let changes = remove_unreachable(&mut document, &strings(&["example.com/b"])).unwrap();

    assert_eq!(changes.removed, strings(&["example.com/x"]));
    assert!(changes.promoted.is_empty());
    assert_eq!(changes.trimmed.len(), 1);
    assert_eq!(changes.trimmed[0].module_path, "example.com/b");
    assert_eq!(
        changes.trimmed[0].removed_parents,
        strings(&["example.com/x"])
    );
    assert_eq!(
        go_table_text(&document),
        "\"example.com/a\" = \"v1.0.0\"\n\"example.com/b\" = { version = \"v1.0.0\", via = [\"example.com/a\"] }\n"
    );
}

#[test]
fn remove_unreachable_promotes_an_imported_entry_with_no_live_parent() {
    let mut document = go_table_of(
        r#""example.com/b" = { replacement = "example.com/fork@v1.2.0", via = ["example.com/gone"] }
"#,
    );

    let changes = remove_unreachable(&mut document, &strings(&["example.com/b"])).unwrap();

    assert_eq!(changes.promoted, strings(&["example.com/b"]));
    assert_eq!(
        go_table_text(&document),
        "\"example.com/b\" = { replacement = \"example.com/fork@v1.2.0\" }\n"
    );
}

#[test]
fn remove_unreachable_leaves_a_clean_manifest_unchanged() {
    let dependencies = r#""example.com/a" = "v1.0.0"
"example.com/b" = { version = "v1.0.0", via = ["example.com/a"] }
"#;
    let mut document = go_table_of(dependencies);

    let changes = remove_unreachable(&mut document, &[]).unwrap();

    assert!(changes.is_empty());
    assert_eq!(go_table_text(&document), dependencies);
}

#[test]
fn remove_unused_direct_keeps_imported_demotes_reached_and_removes_the_rest() {
    let mut document = go_table_of(
        r#""example.com/imported" = "v1.0.0"
"example.com/reached" = "v1.5.0"
"example.com/local" = { path = "../local" }
"example.com/unused" = "v1.0.0"
"example.com/transitive" = { version = "v1.0.0", via = ["example.com/unused"] }
"#,
    );
    let parents_by_module = HashMap::from([(
        "example.com/reached".to_string(),
        strings(&["example.com/imported"]),
    )]);

    let changes = remove_unused_direct(
        &mut document,
        &strings(&["example.com/imported/sub"]),
        &parents_by_module,
    )
    .unwrap();

    assert_eq!(changes.demoted, strings(&["example.com/reached"]));
    assert_eq!(
        changes.removed,
        strings(&["example.com/local", "example.com/unused"])
    );
    assert_eq!(
        go_table_text(&document),
        "\"example.com/imported\" = \"v1.0.0\"\n\"example.com/reached\" = { version = \"v1.5.0\", via = [\"example.com/imported\"] }\n\"example.com/transitive\" = { version = \"v1.0.0\", via = [\"example.com/unused\"] }\n"
    );
}

#[test]
fn find_module_for_pkg_picks_longest_declared_prefix() {
    let mut deps = BTreeMap::new();
    deps.insert(
        "k8s.io".to_string(),
        GoDependency::Remote {
            version: "v0.0.0".to_string(),
            via: None,
        },
    );
    deps.insert(
        "k8s.io/api".to_string(),
        GoDependency::Remote {
            version: "v0.30.0".to_string(),
            via: None,
        },
    );

    let (module, _) = find_module_for_package(&deps, "k8s.io/api/core/v1").unwrap();
    assert_eq!(module, "k8s.io/api");
    assert!(find_module_for_package(&deps, "example.com/other").is_none());
}

fn replacement_manifest(entry: &str) -> TempDir {
    project_with(&format!(
        "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies.go]\n{}\n",
        entry
    ))
}

#[test]
fn parses_replacement_entry() {
    let dir = replacement_manifest(
        r#""github.com/df-mc/dragonfly" = { replacement = "github.com/fork/dragonfly@v1.2.0" }"#,
    );
    let manifest = parse_manifest(dir.path()).unwrap();
    match &manifest.go_dependencies()["github.com/df-mc/dragonfly"] {
        GoDependency::Replaced {
            source: ReplacementSource::Module { path, version },
            via,
        } => {
            assert_eq!(path, "github.com/fork/dragonfly");
            assert_eq!(version, "v1.2.0");
            assert!(via.is_none());
        }
        other => panic!("expected Replaced module, got {:?}", other),
    }
}

#[test]
fn parses_multi_line_inline_table_with_trailing_comma() {
    let dir = replacement_manifest(
        "\"github.com/df-mc/dragonfly\" = {\n  version = \"v1.2.0\",\n  via = [\"github.com/x/y\"],\n}",
    );
    let manifest = parse_manifest(dir.path()).unwrap();
    match &manifest.go_dependencies()["github.com/df-mc/dragonfly"] {
        GoDependency::Remote { version, via } => {
            assert_eq!(version, "v1.2.0");
            assert_eq!(via.as_deref(), Some(&["github.com/x/y".to_string()][..]));
        }
        other => panic!("expected Remote, got {:?}", other),
    }
}

#[test]
fn parses_replacement_with_via() {
    let dir = replacement_manifest(
        r#""github.com/df-mc/dragonfly" = { replacement = "github.com/fork/dragonfly@v0.0.0-20260101000000-abcdef123456", via = ["github.com/x/y"] }"#,
    );
    let manifest = parse_manifest(dir.path()).unwrap();
    match &manifest.go_dependencies()["github.com/df-mc/dragonfly"] {
        GoDependency::Replaced {
            source: ReplacementSource::Module { version, .. },
            via,
        } => {
            assert_eq!(version, "v0.0.0-20260101000000-abcdef123456");
            assert_eq!(
                via.as_deref(),
                Some(["github.com/x/y".to_string()].as_slice())
            );
        }
        other => panic!("expected Replaced module, got {:?}", other),
    }
}

#[test]
fn parses_local_path_entry() {
    let dir = replacement_manifest(r#""example.com/me/foo" = { path = "../foo" }"#);
    let manifest = parse_manifest(dir.path()).unwrap();
    match &manifest.go_dependencies()["example.com/me/foo"] {
        GoDependency::Replaced {
            source: ReplacementSource::Local { path },
            via,
        } => {
            assert_eq!(path, "../foo");
            assert!(via.is_none());
        }
        other => panic!("expected Replaced local, got {:?}", other),
    }
}

#[test]
fn parses_local_path_entry_with_via() {
    let dir = replacement_manifest(
        r#""example.com/me/child" = { path = "../child", via = ["example.com/me/foo"] }"#,
    );
    let manifest = parse_manifest(dir.path()).unwrap();
    let deps = manifest.go_dependencies();
    assert_eq!(
        deps["example.com/me/child"].via().unwrap(),
        ["example.com/me/foo".to_string()].as_slice()
    );
}

#[test]
fn rejects_dotless_local_key_as_lisette_limitation() {
    let dir = replacement_manifest(r#""foo" = { path = "../foo" }"#);
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(error.contains("standard library"), "{}", error);
    assert!(
        error.contains("lisette limitation, not a Go rule"),
        "{}",
        error
    );
}

#[test]
fn rejects_path_combined_with_version_or_replacement() {
    let dir =
        replacement_manifest(r#""example.com/me/foo" = { path = "../foo", version = "v1.0.0" }"#);
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(error.contains("exactly one"), "{}", error);

    let dir = replacement_manifest(
        r#""example.com/me/foo" = { path = "../foo", replacement = "github.com/fork/foo@v1.0.0" }"#,
    );
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(error.contains("exactly one"), "{}", error);
}

#[test]
fn upsert_go_dependency_round_trips_local_shape() {
    let dir = replacement_manifest("");
    upsert_go_dependency(
        dir.path(),
        "example.com/me/foo",
        &GoDependency::Replaced {
            source: ReplacementSource::Local {
                path: "../foo".to_string(),
            },
            via: None,
        },
    )
    .unwrap();
    let after = manifest_text(&dir);
    assert!(
        after.contains(r#""example.com/me/foo" = { path = "../foo" }"#),
        "{}",
        after
    );

    let reparsed = parse_manifest(dir.path()).unwrap();
    assert!(matches!(
        reparsed.go_dependencies()["example.com/me/foo"],
        GoDependency::Replaced {
            source: ReplacementSource::Local { .. },
            ..
        }
    ));
}

#[test]
fn rejects_replacement_without_version() {
    let dir = replacement_manifest(
        r#""github.com/df-mc/dragonfly" = { replacement = "github.com/fork/dragonfly" }"#,
    );
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(error.contains("<module-path>@<version>"), "{}", error);
}

#[test]
fn rejects_replacement_with_non_third_party_key() {
    let dir = replacement_manifest(r#""dragon" = { replacement = "fork.example/dragon@v1.2.0" }"#);
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(error.contains("not a third-party module path"), "{}", error);
}

#[test]
fn rejects_replacement_with_non_third_party_replacement_path() {
    let dir =
        replacement_manifest(r#""example.com/dragon" = { replacement = "localfork@v1.2.0" }"#);
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(
        error.contains("`localfork`") && error.contains("not a third-party"),
        "{}",
        error
    );
}

#[test]
fn rejects_both_version_and_replacement() {
    let dir = replacement_manifest(
        r#""github.com/df-mc/dragonfly" = { version = "v1.0.0", replacement = "github.com/fork/dragonfly@v1.2.0" }"#,
    );
    let error = parse_manifest(dir.path()).unwrap_err();
    assert!(
        error.contains("exactly one of `version`, `replacement`, or `path`"),
        "{}",
        error
    );
}

#[test]
fn upsert_go_dependency_round_trips_replacement_shape() {
    let dir = replacement_manifest("");
    upsert_go_dependency(
        dir.path(),
        "github.com/df-mc/dragonfly",
        &GoDependency::Replaced {
            source: ReplacementSource::Module {
                path: "github.com/fork/dragonfly".to_string(),
                version: "v1.2.0".to_string(),
            },
            via: Some(vec!["github.com/x/y".to_string()]),
        },
    )
    .unwrap();
    let after = manifest_text(&dir);
    assert!(
            after.contains(
                r#""github.com/df-mc/dragonfly" = { replacement = "github.com/fork/dragonfly@v1.2.0", via = ["github.com/x/y"] }"#
            ),
            "{}",
            after
        );

    let reparsed = parse_manifest(dir.path()).unwrap();
    assert!(matches!(
        reparsed.go_dependencies()["github.com/df-mc/dragonfly"],
        GoDependency::Replaced { .. }
    ));
}

#[test]
fn validate_project_name_accepts_simple_and_module_path_names() {
    assert!(validate_project_name("hello").is_ok());
    assert!(validate_project_name("github.com/enquora-net/capp-ast").is_ok());
}

#[test]
fn validate_project_name_rejects_empty_elements_and_bad_chars() {
    assert!(validate_project_name("").is_err());
    assert!(validate_project_name("/github.com/x").is_err());
    assert!(validate_project_name("github.com/x/").is_err());
    assert!(validate_project_name("github.com//x").is_err());
    assert!(validate_project_name("has space").is_err());
}
