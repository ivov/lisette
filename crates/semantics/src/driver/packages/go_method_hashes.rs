use crate::driver::cache::{
    GoMethodHashes, chain_go_method_hashes, go_method_check_hash, go_method_emit_hash,
};
use crate::driver::*;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use syntax::program::{GoMethodPolicy, PRELUDE_PACKAGE_ID, PackageId};

pub(super) fn go_method_hashes(
    store: &Store,
    dependencies: &DependencyGraph,
    package_ids: &[&str],
) -> FxHashMap<String, GoMethodHashes> {
    let mut reachable: FxHashSet<&str> = FxHashSet::default();
    let mut to_visit: Vec<&str> = package_ids.to_vec();
    to_visit.push(PRELUDE_PACKAGE_ID);
    while let Some(id) = to_visit.pop() {
        if reachable.insert(id) {
            to_visit.extend(dependencies.dependencies(id).map(PackageId::as_str));
        }
    }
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
            let mut reachable = FxHashSet::default();
            let mut to_visit = vec![package_id.to_string(), PRELUDE_PACKAGE_ID.to_string()];
            while let Some(id) = to_visit.pop() {
                if reachable.insert(id.clone()) {
                    to_visit.extend(dependencies.dependencies(&id).map(ToString::to_string));
                }
            }
            let relevant = policy.for_definitions(
                store
                    .packages()
                    .iter()
                    .filter(|(id, _)| reachable.contains(*id))
                    .flat_map(|(_, package)| package.definitions.iter()),
            );
            (package_id.to_string(), policy_hashes(&relevant))
        })
        .collect()
}

fn policy_hashes(policy: &GoMethodPolicy) -> GoMethodHashes {
    GoMethodHashes {
        emit: go_method_emit_hash(policy),
        check: go_method_check_hash(policy),
    }
}
