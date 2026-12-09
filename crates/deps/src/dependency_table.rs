use std::collections::BTreeMap;
use std::ops::Range;

use crate::module_path;
use crate::project_manifest::GoDependency;
use crate::version::{check_version_matches_path, is_exact_version};
use toml_edit::de;

#[derive(Debug)]
pub struct DependencyTable {
    entries: BTreeMap<String, DependencyEntry>,
    document: toml_edit::Document<String>,
}

#[derive(Debug)]
struct DependencyEntry {
    dependency: GoDependency,
    span: Option<Range<usize>>,
}

impl DependencyTable {
    pub fn dependencies(&self) -> impl Iterator<Item = (&str, &GoDependency)> {
        self.entries
            .iter()
            .map(|(module_path, entry)| (module_path.as_str(), &entry.dependency))
    }

    pub fn into_dependencies(self) -> BTreeMap<String, GoDependency> {
        self.entries
            .into_iter()
            .map(|(module_path, entry)| (module_path, entry.dependency))
            .collect()
    }

    pub fn dependency_span(&self, module_path: &str) -> Option<&Range<usize>> {
        self.entries.get(module_path)?.span.as_ref()
    }

    pub fn into_document(self) -> toml_edit::DocumentMut {
        self.document.into_mut()
    }
}

pub struct TableError {
    pub message: String,
    pub range: Option<Range<usize>>,
}

impl TableError {
    fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            range: None,
        }
    }
}

const TABLE: &str = "dependencies";
const GO: &str = "go";

pub fn parse_dependency_table(text: &str) -> Result<DependencyTable, TableError> {
    let document = toml_edit::Document::parse(text.to_owned()).map_err(|error| TableError {
        message: error.message().to_string(),
        range: error.span(),
    })?;

    for (key, _) in document.iter() {
        if key != TABLE {
            return Err(TableError::plain(format!(
                "`[{}]` is not allowed here, only `[dependencies.go]`",
                key
            )));
        }
    }

    let Some(dependencies) = document.get(TABLE) else {
        return Ok(DependencyTable {
            entries: BTreeMap::new(),
            document,
        });
    };

    for (key, _) in dependencies.as_table().into_iter().flat_map(|t| t.iter()) {
        if key != GO {
            return Err(TableError::plain(format!(
                "`[dependencies.{}]` is not allowed here, only `[dependencies.go]`",
                key
            )));
        }
    }

    let entries = match dependencies.get(GO) {
        Some(go) => {
            let spans = entry_spans(go);
            deserialize_go_table(go)?
                .into_iter()
                .map(|(module_path, dependency)| {
                    let span = spans.get(&module_path).cloned();
                    (module_path, DependencyEntry { dependency, span })
                })
                .collect()
        }
        None => BTreeMap::new(),
    };

    Ok(DependencyTable { entries, document })
}

pub(crate) fn deserialize_go_table(
    go: &toml_edit::Item,
) -> Result<BTreeMap<String, GoDependency>, TableError> {
    let mut document = toml_edit::DocumentMut::new();
    document.insert(GO, go.clone());
    Ok(de::from_document::<Wrapper>(document)
        .map_err(|error| TableError {
            message: error.message().to_string(),
            range: error.span(),
        })?
        .go)
}

fn entry_spans(go: &toml_edit::Item) -> BTreeMap<String, Range<usize>> {
    let Some(table) = go.as_table() else {
        return BTreeMap::new();
    };

    table
        .iter()
        .filter_map(|(name, item)| {
            let key = table.key(name)?.span()?;
            let end = item.as_value().and_then(toml_edit::Value::span);
            Some((name.to_string(), key.start..end.map_or(key.end, |v| v.end)))
        })
        .collect()
}

#[derive(serde::Deserialize)]
struct Wrapper {
    go: BTreeMap<String, GoDependency>,
}

pub fn validate_script_entry(module_path: &str, dependency: &GoDependency) -> Result<(), String> {
    module_path::check_module_path(module_path)
        .map_err(|reason| format!("`{}` is not a Go module path: {}", module_path, reason))?;

    let version = match dependency {
        GoDependency::Remote { version, .. } => version,
        GoDependency::Replaced { .. } => {
            return Err(format!(
                "`{}` uses `replace`, which a script cannot do. Only a project can redirect a module",
                module_path
            ));
        }
    };

    if !is_exact_version(version) {
        return Err(format!(
            "Write a full version, e.g. `v1.2.3`. `{}` is pinned to `{}`, which is not an exact version",
            module_path, version
        ));
    }
    check_version_matches_path(module_path, version)
}
