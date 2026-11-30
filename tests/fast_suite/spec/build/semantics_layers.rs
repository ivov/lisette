use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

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

const CONTEXT_HOMES: [(&str, &str); 3] = [
    ("TaskState", "task"),
    ("Declarer", "declare"),
    ("InferCtx", "infer"),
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

#[test]
fn semantics_context_types_are_implemented_in_their_own_layer() {
    let mut failures = Vec::new();
    for (path, text) in source_files("crates/semantics/src") {
        let segments = file_segments(SEMANTICS_SOURCE, &path);
        let Some(module) = segments.first() else {
            continue;
        };
        for line in text.lines() {
            let Some(name) = implemented_type(line) else {
                continue;
            };
            let Some((_, home)) = CONTEXT_HOMES.iter().find(|(owner, _)| *owner == name) else {
                continue;
            };
            if module != home {
                failures.push(format!("{path}: `impl {name}` belongs in `{home}`"));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "each context type may have impl blocks only in its own layer:\n{}",
        failures.join("\n")
    );
}
