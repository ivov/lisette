use std::collections::HashMap;

use super::package_namespace::source_files;
use super::use_paths::{file_segments, referenced_paths, root_reexports};

const SYNTAX_SOURCE: &str = "crates/syntax/src/";

const RANKS: [(&str, usize); 24] = [
    ("casing", 0),
    ("collections", 0),
    ("doc_text", 0),
    ("go_platform", 0),
    ("package_id", 0),
    ("cycle_walk", 0),
    ("ast", 1),
    ("stringify", 1),
    ("resolution", 1),
    ("types", 1),
    ("parse_error", 2),
    ("lex", 3),
    ("attributes", 4),
    ("constant/value", 4),
    ("dependency_block", 4),
    ("imports", 4),
    ("parse", 5),
    ("struct_tags", 5),
    ("program", 6),
    ("type_queries", 6),
    ("containment", 7),
    ("display_form", 7),
    ("go_names", 7),
    ("constant/evaluation", 8),
];

fn layer(segments: &[String]) -> Option<String> {
    let first = segments.first()?;
    if first == "constant" {
        return segments.get(1).map(|second| format!("{first}/{second}"));
    }
    RANKS
        .iter()
        .any(|(name, _)| name.split('/').next() == Some(first.as_str()))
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
fn syntax_layers_use_only_lower_layers() {
    let files = source_files("crates/syntax/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/syntax/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("syntax has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures: Vec<String> = declared_modules(lib)
        .into_iter()
        .filter(|module| module != "size_assertions")
        .filter(|module| {
            !RANKS
                .iter()
                .any(|(name, _)| name.split('/').next() == Some(module))
        })
        .map(|module| format!("module `{module}` has no rank"))
        .collect();
    for (path, text) in &files {
        let Some(own) = layer(&file_segments(SYNTAX_SOURCE, path)) else {
            continue;
        };
        let Some(own_rank) = rank(&own) else {
            failures.push(format!("{path}: module `{own}` has no rank"));
            continue;
        };
        for target in referenced_paths(SYNTAX_SOURCE, path, text, &roots) {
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
        "each syntax module may use only modules of its own rank or lower ranks:\n{}",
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
fn syntax_types_have_one_inherent_impl_block_per_file_in_their_own_rank() {
    let files = source_files("crates/syntax/src");
    let rank_of =
        |path: &str| layer(&file_segments(SYNTAX_SOURCE, path)).and_then(|module| rank(&module));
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
        "each syntax type may have one inherent impl block per file, in the rank that defines it:\n{}",
        failures.join("\n")
    );
}
