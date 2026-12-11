use std::collections::HashMap;

use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

const LSP_SOURCE: &str = "crates/lsp/src/";

const GROUPS: [&str; 3] = ["features", "runtime", "workspace"];

const RANKS: [(&str, usize); 34] = [
    ("protocol", 0),
    ("runtime/cancellation", 0),
    ("runtime/clock", 0),
    ("runtime/heap", 0),
    ("workspace/project", 0),
    ("features/traversal", 1),
    ("features/validation", 1),
    ("protocol/position", 1),
    ("workspace/analysis_key", 1),
    ("workspace/paths", 1),
    ("runtime/scheduler", 2),
    ("workspace/loader", 2),
    ("workspace/router", 2),
    ("features/patterns", 3),
    ("features/scope", 3),
    ("workspace/packages", 3),
    ("workspace/snapshot", 3),
    ("workspace/analysis", 4),
    ("workspace/document", 4),
    ("workspace/state", 4),
    ("workspace/watch", 4),
    ("features/code_action", 5),
    ("features/completion", 5),
    ("features/definition", 5),
    ("features/formatting", 5),
    ("features/hover", 5),
    ("features/inlay_hints", 5),
    ("features/references", 5),
    ("features/rename", 5),
    ("features/signature_help", 5),
    ("features/symbol", 5),
    ("runtime/lifecycle", 6),
    ("runtime/server", 6),
    ("runtime/session", 6),
];

fn layer(segments: &[String]) -> Option<String> {
    [2, 1]
        .into_iter()
        .filter_map(|length| segments.get(..length))
        .map(|prefix| prefix.join("/"))
        .find(|name| RANKS.iter().any(|(key, _)| key == name))
}

fn rank(layer: &str) -> Option<usize> {
    RANKS
        .iter()
        .find(|(name, _)| *name == layer)
        .map(|(_, rank)| *rank)
}

fn is_group_root(segments: &[String]) -> bool {
    segments.is_empty()
        || segments == ["lib"]
        || matches!(segments, [group] if GROUPS.contains(&group.as_str()))
}

#[test]
fn lsp_layers_use_only_lower_layers() {
    let files = source_files("crates/lsp/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/lsp/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("lsp has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures = Vec::new();
    for (path, text) in &files {
        let segments = file_segments(LSP_SOURCE, path);
        if is_group_root(&segments) {
            continue;
        }
        let Some(own) = layer(&segments) else {
            failures.push(format!("{path}: module has no rank"));
            continue;
        };
        let Some(own_rank) = rank(&own) else {
            continue;
        };
        for target in referenced_paths(LSP_SOURCE, path, text, &roots) {
            let Some(target_layer) = layer(&target) else {
                continue;
            };
            if target_layer == own {
                continue;
            }
            match rank(&target_layer) {
                Some(target_rank) if target_rank <= own_rank => {}
                _ => failures.push(format!(
                    "{path}: `{own}` uses `{target_layer}` ({})",
                    target.join("::")
                )),
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "each lsp module may use only modules of its own rank or lower ranks:\n{}",
        failures.join("\n")
    );
}

fn defined_type(line: &str) -> Option<&str> {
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

fn inherent_impl_type(line: &str) -> Option<&str> {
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
    let header = rest.strip_prefix(' ')?.split('{').next()?;
    if header.contains(" for ") {
        return None;
    }
    let end = header
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(header.len());
    Some(&header[..end])
}

#[test]
fn lsp_types_have_one_inherent_impl_block_per_file_in_their_own_rank() {
    let files = source_files("crates/lsp/src");
    let rank_of =
        |path: &str| layer(&file_segments(LSP_SOURCE, path)).and_then(|module| rank(&module));
    let mut homes: HashMap<&str, Vec<Option<usize>>> = HashMap::new();
    for (path, text) in &files {
        for name in text.lines().filter_map(defined_type) {
            homes.entry(name).or_default().push(rank_of(path));
        }
    }
    let mut failures = Vec::new();
    let mut blocks: HashMap<(&str, &str), usize> = HashMap::new();
    for (path, text) in &files {
        for line in text.lines() {
            let Some(name) = inherent_impl_type(line) else {
                continue;
            };
            *blocks.entry((path, line)).or_default() += 1;
            if homes
                .get(name)
                .is_some_and(|ranks| !ranks.contains(&rank_of(path)))
            {
                failures.push(format!(
                    "{path}: `impl {name}` belongs in the rank that defines `{name}`"
                ));
            }
        }
    }
    #[expect(clippy::iter_over_hash_type)]
    for ((path, header), count) in blocks {
        if count > 1 {
            failures.push(format!("{path}: {count} blocks open with `{header}`"));
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "each lsp type may have one inherent impl block per file, in the rank that defines it:\n{}",
        failures.join("\n")
    );
}
