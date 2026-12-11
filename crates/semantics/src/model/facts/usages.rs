use std::{collections::hash_map, iter::Flatten, mem};

use ecow::EcoString;
use rustc_hash::{FxHashMap, FxHashSet};

use syntax::ast::{ExpressionId, OwnerName, Span};

use crate::model::facts::Usage;

#[derive(Debug, Default)]
pub struct UsageFacts {
    files: FxHashMap<u32, FxHashSet<Usage>>,
    method_links: FxHashSet<(Span, Span)>,
    unresolved_names: FxHashSet<EcoString>,
    written_owners: FxHashMap<ExpressionId, OwnerName>,
}

impl UsageFacts {
    pub(super) fn insert(&mut self, usage: Usage) {
        self.files
            .entry(usage.usage_span.file_id)
            .or_default()
            .insert(usage);
    }

    pub(super) fn insert_written_owner(&mut self, call: ExpressionId, owner: OwnerName) {
        self.written_owners.insert(call, owner);
    }

    pub(crate) fn written_owner(&self, call: ExpressionId) -> Option<&OwnerName> {
        self.written_owners.get(&call)
    }

    pub(super) fn link_methods(&mut self, implementing: Span, required: Span) {
        self.method_links.insert((implementing, required));
    }

    pub(crate) fn set_unresolved_names(&mut self, names: FxHashSet<EcoString>) {
        self.unresolved_names = names;
    }

    pub(super) fn merge(&mut self, other: Self) {
        self.method_links.extend(other.method_links);
        self.written_owners.extend(other.written_owners);
        #[expect(clippy::iter_over_hash_type)]
        for (file, mut incoming) in other.files {
            match self.files.entry(file) {
                hash_map::Entry::Vacant(entry) => {
                    entry.insert(incoming);
                }
                hash_map::Entry::Occupied(mut entry) => {
                    if entry.get().len() < incoming.len() {
                        mem::swap(entry.get_mut(), &mut incoming);
                    }
                    entry.get_mut().extend(incoming);
                }
            }
        }
    }

    pub fn in_file(&self, file: u32) -> impl Iterator<Item = &Usage> {
        self.files.get(&file).into_iter().flatten()
    }

    pub(crate) fn freeze(self) -> UsageIndex {
        UsageIndex {
            files: self
                .files
                .into_iter()
                .map(|(file, usages)| {
                    let mut usages: Vec<_> = usages.into_iter().collect();
                    usages.sort_unstable_by_key(|usage| {
                        let at = usage.usage_span;
                        let definition = usage.definition_span;
                        (
                            at.byte_offset,
                            at.byte_length,
                            definition.file_id,
                            definition.byte_offset,
                            definition.byte_length,
                        )
                    });
                    (file, usages.into_boxed_slice())
                })
                .collect(),
            method_links: self.method_links.into_iter().collect(),
            unresolved_names: self.unresolved_names,
        }
    }
}

impl<'a> IntoIterator for &'a UsageFacts {
    type Item = &'a Usage;
    type IntoIter = Flatten<hash_map::Values<'a, u32, FxHashSet<Usage>>>;
    fn into_iter(self) -> Self::IntoIter {
        self.files.values().flatten()
    }
}

#[derive(Debug, Default)]
pub struct UsageIndex {
    files: FxHashMap<u32, Box<[Usage]>>,
    method_links: Box<[(Span, Span)]>,
    unresolved_names: FxHashSet<EcoString>,
}

impl UsageIndex {
    pub fn is_unresolved(&self, name: &str) -> bool {
        self.unresolved_names.contains(name)
    }

    pub fn in_file(&self, file: u32) -> &[Usage] {
        self.files.get(&file).map_or(&[], Box::as_ref)
    }

    pub fn linked_methods(&self, method: Span) -> Vec<Span> {
        let mut group = vec![method];
        let mut next = 0;
        while let Some(&current) = group.get(next) {
            next += 1;
            for &(implementing, required) in &self.method_links {
                let other = if implementing == current {
                    required
                } else if required == current {
                    implementing
                } else {
                    continue;
                };

                if !group.contains(&other) {
                    group.push(other);
                }
            }
        }
        group
    }
}

impl<'a> IntoIterator for &'a UsageIndex {
    type Item = &'a Usage;
    type IntoIter = Flatten<hash_map::Values<'a, u32, Box<[Usage]>>>;
    fn into_iter(self) -> Self::IntoIter {
        self.files.values().flatten()
    }
}

const _: () = assert!(size_of::<Usage>() == 24);
