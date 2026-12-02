use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};
use std::collections::HashMap;

const SEMANTICS_SOURCE: &str = "crates/semantics/src/";

const RANKS: [(&str, usize); 10] = [
    ("model", 0),
    ("input", 1),
    ("types", 2),
    ("task", 3),
    ("declare", 4),
    ("infer/core", 5),
    ("infer/rules", 6),
    ("infer/expressions", 7),
    ("settle", 8),
    ("driver", 9),
];

fn layer(segments: &[String]) -> Option<String> {
    let first = segments.first()?;
    match (first.as_str(), segments.get(1)) {
        ("infer", Some(second)) => Some(format!("infer/{second}")),
        ("infer", None) => None,
        _ => Some(first.clone()),
    }
}

fn rank(layer: &str) -> Option<usize> {
    RANKS
        .iter()
        .find(|(name, _)| *name == layer)
        .map(|(_, rank)| *rank)
}

#[test]
fn semantics_layers_use_only_lower_layers() {
    let files = source_files("crates/semantics/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/semantics/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("semantics has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures = Vec::new();
    for (path, text) in &files {
        let segments = file_segments(SEMANTICS_SOURCE, path);
        let Some(module) = layer(&segments) else {
            continue;
        };
        let Some(own_rank) = rank(&module) else {
            continue;
        };
        for target in referenced_paths(SEMANTICS_SOURCE, path, text, &roots) {
            let Some(target_module) = layer(&target) else {
                continue;
            };
            if target_module == module {
                continue;
            }
            if matches!(rank(&target_module), Some(target_rank) if target_rank < own_rank) {
                continue;
            }
            failures.push(format!(
                "{path}: `{module}` uses `{target_module}` ({})",
                target.join("::")
            ));
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "each semantics layer may use only lower layers:\n{}",
        failures.join("\n")
    );
}

fn implemented_type(line: &str) -> Option<&str> {
    let mut rest = line.strip_prefix("impl")?;
    if let Some(generics) = rest.strip_prefix('<') {
        let mut depth = 1;
        let end = generics.find(|c: char| {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        rest = &generics[end + 1..];
    }
    let rest = rest.strip_prefix(' ')?;
    let header = rest.split('{').next()?;
    let target = header.rsplit(" for ").next()?.trim();
    let path_end = target
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
        .unwrap_or(target.len());
    target[..path_end].rsplit("::").next()
}

fn defined_type(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let rest = ["pub(crate) ", "pub(super) ", "pub "]
        .iter()
        .find_map(|visibility| line.strip_prefix(visibility))
        .unwrap_or(line);
    let rest = rest
        .strip_prefix("struct ")
        .or_else(|| rest.strip_prefix("enum "))?;
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

#[test]
fn semantics_types_are_implemented_in_their_own_layer() {
    let files = source_files("crates/semantics/src");
    let mut homes: HashMap<String, Vec<String>> = HashMap::new();
    for (path, text) in &files {
        let Some(module) = file_segments(SEMANTICS_SOURCE, path).into_iter().next() else {
            continue;
        };
        for name in text.lines().filter_map(defined_type) {
            homes
                .entry(name.to_string())
                .or_default()
                .push(module.clone());
        }
    }
    let mut failures = Vec::new();
    for (path, text) in &files {
        let Some(module) = file_segments(SEMANTICS_SOURCE, path).into_iter().next() else {
            continue;
        };
        for line in text.lines() {
            let Some(name) = implemented_type(line) else {
                continue;
            };
            let Some(owners) = homes.get(name) else {
                continue;
            };
            if !owners.contains(&module) {
                failures.push(format!(
                    "{path}: `impl {name}` belongs in `{}`",
                    owners.join("` or `")
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "each type may have impl blocks only in the layer that defines it:\n{}",
        failures.join("\n")
    );
}
