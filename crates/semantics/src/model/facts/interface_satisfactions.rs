use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InterfaceMatch {
    Structural,
    SpellingPinned,
}

impl InterfaceMatch {
    fn new(matches_by_source_name: bool) -> Self {
        if matches_by_source_name {
            Self::SpellingPinned
        } else {
            Self::Structural
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct InterfaceSatisfaction {
    pub(crate) package_id: String,
    pub(crate) method_name: String,
    pub(crate) impl_type_name: String,
    pub(crate) matches_by_source_name: bool,
}

pub(crate) type InterfaceSatisfiedMethods =
    FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>>;

#[derive(Debug, Default)]
pub struct InterfaceSatisfactions {
    impl_types: FxHashMap<String, FxHashMap<String, InterfaceMatch>>,
}

impl InterfaceSatisfactions {
    pub(super) fn record(
        &mut self,
        impl_type_name: String,
        writer_package_id: String,
        matches_by_source_name: bool,
    ) {
        let match_kind = InterfaceMatch::new(matches_by_source_name);
        self.impl_types
            .entry(impl_type_name)
            .or_default()
            .entry(writer_package_id)
            .and_modify(|existing| {
                if match_kind == InterfaceMatch::SpellingPinned {
                    *existing = match_kind;
                }
            })
            .or_insert(match_kind);
    }

    pub(super) fn merge(&mut self, other: Self) {
        for (impl_type_name, writers) in other.impl_types {
            for (writer_package_id, match_kind) in writers {
                self.record(
                    impl_type_name.clone(),
                    writer_package_id,
                    match_kind == InterfaceMatch::SpellingPinned,
                );
            }
        }
    }

    pub fn impl_type_names(&self) -> impl Iterator<Item = &str> {
        self.impl_types.keys().map(String::as_str)
    }

    pub(crate) fn matches_by_source_name(&self, impl_type_name: &str) -> bool {
        self.impl_types.get(impl_type_name).is_some_and(|writers| {
            writers
                .values()
                .any(|kind| *kind == InterfaceMatch::SpellingPinned)
        })
    }
}

pub(crate) fn satisfactions_by_writer(
    methods_by_package: &InterfaceSatisfiedMethods,
) -> FxHashMap<String, Vec<InterfaceSatisfaction>> {
    let mut by_writer: FxHashMap<String, Vec<InterfaceSatisfaction>> = FxHashMap::default();
    for (package_id, methods) in methods_by_package {
        for (method_name, satisfactions) in methods {
            for (impl_type_name, writers) in &satisfactions.impl_types {
                for (writer_package_id, kind) in writers {
                    by_writer
                        .entry(writer_package_id.clone())
                        .or_default()
                        .push(InterfaceSatisfaction {
                            package_id: package_id.clone(),
                            method_name: method_name.clone(),
                            impl_type_name: impl_type_name.clone(),
                            matches_by_source_name: *kind == InterfaceMatch::SpellingPinned,
                        });
                }
            }
        }
    }
    for satisfactions in by_writer.values_mut() {
        satisfactions.sort();
    }
    by_writer
}

pub(crate) fn satisfactions_of(
    methods_by_package: &InterfaceSatisfiedMethods,
    package_id: &str,
) -> Vec<InterfaceSatisfaction> {
    let Some(methods) = methods_by_package.get(package_id) else {
        return Vec::new();
    };
    let mut satisfactions: Vec<_> = methods
        .iter()
        .flat_map(|(method_name, satisfactions)| {
            satisfactions
                .impl_type_names()
                .map(|impl_type_name| InterfaceSatisfaction {
                    package_id: package_id.to_string(),
                    method_name: method_name.clone(),
                    impl_type_name: impl_type_name.to_string(),
                    matches_by_source_name: satisfactions.matches_by_source_name(impl_type_name),
                })
        })
        .collect();
    satisfactions.sort();
    satisfactions
}
