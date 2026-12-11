use rustc_hash::FxHashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::driver::cache::disk;
use crate::driver::cache::types::{CachedDefinition, cached_definitions};
use crate::driver::cache::{GlobalCacheStamp, PRELUDE_HASH};
use crate::model::store::PRELUDE_FILE_ID;
use crate::model::store::Store;
use std::fs;
use syntax::package_id::PRELUDE_PACKAGE_ID;
use syntax::program::File;
use syntax::types::Symbol;

#[derive(Serialize, Deserialize)]
pub(crate) struct PreludeCache {
    stamp: GlobalCacheStamp,
    definitions: FxHashMap<String, CachedDefinition>,
}

fn cache_file_name() -> &'static str {
    "prelude_defs.bin"
}

fn cache_path() -> Option<PathBuf> {
    disk::global_path(cache_file_name())
}

pub(crate) fn try_load_prelude_cache() -> Option<PreludeCache> {
    let path = cache_path()?;
    let cache: PreludeCache = disk::read(&path).ok()?;

    if cache.stamp != GlobalCacheStamp::current(PRELUDE_HASH) {
        let _ = fs::remove_file(&path);
        return None;
    }

    Some(cache)
}

pub(crate) fn save_prelude_cache(store: &Store) {
    let Some(path) = cache_path() else { return };

    let Some(package) = store.get_package(PRELUDE_PACKAGE_ID) else {
        return;
    };

    let file_id_to_index: FxHashMap<u32, u32> = [(PRELUDE_FILE_ID, 0)].into_iter().collect();
    let cache = PreludeCache {
        stamp: GlobalCacheStamp::current(PRELUDE_HASH),
        definitions: cached_definitions(package.definitions.iter(), &file_id_to_index),
    };

    disk::write_global(&path, &cache, "prelude_defs");
}

pub(crate) fn declare_cached_prelude(store: &mut Store, cached: PreludeCache) {
    let mut file = File::new_cached(
        PRELUDE_PACKAGE_ID,
        "prelude.d.lis",
        "prelude.d.lis",
        stdlib::LIS_PRELUDE_SOURCE,
        PRELUDE_FILE_ID,
    );

    file.source_path = deps::prelude_typedef_path();
    store.store_file(file);

    let file_ids: &[u32] = &[PRELUDE_FILE_ID];
    let package = store
        .edit_package(PRELUDE_PACKAGE_ID)
        .expect("prelude package must be declared before loading cached definitions");

    #[expect(clippy::iter_over_hash_type)]
    for (qualified_name, cached_definition) in cached.definitions {
        cached_definition.install_into(
            package.definitions,
            Symbol::from_raw(qualified_name),
            file_ids,
        );
    }
}
