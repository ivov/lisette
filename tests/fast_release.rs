use std::collections::{BTreeSet, HashSet};
use std::process::Command;

use serde::Deserialize;
use std::env;
use std::fs;
use std::path::PathBuf;
use stdlib::Target;
use toml_edit::de as toml_de;

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    dependencies: Vec<Dep>,
}

#[derive(Deserialize)]
struct Dep {
    name: String,
    req: String,
    kind: Option<String>,
}

/// Internal sibling crates must be exact-pinned so registry installs of an older
/// `lisette` cannot resolve newer sibling libraries and mix releases.
#[test]
fn internal_crate_deps_are_exact_pinned() {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
            manifest,
        ])
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let metadata: Metadata = serde_json::from_slice(&output.stdout).expect("parse cargo metadata");

    let members: HashSet<&str> = metadata.packages.iter().map(|p| p.name.as_str()).collect();

    let mut violations = Vec::new();
    for package in &metadata.packages {
        let expected = format!("={}", package.version);
        for dep in &package.dependencies {
            let is_sibling = members.contains(dep.name.as_str());
            let is_propagated = matches!(dep.kind.as_deref(), None | Some("build"));
            if is_sibling && is_propagated && dep.req != expected {
                violations.push(format!(
                    "{} -> {}: requirement `{}`, expected `{}`",
                    package.name, dep.name, dep.req, expected
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "internal crate dependencies must be exact-pinned to the workspace version:\n{}",
        violations.join("\n")
    );
}

#[derive(Deserialize)]
struct DistWorkspace {
    dist: Dist,
}

#[derive(Deserialize)]
struct Dist {
    targets: Vec<String>,
}

fn go_target(triple: &str) -> Option<Target> {
    let (architecture, platform) = triple.split_once('-')?;

    let goarch = match architecture {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return None,
    };

    let goos = if platform.contains("linux") {
        "linux"
    } else if platform.contains("darwin") {
        "darwin"
    } else if platform.contains("windows") {
        "windows"
    } else {
        return None;
    };

    Some(Target::new(goos, goarch))
}

#[test]
fn released_platforms_resolve_go_stdlib_packages() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../dist-workspace.toml");
    let text = fs::read_to_string(path).expect("read dist-workspace.toml");
    let workspace: DistWorkspace = toml_de::from_str(&text).expect("parse dist-workspace.toml");

    assert!(
        !workspace.dist.targets.is_empty(),
        "dist-workspace.toml lists no release targets"
    );

    let mut failures = Vec::new();
    let mut targets = Vec::new();
    for triple in &workspace.dist.targets {
        match go_target(triple) {
            Some(target) => targets.push(target),
            None => failures.push(format!("{}: no GOOS/GOARCH mapping", triple)),
        }
    }

    let mut packages = BTreeSet::new();
    for &target in &targets {
        packages.extend(stdlib::get_go_stdlib_packages(target));
    }

    for &target in &targets {
        for &package in &packages {
            if stdlib::get_go_stdlib_package_targets(package).is_some() {
                continue;
            }
            if stdlib::get_go_stdlib_typedef(package, target).is_none() {
                failures.push(format!("{}: no typedef for `{}`", target, package));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "every platform in dist-workspace.toml needs a GOOS/GOARCH mapping in `go_target` and Go stdlib typedefs. For a missing typedef, add the target to `_supported-targets` in the justfile, then run `just generate-stdlib-typedefs $(just _stdlib-typedef-version)`:\n{}",
        failures.join("\n")
    );
}

#[test]
fn error_tokens_come_from_reported_diagnostics() {
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates");
    let mut callers = BTreeSet::new();
    let mut pending = vec![PathBuf::from(crates)];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "target") {
                    pending.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs")
                || path.to_string_lossy().ends_with("tests.rs")
            {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            let outside_tests = source
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or_default();
            if outside_tests.contains("ErrorReported::unchecked") {
                let relative = path.strip_prefix(crates).unwrap();
                callers.insert(relative.to_string_lossy().into_owned());
            }
        }
    }

    let expected: BTreeSet<String> = ["diagnostics/src/sink.rs", "syntax/src/parse/mod.rs"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(
        callers, expected,
        "only the diagnostic sink and the parser can create an `ErrorReported` token"
    );
}

#[test]
fn operators_compare_types_only_through_relate() {
    let directory = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../crates/semantics/src/infer/expressions/operators"
    );
    let comparisons = fs::read_dir(directory)
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .flat_map(|source| {
            source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .map(|line| line.matches(" == ").count() + line.matches(" != ").count())
                .collect::<Vec<_>>()
        })
        .sum::<usize>();
    assert_eq!(
        comparisons, 10,
        "a new `==` or `!=` in `operators`: compare two types with `relate::identical`, and update this count only for a comparison of other values"
    );
}

fn calls_free_function(source: &str, name: &str) -> bool {
    source.match_indices(&format!("{name}(")).any(|(index, _)| {
        let before = source[..index].trim_end_matches(char::is_whitespace);
        let previous = source[..index].chars().next_back();
        !before.ends_with("fn")
            && previous.is_none_or(|character| {
                character != '.' && character != '_' && !character.is_alphanumeric()
            })
    })
}

#[test]
fn only_store_unalias_removes_aliases_in_semantics() {
    let semantics = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates/semantics/src");
    let mut callers = BTreeSet::new();
    let mut pending = vec![PathBuf::from(semantics)];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            if ["unalias", "unaliased", "unaliased_cached"]
                .iter()
                .any(|name| calls_free_function(&source, name))
            {
                let relative = path.strip_prefix(semantics).unwrap();
                callers.insert(relative.to_string_lossy().into_owned());
            }
        }
    }

    let expected: BTreeSet<String> = ["model/store/unalias.rs", "types/promotion/mod.rs"]
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(
        callers, expected,
        "semantics removes aliases only through `Store::unaliased` in `model::store`, which gives an `Unaliased`"
    );
}
