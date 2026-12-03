use std::{collections::hash_map, iter::Flatten, mem};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::model::facts::Usage;

#[derive(Debug, Default)]
pub struct UsageFacts {
    files: FxHashMap<u32, FxHashSet<Usage>>,
}

impl UsageFacts {
    pub(super) fn insert(&mut self, usage: Usage) {
        self.files
            .entry(usage.usage_span.file_id)
            .or_default()
            .insert(usage);
    }

    pub(super) fn merge(&mut self, other: Self) {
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
}

impl UsageIndex {
    pub fn in_file(&self, file: u32) -> &[Usage] {
        self.files.get(&file).map_or(&[], Box::as_ref)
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
