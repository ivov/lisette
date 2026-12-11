use std::collections::HashMap;

use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

const DEPS_SOURCE: &str = "crates/deps/src/";

const RANKS: [(&str, usize); 9] = [
    ("go_package", 0),
    ("module_path", 0),
    ("package_kind", 0),
    ("typedef_cache", 0),
    ("version", 1),
    ("project_manifest", 2),
    ("dependency_table", 3),
    ("local_source", 3),
    ("typedef_locator", 4),
];

fn layer(segments: &[String]) -> Option<String> {
    let first = segments.first()?;
    RANKS
        .iter()
        .any(|(name, _)| name == first)
        .then(|| first.clone())
}

fn rank(layer: &str) -> Option<usize> {
    RANKS
        .iter()
        .find(|(name, _)| *name == layer)
        .map(|(_, rank)| *rank)
}

fn declared_modules(lib: &str) -> Vec<String> {
    lib.lines()
        .filter_map(|line| {
            let line = line.strip_prefix("pub ").unwrap_or(line);
            line.strip_prefix("mod ")?
                .strip_suffix(';')
                .map(str::to_string)
        })
        .collect()
}

#[test]
fn deps_layers_use_only_lower_layers() {
    let files = source_files("crates/deps/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/deps/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("deps has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures: Vec<String> = declared_modules(lib)
        .into_iter()
        .filter(|module| !RANKS.iter().any(|(name, _)| name == module))
        .map(|module| format!("module `{module}` has no rank"))
        .collect();
    for (path, text) in &files {
        let Some(own) = layer(&file_segments(DEPS_SOURCE, path)) else {
            continue;
        };
        let Some(own_rank) = rank(&own) else {
            failures.push(format!("{path}: module `{own}` has no rank"));
            continue;
        };
        for target in referenced_paths(DEPS_SOURCE, path, text, &roots) {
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
        "each deps module may use only modules of its own rank or lower ranks:\n{}",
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
fn deps_types_have_one_inherent_impl_block_per_file_in_their_own_rank() {
    let files = source_files("crates/deps/src");
    let rank_of =
        |path: &str| layer(&file_segments(DEPS_SOURCE, path)).and_then(|module| rank(&module));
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
        "each deps type may have one inherent impl block per file, in the rank that defines it:\n{}",
        failures.join("\n")
    );
}
