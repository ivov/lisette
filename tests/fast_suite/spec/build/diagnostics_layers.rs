use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

const DIAGNOSTICS_SOURCE: &str = "crates/diagnostics/src/";

const RANKS: [(&str, usize); 9] = [
    ("model", 0),
    ("text", 0),
    ("render", 1),
    ("attribute", 2),
    ("emit", 2),
    ("parse", 2),
    ("resolve", 3),
    ("infer", 4),
    ("lint", 5),
];

fn rank(layer: &str) -> Option<usize> {
    RANKS
        .iter()
        .find(|(name, _)| *name == layer)
        .map(|(_, rank)| *rank)
}

#[test]
fn diagnostics_layers_use_only_lower_layers() {
    let files = source_files("crates/diagnostics/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/diagnostics/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("diagnostics has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures = Vec::new();
    for (path, text) in &files {
        let segments = file_segments(DIAGNOSTICS_SOURCE, path);
        let Some(layer) = segments.first().filter(|layer| *layer != "lib") else {
            continue;
        };
        let Some(own_rank) = rank(layer) else {
            failures.push(format!("{path}: module `{layer}` has no layer in `RANKS`"));
            continue;
        };
        for target in referenced_paths(DIAGNOSTICS_SOURCE, path, text, &roots) {
            let Some(target_layer) = target.first() else {
                continue;
            };
            if target_layer == layer {
                continue;
            }
            match rank(target_layer) {
                Some(target_rank) if target_rank < own_rank => {}
                _ => failures.push(format!(
                    "{path}: `{layer}` uses `{target_layer}` ({})",
                    target.join("::")
                )),
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "each diagnostics layer may use only lower layers:\n{}",
        failures.join("\n")
    );
}
