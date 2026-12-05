use std::collections::BTreeMap;

pub(super) fn file_segments(source: &str, path: &str) -> Vec<String> {
    let relative = path.strip_prefix(source).unwrap_or(path);
    let mut segments: Vec<String> = relative
        .trim_end_matches(".rs")
        .split('/')
        .map(str::to_string)
        .collect();
    if segments.last().is_some_and(|last| last == "mod") {
        segments.pop();
    }
    segments
}

pub(super) fn identifier(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    text.split_at(end)
}

fn skip_whitespace(text: &str, position: usize) -> usize {
    position + (text[position..].len() - text[position..].trim_start().len())
}

fn skip_rename(text: &str, position: usize) -> usize {
    let start = skip_whitespace(text, position);
    let Some(rest) = text[start..].strip_prefix("as ") else {
        return position;
    };
    let alias_start = skip_whitespace(rest, 0);
    let (alias, _) = identifier(&rest[alias_start..]);
    start + "as ".len() + alias_start + alias.len()
}

fn use_tree(text: &str, prefix: &[String], out: &mut Vec<Vec<String>>) -> usize {
    let mut path = prefix.to_vec();
    let mut position = 0;
    loop {
        position = skip_whitespace(text, position);
        if text[position..].starts_with('{') {
            position += 1;
            loop {
                position = skip_whitespace(text, position);
                let rest = &text[position..];
                if rest.is_empty() {
                    return position;
                }
                if rest.starts_with('}') {
                    return position + 1;
                }
                let used = use_tree(rest, &path, out);
                position = skip_whitespace(text, position + used);
                if text[position..].starts_with(',') || used == 0 {
                    position += 1;
                }
            }
        }
        let (name, _) = identifier(&text[position..]);
        if name.is_empty() {
            out.push(path);
            return position;
        }
        path.push(name.to_string());
        position += name.len();
        if text[position..].starts_with("::") {
            position += 2;
        } else {
            out.push(path);
            return skip_rename(text, position);
        }
    }
}

pub(super) fn referenced_paths(
    source: &str,
    path: &str,
    text: &str,
    roots: &BTreeMap<String, Vec<String>>,
) -> Vec<Vec<String>> {
    let own = file_segments(source, path);
    let mut found = Vec::new();
    for (index, _) in text.match_indices("crate::") {
        if text[..index].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let mut paths = Vec::new();
        use_tree(&text[index + "crate::".len()..], &[], &mut paths);
        for segments in paths {
            match segments.first().and_then(|first| roots.get(first)) {
                Some(real) => found.push(real.clone()),
                None => found.push(segments),
            }
        }
    }
    for (index, _) in text.match_indices("super::") {
        if text[..index].ends_with("super::")
            || text[..index].ends_with(|c: char| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let mut rest = &text[index..];
        let mut base = own.clone();
        while let Some(after) = rest.strip_prefix("super::") {
            base.pop();
            rest = after;
        }
        let mut paths = Vec::new();
        use_tree(rest, &base, &mut paths);
        found.extend(paths);
    }
    found
}

pub(super) fn root_reexports(lib: &str) -> BTreeMap<String, Vec<String>> {
    let mut roots = BTreeMap::new();
    for line in lib.lines() {
        let Some(tree) = line.strip_prefix("pub use ") else {
            continue;
        };
        let mut paths = Vec::new();
        use_tree(tree, &[], &mut paths);
        for segments in paths {
            if let Some(name) = segments.last() {
                roots.insert(name.clone(), segments.clone());
            }
        }
    }
    roots
}
