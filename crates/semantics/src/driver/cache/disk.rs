use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Serialize, de::DeserializeOwned};
use std::env;
use std::process;

pub(super) fn global_path(file_name: &str) -> Option<PathBuf> {
    let home = env::var("HOME").ok()?;
    Some(
        PathBuf::from(home)
            .join(".lisette")
            .join("cache")
            .join(file_name),
    )
}

pub(super) fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let bytes = fs::read(path)?;
    bincode::deserialize(&bytes).map_err(|error| {
        let _ = fs::remove_file(path);
        io::Error::new(io::ErrorKind::InvalidData, error)
    })
}

pub(super) fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let bytes = bincode::serialize(value).map_err(io::Error::other)?;
    write_bytes(path, &bytes)
}

fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let temp_path = temp_path(path);
    let result = fs::write(&temp_path, bytes).and_then(|()| fs::rename(&temp_path, path));
    if result.is_err() {
        let _ = fs::remove_file(temp_path);
    }
    result
}

pub(super) fn write_global<T: Serialize>(path: &Path, value: &T, legacy_prefix: &str) {
    if let Ok(bytes) = bincode::serialize(value) {
        write_global_bytes(path, &bytes, legacy_prefix);
    }
}

pub(super) fn write_global_bytes(path: &Path, bytes: &[u8], legacy_prefix: &str) {
    if write_bytes(path, bytes).is_ok()
        && let Some(parent) = path.parent()
    {
        prune_legacy(parent, legacy_prefix);
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(final_path: &Path) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    final_path.with_extension(format!("tmp.{}.{}", process::id(), counter))
}

fn prune_legacy(dir: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) && name.contains("_compiler_") {
            let _ = fs::remove_file(entry.path());
        }
    }
}
