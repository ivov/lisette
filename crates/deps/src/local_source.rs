use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::project_manifest::{GoDependency, ReplacementSource};
use std::fs;
use std::io::Error;
use std::io::ErrorKind;

pub(crate) fn stamp_hash(
    go_dependencies: &BTreeMap<String, GoDependency>,
    local_source: Option<&Path>,
) -> String {
    let mut hash = Fnv::new();
    for (module, dependency) in go_dependencies {
        hash.write(module.as_bytes());
        match dependency {
            GoDependency::Remote { version, .. } => hash.write(version.as_bytes()),
            GoDependency::Replaced {
                source: ReplacementSource::Module { path, version },
                ..
            } => {
                hash.write(path.as_bytes());
                hash.write(version.as_bytes());
            }
            GoDependency::Replaced {
                source: ReplacementSource::Local { path },
                ..
            } => {
                hash.write(path.as_bytes());
                if let Some(project_root) = local_source {
                    hash_local_module(&mut hash, &project_root.join(path));
                }
            }
        }
    }
    format!("{:016x}", hash.finish())
}

fn hash_local_module(hash: &mut Fnv, module_dir: &Path) {
    match fs::read(module_dir.join("go.mod")) {
        Ok(bytes) => {
            hash.write(b"go.mod");
            hash.write(&bytes);
        }
        Err(_) => {
            hash.write(b"missing go.mod");
            return;
        }
    }
    let mut files = Vec::new();
    collect_go_files(module_dir, PathBuf::new(), &mut files);
    files.sort();
    for relative in files {
        hash.write(relative.as_os_str().as_encoded_bytes());
        if let Ok(bytes) = fs::read(module_dir.join(&relative)) {
            hash.write(&bytes);
        }
    }
}

fn collect_go_files(directory: &Path, relative: PathBuf, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(file_name) = name.to_str() else {
            continue;
        };

        if file_name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            if path.join("go.mod").exists() {
                continue;
            }
            collect_go_files(&path, relative.join(&name), out);
        } else if file_name.ends_with(".go") && !file_name.ends_with("_test.go") && path.is_file() {
            out.push(relative.join(&name));
        }
    }
}

fn stamp_path_for_typedef(typedef_path: &Path) -> PathBuf {
    let name = typedef_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let stem = name.strip_suffix(".d.lis").unwrap_or(name);
    typedef_path.with_file_name(format!("{}.stamp", stem))
}

pub(crate) fn local_typedef_is_fresh(typedef_path: &Path, stamp: &str) -> bool {
    fs::read_to_string(stamp_path_for_typedef(typedef_path)).is_ok_and(|existing| existing == stamp)
}

pub(crate) fn gate_local_typedef(typedef_path: &Path, stamp: &str) -> Result<(), Error> {
    if local_typedef_is_fresh(typedef_path, stamp) {
        return Ok(());
    }
    match fs::remove_file(typedef_path) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    write_local_stamp(typedef_path, stamp);
    Ok(())
}

pub(crate) fn write_local_stamp(typedef_path: &Path, stamp: &str) {
    let stamp_path = stamp_path_for_typedef(typedef_path);
    if let Some(parent) = stamp_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&stamp_path, stamp);
}

struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100_0000_01b3);
        }
        self.0 ^= 0xff;
        self.0 = self.0.wrapping_mul(0x100_0000_01b3);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}
