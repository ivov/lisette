use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

const SEMANTICS_SOURCE: &str = "crates/semantics/src/";

const RANKS: [(&str, usize); 9] = [
    ("model", 0),
    ("input", 1),
    ("types", 2),
    ("task", 3),
    ("declare", 4),
    ("infer/core", 5),
    ("infer/expressions", 6),
    ("finish", 7),
    ("driver", 8),
];

const UPWARD_ALLOWED: [(&str, &str); 5] = [
    ("declare/generic_bounds.rs", "infer/core"),
    ("declare/go.rs", "driver"),
    ("infer/expressions/loops.rs", "finish"),
    ("infer/expressions/propagate.rs", "finish"),
    ("task/mod.rs", "declare"),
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
    let mut allowed_seen = Vec::new();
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
            let relative = path.strip_prefix(SEMANTICS_SOURCE).unwrap_or(path);
            if UPWARD_ALLOWED.contains(&(relative, target_module.as_str())) {
                allowed_seen.push((relative, target_module));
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
    let stale: Vec<_> = UPWARD_ALLOWED
        .iter()
        .filter(|(file, target)| {
            !allowed_seen
                .iter()
                .any(|(seen_file, seen_target)| seen_file == file && seen_target == target)
        })
        .collect();
    assert!(
        stale.is_empty(),
        "remove these entries from UPWARD_ALLOWED: {stale:?}"
    );
}
