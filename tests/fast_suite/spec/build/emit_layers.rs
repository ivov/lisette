use std::collections::BTreeMap;

use super::package_namespace::source_files;
use super::use_paths::{file_segments, identifier, referenced_paths, root_reexports};

const EMIT_SOURCE: &str = "crates/emit/src/";

const RANKS: [(&str, usize); 11] = [
    ("target/names", 0),
    ("target/types", 1),
    ("target/ir", 2),
    ("lookup/facts", 3),
    ("lookup/state", 4),
    ("finish", 5),
    ("output/render", 5),
    ("lowering/value_plans", 6),
    ("lowering/planner", 7),
    ("lowering", 8),
    ("lowering/driver", 9),
];

fn rank(module: &str) -> Option<usize> {
    RANKS
        .iter()
        .find(|(name, _)| *name == module)
        .map(|(_, rank)| *rank)
}

fn module_of(segments: &[String]) -> Option<String> {
    match segments {
        [first, ..] if ["lowering", "finish"].contains(&first.as_str()) => Some(first.clone()),
        [first, second, ..] if ["target", "lookup", "output"].contains(&first.as_str()) => {
            Some(format!("{first}/{second}"))
        }
        _ => None,
    }
}

fn layer_of(segments: &[String]) -> Option<String> {
    match segments {
        [first, second, ..]
            if first == "lowering"
                && ["value_plans", "planner", "driver"].contains(&second.as_str()) =>
        {
            Some(format!("{first}/{second}"))
        }
        _ => module_of(segments),
    }
}

#[test]
fn emit_layers_use_only_lower_layers() {
    let files = source_files("crates/emit/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/emit/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("emit has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures = Vec::new();
    for (path, text) in &files {
        let Some(module) = layer_of(&file_segments(EMIT_SOURCE, path)) else {
            continue;
        };
        let Some(own_rank) = rank(&module) else {
            failures.push(format!("{path}: module `{module}` has no layer in `RANKS`"));
            continue;
        };
        for segments in referenced_paths(EMIT_SOURCE, path, text, &roots) {
            if segments == ["lowering"] {
                continue;
            }
            let Some(target) = layer_of(&segments) else {
                continue;
            };
            if target == module {
                continue;
            }
            match rank(&target) {
                Some(target_rank) if target_rank < own_rank => {}
                _ => failures.push(format!(
                    "{path}: `{module}` uses `{target}` ({})",
                    segments.join("::")
                )),
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "each emit module may use only modules in lower layers:\n{}",
        failures.join("\n")
    );
}

const RENDER_IN_LOWERING: [(&str, &str); 2] = [
    (
        "crates/emit/src/lowering/calls/native_constructors.rs",
        "rendered",
    ),
    (
        "crates/emit/src/lowering/expressions/literals.rs",
        "rendered",
    ),
];

#[test]
fn emit_lowering_leaves_go_text_to_the_printer() {
    let files = source_files("crates/emit/src");
    let lib = files
        .iter()
        .find(|(path, _)| path == "crates/emit/src/lib.rs")
        .map(|(_, text)| text.as_str())
        .expect("emit has a lib.rs");
    let roots = root_reexports(lib);
    let mut failures = Vec::new();
    for (path, text) in &files {
        let Some(layer) = layer_of(&file_segments(EMIT_SOURCE, path)) else {
            continue;
        };
        if !layer.starts_with("lowering") || layer == "lowering/driver" {
            continue;
        }
        for segments in referenced_paths(EMIT_SOURCE, path, text, &roots) {
            if layer_of(&segments).as_deref() != Some("output/render") {
                continue;
            }
            let item = segments.last().map_or("", String::as_str);
            if !RENDER_IN_LOWERING.contains(&(path.as_str(), item)) {
                failures.push(format!("{path}: uses `{}`", segments.join("::")));
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "lowering builds IR and only `output/render` writes Go text:\n{}",
        failures.join("\n")
    );
}

fn strip_visibility(line: &str) -> (&str, Option<&str>) {
    let Some(rest) = line.strip_prefix("pub") else {
        return (line, None);
    };
    if let Some(inner) = rest.strip_prefix('(') {
        let end = inner.find(')').unwrap_or(inner.len());
        let after = inner.get(end + 1..).unwrap_or("").trim_start();
        return (after, Some(&inner[..end]));
    }
    (rest.trim_start(), Some("crate"))
}

fn last_type_segment(text: &str) -> String {
    let text = text.trim_start_matches(['&', ' ']);
    let text = text.strip_prefix("mut ").unwrap_or(text);
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
        .unwrap_or(text.len());
    text[..end].rsplit("::").next().unwrap_or("").to_string()
}

fn defined_types(files: &[(String, String)]) -> BTreeMap<String, Vec<String>> {
    let mut types: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, text) in files {
        let Some(module) = module_of(&file_segments(EMIT_SOURCE, path)) else {
            continue;
        };
        for line in text.lines() {
            let (item, _) = strip_visibility(line.trim_start());
            for keyword in ["struct ", "enum ", "type ", "trait "] {
                if let Some(rest) = item.strip_prefix(keyword) {
                    let (name, _) = identifier(rest);
                    types
                        .entry(name.to_string())
                        .or_default()
                        .push(module.clone());
                }
            }
        }
    }
    types
}

fn impl_target(header: &str) -> (bool, String) {
    let mut rest = header.trim_start().trim_start_matches("impl");
    if rest.starts_with('<') {
        let mut depth = 0;
        for (index, c) in rest.char_indices() {
            depth += match c {
                '<' => 1,
                '>' => -1,
                _ => 0,
            };
            if depth == 0 {
                rest = &rest[index + 1..];
                break;
            }
        }
    }
    let rest = rest.split(" where").next().unwrap_or(rest);
    let rest = rest.trim_end_matches(['{', ' ']);
    match rest.split_once(" for ") {
        Some((_, target)) => (true, last_type_segment(target)),
        None => (false, last_type_segment(rest)),
    }
}

fn visible_outside(path: &str, module: &str, restriction: &str) -> bool {
    let scope = match restriction {
        "self" => return false,
        "crate" => return true,
        "super" => {
            let mut segments = file_segments(EMIT_SOURCE, path);
            segments.pop();
            segments
        }
        other => match other.strip_prefix("in crate::") {
            Some(scope) => scope.split("::").map(str::to_string).collect(),
            None => return true,
        },
    };
    module_of(&scope).is_none_or(|scope_module| scope_module != module)
}

#[test]
fn emit_types_get_callable_methods_only_from_their_own_module() {
    let files = source_files("crates/emit/src");
    let types = defined_types(&files);
    let mut failures = Vec::new();
    for (path, text) in &files {
        let Some(module) = module_of(&file_segments(EMIT_SOURCE, path)) else {
            continue;
        };
        for block in impl_blocks(text) {
            let Some(homes) = types.get(&block.target) else {
                continue;
            };
            if homes.contains(&module) {
                continue;
            }
            let exposed = block.is_trait
                || block.body.iter().any(|body_line| {
                    let (item, restriction) = strip_visibility(body_line.trim_start());
                    item.starts_with("fn ")
                        && restriction.is_some_and(|scope| visible_outside(path, &module, scope))
                });
            if exposed {
                failures.push(format!(
                    "{path}:{}: `{module}` adds callable methods to `{}` from `{}`",
                    block.line,
                    block.target,
                    homes.join("`, `")
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "add a method to a type in the module that defines the type, or keep it private to its own module:\n{}",
        failures.join("\n")
    );
}

struct ImplBlock<'t> {
    line: usize,
    body_start: usize,
    is_trait: bool,
    target: String,
    body: Vec<&'t str>,
}

fn impl_blocks(text: &str) -> Vec<ImplBlock<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    let mut blocks = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !line.trim_start().starts_with("impl") {
            continue;
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        let header_end = (index..lines.len())
            .find(|&end| lines[end].trim_end().ends_with('{'))
            .unwrap_or(index);
        let header = lines[index..=header_end].join(" ");
        let (is_trait, target) = impl_target(&header);
        let closing = format!("{indent}}}");
        let body = lines[header_end + 1..]
            .iter()
            .take_while(|body_line| **body_line != closing)
            .copied()
            .collect();
        blocks.push(ImplBlock {
            line: index + 1,
            body_start: header_end + 2,
            is_trait,
            target,
            body,
        });
    }
    blocks
}

fn self_calls(line: &str) -> Vec<&str> {
    line.match_indices("self.")
        .filter(|(index, _)| {
            !line[..*index].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.')
        })
        .filter_map(|(index, _)| {
            let (name, rest) = identifier(&line[index + "self.".len()..]);
            (!name.is_empty() && (rest.starts_with('(') || rest.starts_with("::<"))).then_some(name)
        })
        .collect()
}

#[test]
fn emit_methods_call_only_methods_from_lower_layers() {
    let files = source_files("crates/emit/src");
    let mut homes: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (path, text) in &files {
        let Some(own_rank) =
            layer_of(&file_segments(EMIT_SOURCE, path)).and_then(|layer| rank(&layer))
        else {
            continue;
        };
        for block in impl_blocks(text) {
            if block.is_trait {
                continue;
            }
            for body_line in &block.body {
                let (item, _) = strip_visibility(body_line.trim_start());
                if let Some(rest) = item.strip_prefix("fn ") {
                    let (name, _) = identifier(rest);
                    homes
                        .entry((block.target.clone(), name.to_string()))
                        .or_default()
                        .push(own_rank);
                }
            }
        }
    }
    let mut failures = Vec::new();
    for (path, text) in &files {
        let Some(layer) = layer_of(&file_segments(EMIT_SOURCE, path)) else {
            continue;
        };
        let Some(own_rank) = rank(&layer) else {
            continue;
        };
        for block in impl_blocks(text) {
            for (offset, body_line) in block.body.iter().enumerate() {
                for name in self_calls(body_line) {
                    let key = (block.target.clone(), name.to_string());
                    let Some(ranks) = homes.get(&key) else {
                        continue;
                    };
                    if ranks.iter().all(|home_rank| *home_rank > own_rank) {
                        failures.push(format!(
                            "{path}:{}: `{layer}` calls `{}::{name}` from a higher layer",
                            block.body_start + offset,
                            block.target
                        ));
                    }
                }
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "a method may call only methods that its own layer or a lower layer defines:\n{}",
        failures.join("\n")
    );
}

#[test]
fn emit_exempts_only_owner_modules_from_disallowed_methods() {
    let files = source_files("crates/emit/src");
    let mut failures = Vec::new();
    for (path, text) in &files {
        if matches!(
            layer_of(&file_segments(EMIT_SOURCE, path)).as_deref(),
            Some("lookup/facts" | "lowering/value_plans")
        ) {
            continue;
        }
        for (index, line) in text.lines().enumerate() {
            if line.contains("clippy::disallowed_methods") {
                failures.push(format!("{path}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "go through the owner in `lookup/facts` or `lowering/value_plans` instead of exempting code from `disallowed_methods`:\n{}",
        failures.join("\n")
    );
}

fn lines_outside_owners(needle: &str, owners: &[(&str, &str)]) -> Vec<String> {
    let mut failures = Vec::new();
    for (path, text) in &source_files("crates/emit/src") {
        let mut function = "";
        for (index, line) in text.lines().enumerate() {
            if let Some((_, rest)) = line.split_once("fn ") {
                function = identifier(rest).0;
            }
            if line.contains(needle) && !owners.contains(&(path.as_str(), function)) {
                failures.push(format!("{path}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    failures
}

#[test]
fn emit_lowering_splits_a_block_only_through_block_items() {
    let failures = lines_outside_owners(
        "items.split_last()",
        &[
            (
                "crates/emit/src/lowering/statements/blocks.rs",
                "block_items",
            ),
            (
                "crates/emit/src/lowering/control_flow/try_recover_blocks.rs",
                "lower_try_items",
            ),
            (
                "crates/emit/src/lowering/control_flow/try_recover_blocks.rs",
                "lower_recover_body_block",
            ),
        ],
    );
    assert!(
        failures.is_empty(),
        "split a block into items and a tail with `block_items`, which gives `{{}}` a unit tail:\n{}",
        failures.join("\n")
    );
}

#[test]
fn emit_decides_the_box_form_only_in_box_layouts() {
    let failures = lines_outside_owners(
        "SlotOrigin::GoAny",
        &[
            (
                "crates/emit/src/lookup/facts/type_layouts.rs",
                "box_layouts",
            ),
            (
                "crates/emit/src/lookup/facts/return_abi_rules.rs",
                "slot_return_abi",
            ),
        ],
    );
    assert!(
        failures.is_empty(),
        "decide the Go form of a boxed value with `EmitFacts::box_layouts`:\n{}",
        failures.join("\n")
    );
}

#[test]
fn emit_reads_the_range_fact_only_through_indexed_form() {
    let failures = lines_outside_owners(
        ".range_kind()",
        &[("crates/emit/src/lookup/facts/emit_facts.rs", "indexed_form")],
    );
    assert!(
        failures.is_empty(),
        "decide between an element and a sub-slice with `EmitFacts::indexed_form`:\n{}",
        failures.join("\n")
    );
}
