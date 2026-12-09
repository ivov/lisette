use crate::driver::cache::hash_of;
use crate::driver::*;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use syntax::package_id::{PRELUDE_PACKAGE_ID, PackageId};
use syntax::program::GoMethodPolicy;

pub(super) fn go_method_hashes(
    store: &Store,
    dependencies: &DependencyGraph,
    package_ids: &[&str],
) -> FxHashMap<String, GoMethodHashes> {
    let reachable =
        dependencies.reachable_from(package_ids.iter().copied().chain([PRELUDE_PACKAGE_ID]));
    let policy = store.go_method_policy();
    let own = reachable
        .into_par_iter()
        .map(|package_id| {
            let own = policy_hashes(
                &policy.for_definitions(
                    store
                        .get_package(package_id)
                        .into_iter()
                        .flat_map(|package| package.definitions.iter()),
                ),
            );

            (package_id, own)
        })
        .collect();
    let mut chained = ChainedGoMethodHashes {
        dependencies,
        own,
        by_package: FxHashMap::default(),
    };
    let mut hashes_by_package = FxHashMap::default();
    for package_id in package_ids {
        let Some(hashes) = chained.hashes(package_id) else {
            return reachable_go_method_hashes(store, dependencies, package_ids);
        };
        hashes_by_package.insert(package_id.to_string(), hashes);
    }
    hashes_by_package
}

struct ChainedGoMethodHashes<'a> {
    dependencies: &'a DependencyGraph,
    own: FxHashMap<&'a str, GoMethodHashes>,
    by_package: FxHashMap<String, Option<GoMethodHashes>>,
}

impl ChainedGoMethodHashes<'_> {
    fn hashes(&mut self, package_id: &str) -> Option<GoMethodHashes> {
        if let Some(hashes) = self.by_package.get(package_id) {
            return *hashes;
        }
        self.by_package.insert(package_id.to_string(), None);
        let dependencies = self.dependencies;
        let mut imported: Vec<&str> = dependencies
            .dependencies(package_id)
            .map(PackageId::as_str)
            .collect();
        if package_id != PRELUDE_PACKAGE_ID {
            imported.push(PRELUDE_PACKAGE_ID);
        }
        imported.sort_unstable();
        imported.dedup();
        let mut imported_hashes = Vec::with_capacity(imported.len());
        for imported_id in imported {
            imported_hashes.push(self.hashes(imported_id)?);
        }
        let own = self.own[package_id];
        let hashes = chain_go_method_hashes(own, imported_hashes.into_iter());
        self.by_package.insert(package_id.to_string(), Some(hashes));
        Some(hashes)
    }
}

fn reachable_go_method_hashes(
    store: &Store,
    dependencies: &DependencyGraph,
    package_ids: &[&str],
) -> FxHashMap<String, GoMethodHashes> {
    let policy = store.go_method_policy();
    package_ids
        .iter()
        .map(|package_id| {
            let reachable = dependencies.reachable_from([*package_id, PRELUDE_PACKAGE_ID]);
            let relevant = policy.for_definitions(
                store
                    .packages()
                    .iter()
                    .filter(|(id, _)| reachable.contains(id.as_str()))
                    .flat_map(|(_, package)| package.definitions.iter()),
            );

            (package_id.to_string(), policy_hashes(&relevant))
        })
        .collect()
}

fn policy_hashes(policy: &GoMethodPolicy) -> GoMethodHashes {
    GoMethodHashes {
        emit: hash_of(policy),
        check: hash_of(&policy.exported_method_names),
    }
}

#[derive(Clone, Copy)]
pub(super) struct GoMethodHashes {
    pub(super) emit: u64,
    pub(super) check: u64,
}

fn chain_go_method_hashes(
    own: GoMethodHashes,
    imported: impl Iterator<Item = GoMethodHashes>,
) -> GoMethodHashes {
    let mut emit_hasher = DefaultHasher::new();
    let mut check_hasher = DefaultHasher::new();
    own.emit.hash(&mut emit_hasher);
    own.check.hash(&mut check_hasher);
    for hashes in imported {
        hashes.emit.hash(&mut emit_hasher);
        hashes.check.hash(&mut check_hasher);
    }
    GoMethodHashes {
        emit: emit_hasher.finish(),
        check: check_hasher.finish(),
    }
}
