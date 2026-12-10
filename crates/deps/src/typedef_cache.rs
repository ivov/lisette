use std::env;
use std::fs;
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

use stdlib::{
    GO_STD_CONTENT_HASH, LIS_PRELUDE_SOURCE, PRELUDE_CONTENT_HASH, Target, get_go_stdlib_packages,
    get_go_stdlib_typedef,
};

static TYPEDEF_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

static STDLIB_EXTRACT_LOCK: Mutex<()> = Mutex::new(());

static TYPEDEF_HOME: OnceLock<PathBuf> = OnceLock::new();

#[doc(hidden)]
pub fn set_typedef_home(home: PathBuf) {
    let _ = TYPEDEF_HOME.set(home);
}

fn typedef_home() -> Option<PathBuf> {
    match TYPEDEF_HOME.get() {
        Some(home) => Some(home.clone()),
        None => Some(PathBuf::from(env::var_os("HOME")?)),
    }
}

const PROJECT_TYPEDEF_DIR: &str = "target/.lisette/typedefs";

pub fn typedef_cache_dir(project_root: &Path) -> PathBuf {
    let lis_version = env!("CARGO_PKG_VERSION");
    project_root
        .join(PROJECT_TYPEDEF_DIR)
        .join(format!("lis@v{}", lis_version))
}

fn stdlib_typedef_version_dir() -> Option<PathBuf> {
    Some(
        typedef_home()?
            .join(".lisette/cache/stdlib-typedefs")
            .join(format!(
                "lis@v{}-{:016x}",
                env!("CARGO_PKG_VERSION"),
                GO_STD_CONTENT_HASH
            )),
    )
}

pub fn stdlib_typedef_path(target: Target, package: &str) -> Option<PathBuf> {
    Some(
        stdlib_typedef_version_dir()?
            .join(target.cache_segment())
            .join(format!("{package}.d.lis")),
    )
}

pub fn ensure_stdlib_extracted(target: Target) {
    let Some(version_dir) = stdlib_typedef_version_dir() else {
        return;
    };

    let target_dir = version_dir.join(target.cache_segment());
    if target_dir.exists() {
        return;
    }

    let _guard = STDLIB_EXTRACT_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if target_dir.exists() {
        return;
    }

    if fs::create_dir_all(&version_dir).is_err() {
        return;
    }
    clear_stale_temp_dirs(&version_dir, target, STALE_TEMP_AGE);

    let counter = TYPEDEF_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = version_dir.join(format!(
        "{}.tmp.{}.{}",
        target.cache_segment(),
        process::id(),
        counter
    ));

    if extract_all(&temporary, target).is_none() {
        let _ = fs::remove_dir_all(&temporary);
        return;
    }
    if fs::rename(&temporary, &target_dir).is_err() {
        let _ = fs::remove_dir_all(&temporary);
    }
    prune_stale_version_dirs(&version_dir);
}

fn extract_all(temporary_directory: &Path, target: Target) -> Option<()> {
    for package in get_go_stdlib_packages(target) {
        let Some(source) = get_go_stdlib_typedef(package, target) else {
            continue;
        };

        let path = temporary_directory.join(format!("{package}.d.lis"));
        fs::create_dir_all(path.parent()?).ok()?;
        fs::write(&path, source).ok()?;
    }
    Some(())
}

const STALE_TEMP_AGE: Duration = Duration::from_secs(300);

fn clear_stale_temp_dirs(version_dir: &Path, target: Target, min_age: Duration) {
    let prefix = format!("{}.tmp.", target.cache_segment());
    let Ok(entries) = fs::read_dir(version_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let name_matches = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(&prefix));
        if name_matches && temp_dir_is_stale(&entry, min_age) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn temp_dir_is_stale(entry: &DirEntry, min_age: Duration) -> bool {
    entry
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age >= min_age)
}

fn prune_stale_version_dirs(current: &Path) {
    let Some(parent) = current.parent() else {
        return;
    };

    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path == current {
            continue;
        }
        let is_version_dir = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("lis@v"));
        if is_version_dir {
            let _ = fs::remove_dir_all(&path);
        }
    }
}

fn prelude_typedef_version_dir() -> Option<PathBuf> {
    Some(
        typedef_home()?
            .join(".lisette/cache/prelude-typedefs")
            .join(format!(
                "lis@v{}-{:016x}",
                env!("CARGO_PKG_VERSION"),
                PRELUDE_CONTENT_HASH
            )),
    )
}

pub fn prelude_typedef_path() -> Option<PathBuf> {
    Some(prelude_typedef_version_dir()?.join("prelude.d.lis"))
}

pub fn is_generated_typedef_path(path: &Path) -> bool {
    if path
        .ancestors()
        .any(|directory| directory.ends_with(PROJECT_TYPEDEF_DIR))
    {
        return true;
    }
    let Some(home) = typedef_home() else {
        return false;
    };

    let cache = home.join(".lisette/cache");
    path.starts_with(cache.join("prelude-typedefs"))
        || path.starts_with(cache.join("stdlib-typedefs"))
}

pub fn ensure_prelude_extracted() {
    let Some(version_dir) = prelude_typedef_version_dir() else {
        return;
    };

    let path = version_dir.join("prelude.d.lis");
    if path.exists() {
        return;
    }
    if fs::create_dir_all(&version_dir).is_err() {
        return;
    }

    let counter = TYPEDEF_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = version_dir.join(format!("prelude.tmp.{}.{}", process::id(), counter));
    if fs::write(&temporary, LIS_PRELUDE_SOURCE).is_err() {
        let _ = fs::remove_file(&temporary);
        return;
    }
    if fs::rename(&temporary, &path).is_err() {
        let _ = fs::remove_file(&temporary);
    }
    prune_stale_version_dirs(&version_dir);
}
