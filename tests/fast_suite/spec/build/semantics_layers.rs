use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

const SEMANTICS_SOURCE: &str = "crates/semantics/src/";

const RANKS: [(&str, usize); 3] = [("model", 0), ("input", 1), ("types", 2)];

fn rank(module: &str) -> Option<usize> {
    RANKS
        .iter()
        .find(|(name, _)| *name == module)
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
        let Some(module) = segments.first() else {
            continue;
        };
        let Some(own_rank) = rank(module) else {
            continue;
        };
        for target in referenced_paths(SEMANTICS_SOURCE, path, text, &roots) {
            let Some(target_module) = target.first() else {
                continue;
            };
            if target_module == module {
                continue;
            }
            match rank(target_module) {
                Some(target_rank) if target_rank < own_rank => {}
                _ => failures.push(format!(
                    "{path}: `{module}` uses `{target_module}` ({})",
                    target.join("::")
                )),
            }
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
