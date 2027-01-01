use std::env;
use std::fs;
use std::io;
use std::io::{BufRead, BufReader};
use std::path::{self, Component, Path, PathBuf};
use std::process::{self, Command, Stdio};

use serde::Deserialize;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

include!(concat!(env!("OUT_DIR"), "/go_versions.rs"));

use deps::TypedefLocator;
use emit::OutputFile;
use lisette::pipeline::ProjectKind;
use stdlib::PRELUDE_GO_MODULE;
use stdlib::Target;

pub fn go_command(target: Target) -> Command {
    let mut c = Command::new("go");
    // Isolate from any user-side env that would change Go's mode against
    // lisette's `target/`: a stray `go.work` (workspace mode), a stray
    // `GOFLAGS=-mod=vendor` (vendor mode), or `GO111MODULE=off` (GOPATH mode)
    // all turn into unrelated errors otherwise.
    c.env("GOWORK", "off");
    c.env("GOFLAGS", "");
    c.env("GO111MODULE", "on");
    c.env("GOOS", target.goos);
    c.env("GOARCH", target.goarch);
    c
}

pub fn toolchain_failure() -> Option<GoCliError> {
    match go_status() {
        GoStatus::Ready | GoStatus::Unknown => None,
        GoStatus::Absent => Some(GoCliError {
            message: "Go is not installed: `go` is not in PATH".to_string(),
            hint: "Install Go from https://go.dev/dl/".to_string(),
        }),
        GoStatus::Outdated { found, required } => Some(GoCliError {
            message: format!("Found Go {}, but {} or later is required", found, required),
            hint: "Upgrade Go at https://go.dev/dl/".to_string(),
        }),
    }
}

pub fn toolchain_failure_message() -> Option<String> {
    toolchain_failure().map(|failure| format!("{}. {}", failure.message, failure.hint))
}

/// [`toolchain_failure`], but only when the failed command's own output
/// blames the Go version. Anything else keeps its real error: an unmet
/// pin does not mean the version caused this particular failure.
pub fn toolchain_failure_for(go_output: &str) -> Option<GoCliError> {
    let version_refusal = go_output.contains("requires go")
        || go_output.contains("toolchain not available")
        || go_output.contains("cannot find \"go1");
    if version_refusal {
        toolchain_failure()
    } else {
        None
    }
}

pub fn is_go_present() -> bool {
    !matches!(go_status(), GoStatus::Absent)
}

fn major_minor(version: &str) -> String {
    let parts: Vec<&str> = version.split('.').collect();
    format!(
        "{}.{}",
        parts.first().unwrap_or(&"1"),
        parts.get(1).unwrap_or(&"21")
    )
}

pub fn toolchain_go_directive() -> String {
    major_minor(GO_TOOLCHAIN_VERSION)
}

pub fn language_go_directive() -> String {
    major_minor(GO_LANGUAGE_VERSION)
}

pub fn go_directive_for(kind: ProjectKind) -> String {
    match kind {
        ProjectKind::Library => language_go_directive(),
        ProjectKind::Binary => toolchain_go_directive(),
    }
}

// The `src/main.lis` probe mirrors `resolve_project_layout`'s kind rule,
// for callers without a resolved layout.
pub fn project_go_directive(project_root: &Path) -> String {
    let kind = if project_root.join("src/main.lis").exists() {
        ProjectKind::Binary
    } else {
        ProjectKind::Library
    };
    go_directive_for(kind)
}

enum GoStatus {
    Ready,
    Absent,
    Unknown,
    Outdated { found: String, required: String },
}

fn go_status() -> GoStatus {
    let output = match Command::new("go").arg("version").output() {
        Ok(o) => o,
        Err(_) => return GoStatus::Absent,
    };

    if !output.status.success() {
        return GoStatus::Unknown;
    }

    let version_string = String::from_utf8_lossy(&output.stdout);

    let version = version_string
        .split_whitespace()
        .find(|s| s.starts_with("go1."))
        .and_then(|s| s.strip_prefix("go"));

    let Some(version) = version else {
        return GoStatus::Absent;
    };

    let parts: Vec<&str> = version.split('.').collect();
    let [major, minor, ..] = parts.as_slice() else {
        return GoStatus::Absent;
    };

    let major: u32 = major.parse().unwrap_or(0);
    let minor: u32 = minor.parse().unwrap_or(0);

    let min_parts: Vec<&str> = GO_TOOLCHAIN_VERSION.split('.').collect();
    let min_major: u32 = min_parts.first().and_then(|s| s.parse().ok()).unwrap_or(1);
    let min_minor: u32 = min_parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);

    if major > min_major || (major == min_major && minor >= min_minor) {
        return GoStatus::Ready;
    }

    // GOTOOLCHAIN auto/path (auto is the Go 1.21+ default) makes an older
    // go command switch to the toolchain a `go` directive requires, so the
    // installed version is not a reliable failure cause.
    if toolchain_switch_enabled() {
        return GoStatus::Ready;
    }

    GoStatus::Outdated {
        found: version.to_string(),
        required: toolchain_go_directive(),
    }
}

fn toolchain_switch_enabled() -> bool {
    let Ok(output) = Command::new("go").args(["env", "GOTOOLCHAIN"]).output() else {
        return false;
    };
    let value = String::from_utf8_lossy(&output.stdout);
    let value = value.trim();
    value == "auto" || value == "path" || value.ends_with("+auto") || value.ends_with("+path")
}

// `gofmt -w` creates a backup per file, and file creation from many threads contends in the macOS kernel.
#[cfg(target_os = "macos")]
const GOFMT_BATCH_SIZE: usize = 50;
#[cfg(not(target_os = "macos"))]
const GOFMT_BATCH_SIZE: usize = usize::MAX;

pub fn go_fmt_paths(paths: &[PathBuf]) -> Result<(), String> {
    for batch in paths.chunks(GOFMT_BATCH_SIZE) {
        let output = Command::new("gofmt")
            .arg("-w")
            .args(batch)
            .output()
            .map_err(|e| format!("Failed to run `gofmt`: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("`gofmt` error: {}", stderr));
        }
    }

    Ok(())
}

pub fn write_go_mod(
    dir: &Path,
    module_name: &str,
    locator: &TypedefLocator,
    go_directive: &str,
) -> Result<(), String> {
    let content = go_mod_content(module_name, locator, go_directive)?;
    write_go_mod_content(dir, &content)
}

pub fn go_mod_content(
    module_name: &str,
    locator: &TypedefLocator,
    go_directive: &str,
) -> Result<String, String> {
    let prelude_version = env!("CARGO_PKG_VERSION");

    let mut requires = vec![format!("\t{} v{}", PRELUDE_GO_MODULE, prelude_version)];
    let mut replace_lines: Vec<String> = Vec::new();

    for (module_path, dep) in locator.go_dependencies() {
        match dep {
            deps::GoDependency::Remote { version, .. } => {
                requires.push(format!("\t{} {}", module_path, version));
            }
            deps::GoDependency::Replaced { source, .. } => {
                requires.push(format!(
                    "\t{} {}",
                    module_path,
                    deps::placeholder_require_version(module_path)
                ));
                match source {
                    deps::ReplacementSource::Module { path, version } => {
                        replace_lines
                            .push(format!("replace {} => {} {}", module_path, path, version));
                    }
                    deps::ReplacementSource::Local { path } => {
                        let local_dir =
                            resolve_local_module_dir(locator.project_root(), module_path, path)?;
                        let replacement = locator
                            .project_root()
                            .and_then(|root| relative_replacement(root, path, &local_dir))
                            .unwrap_or_else(|| local_dir.display().to_string());
                        replace_lines.push(format!(
                            "replace {} => {}",
                            module_path,
                            go_mod_quote(&replacement)
                        ));
                    }
                }
            }
        }
    }

    let mut content = format!(
        "module {}\n\ngo {}\n\nrequire (\n{}\n)\n",
        module_name,
        go_directive,
        requires.join("\n"),
    );

    for line in &replace_lines {
        content.push_str(&format!("\n{}\n", line));
    }

    if cfg!(debug_assertions) {
        let prelude_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prelude");
        if let Ok(canonical) = prelude_dir.canonicalize() {
            content.push_str(&format!(
                "\nreplace {} => {}\n",
                PRELUDE_GO_MODULE,
                go_mod_quote(&canonical.display().to_string())
            ));
        }
    }

    Ok(content)
}

fn write_go_mod_content(dir: &Path, content: &str) -> Result<(), String> {
    let go_mod_path = dir.join("go.mod");
    let lisette_dir = dir.join(".lisette");
    let stamp_path = lisette_dir.join("go.mod.stamp");

    // Stamp tracks pre-tidy content; on-disk go.mod diverges after tidy prunes requires.
    let stamp_matches = go_mod_path.exists()
        && fs::read_to_string(&stamp_path).is_ok_and(|existing| existing == content);

    if !stamp_matches {
        fs::write(&go_mod_path, content).map_err(|e| format!("Failed to write go.mod: {}", e))?;
        let _ = fs::remove_file(dir.join("go.sum"));
        let _ = fs::remove_file(lisette_dir.join("go.mod.tidy"));
        let _ = fs::create_dir_all(&lisette_dir);
        let _ = fs::write(&stamp_path, content);
    }

    Ok(())
}

/// The manifest path stays project-relative for portability, only the emitted
/// `target/go.mod` needs the absolute form.
fn resolve_local_module_dir(
    project_root: Option<&Path>,
    module_path: &str,
    declared_path: &str,
) -> Result<PathBuf, String> {
    let declared = Path::new(declared_path);
    let joined = if declared.is_absolute() {
        declared.to_path_buf()
    } else {
        let Some(project_root) = project_root else {
            return Err(format!(
                "local module `{}` declares the relative path `{}` but no project root is available to resolve it",
                module_path, declared_path
            ));
        };
        project_root.join(declared)
    };
    let dir = joined.canonicalize().map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            format!(
                "local module `{}` is declared at `{}`, but that directory does not exist",
                module_path, declared_path
            )
        } else {
            format!(
                "local module `{}` is declared at `{}`, but that directory cannot be read: {}",
                module_path, declared_path, error
            )
        }
    })?;
    if !dir.join("go.mod").exists() {
        return Err(format!(
            "local module `{}` is declared at `{}`, but that directory has no `go.mod`",
            module_path, declared_path
        ));
    }
    Ok(dir)
}

fn relative_replacement(
    project_root: &Path,
    declared_path: &str,
    module_dir: &Path,
) -> Option<String> {
    let mut resolved = project_root.join("target").canonicalize().ok()?;
    resolved.pop();
    for component in Path::new(declared_path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            Component::Normal(segment) => resolved.push(segment),
            Component::Prefix(_) | Component::RootDir => return None,
        }
    }
    (resolved.canonicalize().ok()? == module_dir).then(|| format!("../{declared_path}"))
}

/// Unquoted paths with spaces fail `go.mod` parsing.
fn go_mod_quote(path: &str) -> String {
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

pub struct GoCliError {
    pub message: String,
    pub hint: String,
}

pub struct ManifestEntry {
    pub name: String,
    pub content_hash: u64,
    pub imports: Vec<String>,
}

struct StoredManifestEntry {
    content_hash: u64,
    imports: Vec<String>,
}

impl StoredManifestEntry {
    fn with_name(self, name: String) -> ManifestEntry {
        ManifestEntry {
            name,
            content_hash: self.content_hash,
            imports: self.imports,
        }
    }
}

pub struct EmitWriteResult {
    pub changed: Vec<PathBuf>,
    pub new_manifest: Vec<ManifestEntry>,
}

pub fn write_go_outputs(dir: &Path, files: &[OutputFile]) -> Result<EmitWriteResult, GoCliError> {
    let mut prior_manifest = read_emit_manifest(dir);
    let mut new_manifest: Vec<ManifestEntry> = Vec::with_capacity(files.len());
    let mut changed: Vec<PathBuf> = Vec::with_capacity(files.len());

    for file in files {
        let go_file_path = dir.join(&file.name);
        let go_code = file.to_go_unformatted();
        let hash = hash_go_code(&go_code);
        let prior = prior_manifest.remove_entry(&file.name);

        if let Some((name, entry)) = prior
            && entry.content_hash == hash
            && go_file_path.exists()
        {
            new_manifest.push(entry.with_name(name));
            continue;
        }

        if let Some(parent) = go_file_path.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return Err(GoCliError {
                message: format!("Failed to create directory `{}`: {}", parent.display(), e),
                hint: "Check directory permissions".to_string(),
            });
        }

        if let Err(e) = fs::write(&go_file_path, &go_code) {
            return Err(GoCliError {
                message: format!("Failed to write `{}`: {}", go_file_path.display(), e),
                hint: "Check file permissions".to_string(),
            });
        }

        let mut imports: Vec<String> = file
            .imports
            .iter()
            .map(|import| import.path.clone())
            .collect();
        imports.sort();
        imports.dedup();
        new_manifest.push(ManifestEntry {
            name: file.name.clone(),
            content_hash: hash,
            imports,
        });
        changed.push(go_file_path);
    }

    // Preserve entries for files emit skipped this build but still on disk.
    for (name, entry) in prior_manifest {
        if dir.join(&name).exists() {
            new_manifest.push(entry.with_name(name));
        }
    }

    Ok(EmitWriteResult {
        changed,
        new_manifest,
    })
}

/// Hash of the sorted union of external (non-stdlib, non-local) Go imports.
pub fn compute_import_set_hash(manifest: &[ManifestEntry], go_module_name: &str) -> u64 {
    let mut paths: BTreeSet<&str> = BTreeSet::new();
    for entry in manifest {
        for path in &entry.imports {
            if is_external_import(path, go_module_name) {
                paths.insert(path.as_str());
            }
        }
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for path in paths {
        for &b in path.as_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        h ^= b'\n' as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn is_external_import(path: &str, go_module_name: &str) -> bool {
    deps::is_third_party(path)
        && path != go_module_name
        && !path
            .strip_prefix(go_module_name)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub fn invalidate_go_mod_stamp(dir: &Path) {
    let _ = fs::remove_file(dir.join(".lisette").join("go.mod.stamp"));
}

fn emit_manifest_path(dir: &Path) -> PathBuf {
    dir.join(".lisette").join("emit-manifest")
}

// FNV-1a: deterministic across Rust versions.
fn hash_go_code(content: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in content.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn read_emit_manifest(dir: &Path) -> BTreeMap<String, StoredManifestEntry> {
    let Ok(content) = fs::read_to_string(emit_manifest_path(dir)) else {
        return Default::default();
    };
    content
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let name = parts.next()?;
            let hash = u64::from_str_radix(parts.next()?, 16).ok()?;
            let imports = parts
                .next()
                .filter(|s| !s.is_empty())
                .map(|s| s.split(',').map(|p| p.to_string()).collect())
                .unwrap_or_default();
            Some((
                name.to_string(),
                StoredManifestEntry {
                    content_hash: hash,
                    imports,
                },
            ))
        })
        .collect()
}

pub fn write_emit_manifest(dir: &Path, entries: &[ManifestEntry]) {
    let path = emit_manifest_path(dir);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let content: String = entries
        .iter()
        .map(|e| {
            format!(
                "{}\t{:016x}\t{}\n",
                e.name,
                e.content_hash,
                e.imports.join(",")
            )
        })
        .collect();
    let _ = fs::write(&path, content);
}

pub fn go_format_failure(error: &str) -> GoCliError {
    toolchain_failure_for(error).unwrap_or_else(|| GoCliError {
        message: format!("Go format failed: {}", error),
        hint: "Check Go installation with `go version`".to_string(),
    })
}

pub fn finalize_go_dir(
    dir: &Path,
    target: Target,
    changed_paths: &[PathBuf],
    import_set_hash: u64,
) -> Result<(), GoCliError> {
    if let Err(e) = go_fmt_paths(changed_paths) {
        return Err(go_format_failure(&e));
    }

    if let Err(e) = ensure_go_sum(dir, target, import_set_hash) {
        return Err(toolchain_failure_for(&e).unwrap_or_else(|| GoCliError {
            message: format!("Failed to resolve Go dependencies: {}", e),
            hint: "Check Go installation and network connectivity".to_string(),
        }));
    }

    Ok(())
}

fn tidy_marker_path(dir: &Path) -> PathBuf {
    dir.join(".lisette").join("go.mod.tidy")
}

pub fn read_tidy_marker(dir: &Path) -> Option<u64> {
    let s = fs::read_to_string(tidy_marker_path(dir)).ok()?;
    u64::from_str_radix(s.trim(), 16).ok()
}

fn write_tidy_marker(dir: &Path, import_set_hash: u64) {
    let path = tidy_marker_path(dir);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, format!("{:016x}\n", import_set_hash));
}

pub fn ensure_go_sum(dir: &Path, target: Target, import_set_hash: u64) -> Result<(), String> {
    if read_tidy_marker(dir) == Some(import_set_hash) {
        return Ok(());
    }
    let result = go_mod_tidy(dir, target);
    if result.is_ok() {
        write_tidy_marker(dir, import_set_hash);
    }
    result
}

pub fn prewarm_module_cache(target: Target) {
    let prelude_version = env!("CARGO_PKG_VERSION");
    let _ = go_command(target)
        .args([
            "mod",
            "download",
            &format!("{}@v{}", PRELUDE_GO_MODULE, prelude_version),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn go_mod_tidy(path: &Path, target: Target) -> Result<(), String> {
    let output = go_command(target)
        .args(["mod", "tidy"])
        .current_dir(path)
        .output()
        .map_err(|e| format!("Failed to run `go mod tidy`: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`go mod tidy` error: {}", stderr));
    }

    Ok(())
}

pub fn binary_name(go_module_name: &str, target: Target) -> String {
    with_exe_suffix(binary_stem(go_module_name), target)
}

pub fn cross_binary_name(go_module_name: &str, target: Target) -> String {
    let stem = binary_stem(go_module_name);
    with_exe_suffix(
        format!("{}_{}_{}", stem, target.goos, target.goarch),
        target,
    )
}

fn binary_stem(go_module_name: &str) -> String {
    let stem = go_module_name.rsplit('/').next().unwrap_or(go_module_name);
    sanitize_binary_stem(stem)
}

pub fn run_binary_name(target: Target) -> String {
    with_exe_suffix("lis-run".to_string(), target)
}

fn with_exe_suffix(stem: String, target: Target) -> String {
    if target.goos == "windows" {
        format!("{stem}.exe")
    } else {
        stem
    }
}

/// Binary filename stem usable on every host (drops reserved names and characters).
pub fn sanitize_binary_stem(name: &str) -> String {
    let mut stem: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();

    stem = stem.trim_start_matches(['.', '_']).to_string();

    while stem.ends_with(".go") {
        stem.truncate(stem.len() - ".go".len());
    }

    if stem.is_empty() || stem == "testdata" || stem == "vendor" || is_windows_reserved_name(&stem)
    {
        return "app".to_string();
    }

    stem
}

/// Reserved on Windows regardless of extension, keyed on the pre-dot segment
/// (`con.txt` too); checked on every host so the name is host-independent.
fn is_windows_reserved_name(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or(stem);
    let lower = base.to_ascii_lowercase();
    if matches!(lower.as_str(), "con" | "prn" | "aux" | "nul") {
        return true;
    }
    let bytes = lower.as_bytes();
    (lower.starts_with("com") || lower.starts_with("lpt"))
        && bytes.len() == 4
        && (b'1'..=b'9').contains(&bytes[3])
}

pub fn is_go_output_flag(token: &str) -> bool {
    matches!(token, "-o" | "--o") || token.starts_with("-o=") || token.starts_with("--o=")
}

pub fn trims_paths(go_flags: &[String]) -> bool {
    go_flags
        .iter()
        .filter_map(|token| {
            let flag = token
                .strip_prefix("--")
                .or_else(|| token.strip_prefix('-'))?;
            match flag.split_once('=') {
                Some(("trimpath", value)) => {
                    Some(matches!(value, "1" | "t" | "T" | "true" | "TRUE" | "True"))
                }
                None if flag == "trimpath" => Some(true),
                _ => None,
            }
        })
        .next_back()
        .unwrap_or(false)
}

pub fn is_go_json_flag(token: &str) -> bool {
    matches!(token, "-json" | "--json")
        || token.starts_with("-json=")
        || token.starts_with("--json=")
}

pub fn is_go_selection_flag(token: &str) -> bool {
    if !token.starts_with('-') {
        return false;
    }
    let stripped = token.trim_start_matches('-');
    let stripped = stripped.strip_prefix("test.").unwrap_or(stripped);
    let base = stripped.split('=').next().unwrap_or(stripped);
    matches!(base, "run" | "skip" | "list")
}

const REVIEW_GO_OUTPUT: &str = "Review the Go compiler output above";

const UNCHECKED_VALUE_FLAGS: &[&str] = &["tags", "modfile", "overlay", "compiler"];

const UNCHECKED_SWITCH_FLAGS: &[&str] = &["race", "msan", "asan"];

struct UncheckedSettings {
    removed_flags: Vec<String>,
    kept_flags: Vec<String>,
    checked_cgo_enabled: Option<&'static str>,
}

impl UncheckedSettings {
    fn from(go_flags: &[String], target: Target, cgo_enabled: Option<&str>) -> Option<Self> {
        let mut removed_flags = Vec::new();
        let mut kept_flags = Vec::new();
        let mut tokens = go_flags.iter();
        while let Some(token) = tokens.next() {
            let name = token
                .strip_prefix("--")
                .or_else(|| token.strip_prefix('-'))
                .map(|rest| rest.split('=').next().unwrap_or(rest));
            match name {
                Some(name) if UNCHECKED_VALUE_FLAGS.contains(&name) => {
                    let mut flag = token.clone();
                    if !token.contains('=')
                        && let Some(value) = tokens.next()
                    {
                        flag.push(' ');
                        flag.push_str(value);
                    }
                    removed_flags.push(flag);
                }
                Some(name) if UNCHECKED_SWITCH_FLAGS.contains(&name) => {
                    removed_flags.push(token.clone());
                }
                _ => kept_flags.push(token.clone()),
            }
        }

        let checked = if target.is_host() { "1" } else { "0" };
        let checked_cgo_enabled = cgo_enabled
            .is_some_and(|value| !value.is_empty() && value != checked)
            .then_some(checked);

        if removed_flags.is_empty() && checked_cgo_enabled.is_none() {
            return None;
        }
        Some(Self {
            removed_flags,
            kept_flags,
            checked_cgo_enabled,
        })
    }

    fn hint(&self) -> String {
        let flags = code_list(&self.removed_flags);
        let fix = "change the code to match the Go error above";
        match (self.removed_flags.len(), self.checked_cgo_enabled) {
            (0, Some(value)) => {
                let state = if value == "1" { "on" } else { "off" };
                format!(
                    "The build passes with `CGO_ENABLED={value}`, and Lisette checks Go packages with cgo {state}. Build with cgo {state}, or {fix}"
                )
            }
            (1, None) => format!(
                "The build passes without {flags}, and Lisette checks Go packages without it. Remove the flag, or {fix}"
            ),
            (_, None) => format!(
                "The build passes without {flags}, and Lisette checks Go packages without them. Remove the flags, or {fix}"
            ),
            (_, Some(value)) => format!(
                "The build passes without {flags} and with `CGO_ENABLED={value}`, and Lisette checks Go packages with these settings. Change the settings, or {fix}"
            ),
        }
    }

    fn explain_failure(
        &self,
        build_dir: &Path,
        target: Target,
        go_flags: &[String],
        build: FailedBuild,
    ) -> bool {
        let Ok(temp_dir) = path::absolute(env::temp_dir()) else {
            return false;
        };
        let output_dir = temp_dir.join(format!("lisette-settings-check-{}", process::id()));
        if fs::create_dir(&output_dir).is_err() {
            return false;
        }
        let user_settings_fail =
            !build.writes_output() || !build.passes(build_dir, target, go_flags, None, &output_dir);
        let explained = user_settings_fail
            && build.passes(
                build_dir,
                target,
                &self.kept_flags,
                self.checked_cgo_enabled,
                &output_dir,
            );
        let _ = fs::remove_dir_all(&output_dir);
        explained
    }
}

fn code_list(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("`{item}`")).collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => quoted.join(""),
    }
}

#[derive(Clone, Copy)]
enum FailedBuild {
    Binary,
    Packages,
}

impl FailedBuild {
    fn passes(
        self,
        build_dir: &Path,
        target: Target,
        flags: &[String],
        cgo_enabled: Option<&str>,
        output_dir: &Path,
    ) -> bool {
        let mut cmd = go_command(target);
        if let Some(value) = cgo_enabled {
            cmd.env("CGO_ENABLED", value);
        }
        match self {
            FailedBuild::Binary => {
                cmd.arg("build")
                    .args(flags)
                    .arg("-o")
                    .arg(output_dir)
                    .arg(".");
            }
            FailedBuild::Packages => {
                cmd.arg("build").args(flags).arg("./...");
            }
        }
        cmd.current_dir(build_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    }

    fn writes_output(self) -> bool {
        matches!(self, FailedBuild::Binary)
    }
}

fn failed_build_hint(
    build_dir: &Path,
    target: Target,
    go_flags: &[String],
    build: FailedBuild,
) -> String {
    let cgo_enabled = env::var("CGO_ENABLED").ok();
    UncheckedSettings::from(go_flags, target, cgo_enabled.as_deref())
        .filter(|settings| settings.explain_failure(build_dir, target, go_flags, build))
        .map(|settings| settings.hint())
        .unwrap_or_else(|| REVIEW_GO_OUTPUT.to_string())
}

/// `go_flags` follow the default `-o` so a caller `-o` wins. `output_path` must
/// be absolute, since `go build` runs with `build_dir` as cwd.
pub fn build_binary(
    build_dir: &Path,
    output_path: &Path,
    target: Target,
    go_flags: &[String],
) -> Result<(), GoCliError> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| GoCliError {
            message: format!("Failed to create `{}`: {}", parent.display(), e),
            hint: "Check directory permissions".to_string(),
        })?;
    }

    let mut cmd = go_command(target);
    cmd.arg("build").arg("-o").arg(output_path);
    for flag in go_flags {
        cmd.arg(flag);
    }
    cmd.arg(".").current_dir(build_dir);

    match cmd.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(GoCliError {
            message: "`go build` failed".to_string(),
            hint: failed_build_hint(build_dir, target, go_flags, FailedBuild::Binary),
        }),
        Err(e) => Err(toolchain_failure().unwrap_or_else(|| GoCliError {
            message: format!("Failed to execute `go build`: {}", e),
            hint: "Check Go installation with `go version`".to_string(),
        })),
    }
}

pub fn verify_go_packages(
    build_dir: &Path,
    target: Target,
    go_flags: &[String],
) -> Result<(), GoCliError> {
    let mut cmd = go_command(target);
    cmd.arg("build");
    for flag in go_flags {
        cmd.arg(flag);
    }
    cmd.arg("./...").current_dir(build_dir);

    match cmd.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(GoCliError {
            message: "`go build ./...` failed".to_string(),
            hint: failed_build_hint(build_dir, target, go_flags, FailedBuild::Packages),
        }),
        Err(e) => Err(toolchain_failure().unwrap_or_else(|| GoCliError {
            message: format!("Failed to execute `go build`: {}", e),
            hint: "Check Go installation with `go version`".to_string(),
        })),
    }
}

/// An action from one line of `go test -json` output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoTestAction {
    Attr,
    BuildFail,
    BuildOutput,
    Fail,
    Output,
    Pass,
    Run,
    Skip,
    #[serde(other)]
    Other,
}

/// One line of `go test -json` output (`elapsed` is in seconds).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GoTestEvent {
    pub action: GoTestAction,
    #[serde(default)]
    pub package: String,
    pub test: Option<String>,
    pub elapsed: Option<f64>,
    pub output: Option<String>,
    /// `build-*` events name the package here, not in `package`.
    pub import_path: Option<String>,
    /// `attr` events carry a key/value.
    pub key: Option<String>,
    pub value: Option<String>,
}

pub struct TestRun {
    pub events: Vec<GoTestEvent>,
    pub success: bool,
}

/// Run tests. `None` runs every package (`go test ./...`); `Some` runs each
/// `(package, run_regex)` as its own `go test -run` invocation and aggregates.
pub fn run_tests(
    build_dir: &Path,
    target: Target,
    go_flags: &[String],
    scopes: Option<&[(String, String)]>,
) -> Result<TestRun, GoCliError> {
    let Some(scopes) = scopes else {
        return run_go_test(build_dir, target, go_flags, "./...", None);
    };
    let mut events = Vec::new();
    let mut success = true;
    for (package, run_regex) in scopes {
        let run = run_go_test(build_dir, target, go_flags, package, Some(run_regex))?;
        events.extend(run.events);
        success &= run.success;
    }
    Ok(TestRun { events, success })
}

fn run_go_test(
    build_dir: &Path,
    target: Target,
    go_flags: &[String],
    package: &str,
    run_pattern: Option<&str>,
) -> Result<TestRun, GoCliError> {
    let mut cmd = go_command(target);
    cmd.arg("test").arg("-json").arg("-count=1");
    if let Some(pattern) = run_pattern {
        cmd.arg("-run").arg(pattern);
    }
    for flag in go_flags {
        cmd.arg(flag);
    }
    cmd.arg(package)
        .current_dir(build_dir)
        .stdout(Stdio::piped());

    let spawn_error = |error: io::Error| {
        toolchain_failure().unwrap_or_else(|| GoCliError {
            message: format!("Failed to execute `go test`: {}", error),
            hint: "Check Go installation with `go version`".to_string(),
        })
    };

    let mut child = cmd.spawn().map_err(spawn_error)?;

    let mut events = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(event) = serde_json::from_str::<GoTestEvent>(&line) {
                events.push(event);
            }
        }
    }

    let status = child.wait().map_err(spawn_error)?;

    Ok(TestRun {
        events,
        success: status.success(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn linux() -> Target {
        Target::new("linux", "amd64")
    }

    fn windows() -> Target {
        Target::new("windows", "amd64")
    }

    #[test]
    fn unknown_go_test_action_deserializes_as_other() {
        let event: GoTestEvent = serde_json::from_str(r#"{"Action":"pause"}"#).unwrap();

        assert_eq!(event.action, GoTestAction::Other);
    }

    #[test]
    fn binary_name_uses_last_module_segment() {
        assert_eq!(binary_name("myproj", linux()), "myproj");
        assert_eq!(binary_name("github.com/u/myproj", linux()), "myproj");
    }

    #[test]
    fn cross_binary_name_carries_the_target_before_any_suffix() {
        assert_eq!(cross_binary_name("greet", linux()), "greet_linux_amd64");
        assert_eq!(
            cross_binary_name("greet", windows()),
            "greet_windows_amd64.exe"
        );
        assert_eq!(
            cross_binary_name("weird name!", linux()),
            "weird_name__linux_amd64"
        );
    }

    fn locator_with(deps: Vec<(&str, deps::GoDependency)>) -> TypedefLocator {
        let map = deps
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect::<BTreeMap<_, _>>();
        TypedefLocator::new(map, None, Target::host())
    }

    #[test]
    fn write_go_mod_emits_synthetic_require_and_replace_for_replaced_dep() {
        let dir = tempfile::tempdir().unwrap();
        let locator = locator_with(vec![(
            "github.com/df-mc/dragonfly",
            deps::GoDependency::Replaced {
                source: deps::ReplacementSource::Module {
                    path: "github.com/fork/dragonfly".to_string(),
                    version: "v0.0.0-20260101000000-abcdef123456".to_string(),
                },
                via: None,
            },
        )]);

        let go_directive = toolchain_go_directive();
        write_go_mod(dir.path(), "example.com/app", &locator, &go_directive).unwrap();
        let content = fs::read_to_string(dir.path().join("go.mod")).unwrap();

        assert!(
            content.contains("github.com/df-mc/dragonfly v0.0.0\n"),
            "{}",
            content
        );
        assert!(
            content.contains(
                "replace github.com/df-mc/dragonfly => github.com/fork/dragonfly v0.0.0-20260101000000-abcdef123456"
            ),
            "{}",
            content
        );
    }

    #[test]
    fn write_go_mod_uses_major_matched_synthetic_for_v2_replaced_dep() {
        let dir = tempfile::tempdir().unwrap();
        let locator = locator_with(vec![(
            "example.com/lib/v2",
            deps::GoDependency::Replaced {
                source: deps::ReplacementSource::Module {
                    path: "github.com/fork/lib/v2".to_string(),
                    version: "v2.3.0".to_string(),
                },
                via: None,
            },
        )]);

        let go_directive = toolchain_go_directive();
        write_go_mod(dir.path(), "example.com/app", &locator, &go_directive).unwrap();
        let content = fs::read_to_string(dir.path().join("go.mod")).unwrap();

        assert!(
            content.contains("example.com/lib/v2 v2.0.0\n"),
            "{}",
            content
        );
        assert!(
            content.contains("replace example.com/lib/v2 => github.com/fork/lib/v2 v2.3.0"),
            "{}",
            content
        );
    }

    fn local_dep(path: &str) -> deps::GoDependency {
        deps::GoDependency::Replaced {
            source: deps::ReplacementSource::Local {
                path: path.to_string(),
            },
            via: None,
        }
    }

    #[test]
    fn write_go_mod_local_emits_synthetic_require_and_quoted_directory_replace() {
        let project = tempfile::tempdir().unwrap();
        let module_dir = project.path().join("foo");
        fs::create_dir_all(&module_dir).unwrap();
        fs::write(module_dir.join("go.mod"), "module example.com/me/foo\n").unwrap();
        let target_dir = project.path().join("target");
        fs::create_dir_all(&target_dir).unwrap();

        let mut go_deps = BTreeMap::new();
        go_deps.insert("example.com/me/foo".to_string(), local_dep("foo"));
        let locator =
            TypedefLocator::new(go_deps, Some(project.path().to_path_buf()), Target::host());

        let go_directive = toolchain_go_directive();
        write_go_mod(&target_dir, "example.com/app", &locator, &go_directive).unwrap();
        let content = fs::read_to_string(target_dir.join("go.mod")).unwrap();

        assert!(
            content.contains("example.com/me/foo v0.0.0\n"),
            "{}",
            content
        );
        assert!(
            content.contains("replace example.com/me/foo => \"../foo\""),
            "{}",
            content
        );
    }

    #[test]
    fn relative_replacement_names_the_module_as_go_resolves_it() {
        let parent = tempfile::tempdir().unwrap();
        let project = parent.path().join("project");
        fs::create_dir_all(project.join("target")).unwrap();
        fs::create_dir_all(project.join("libs/foo")).unwrap();
        fs::create_dir_all(parent.path().join("shared")).unwrap();

        for (declared, expected) in [
            ("libs/foo", "../libs/foo"),
            ("./libs/../libs/foo", ".././libs/../libs/foo"),
            ("../shared", "../../shared"),
            (".", "../."),
        ] {
            let module_dir = project.join(declared).canonicalize().unwrap();
            assert_eq!(
                relative_replacement(&project, declared, &module_dir).as_deref(),
                Some(expected),
                "{declared}"
            );
        }
        let absolute = parent.path().join("shared").canonicalize().unwrap();
        assert_eq!(
            relative_replacement(&project, absolute.to_str().unwrap(), &absolute),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn relative_replacement_rejects_a_path_that_go_resolves_to_another_module() {
        use std::os::unix::fs::symlink;

        let parent = tempfile::tempdir().unwrap();
        let project = parent.path().join("project");
        for dir in [
            "project/target",
            "project/foo",
            "external/child",
            "external/foo",
            "relocated/foo",
            "disk/target",
        ] {
            fs::create_dir_all(parent.path().join(dir)).unwrap();
        }
        symlink("../external/child", project.join("link")).unwrap();
        let relocated = parent.path().join("relocated");
        symlink("../disk/target", relocated.join("target")).unwrap();

        let external = parent.path().join("external/foo").canonicalize().unwrap();
        assert_eq!(
            relative_replacement(&project, "link/../foo", &external),
            None
        );
        let internal = relocated.join("foo").canonicalize().unwrap();
        assert_eq!(relative_replacement(&relocated, "foo", &internal), None);
    }

    #[test]
    fn trims_paths_reads_the_last_trimpath_flag() {
        for (tokens, expected) in [
            (&["-trimpath"][..], true),
            (&["--trimpath"], true),
            (&["-trimpath=true"], true),
            (&["-trimpath=false"], false),
            (&["-trimpath", "-trimpath=0"], false),
            (&["-v", "-gcflags=-trimpath"], false),
            (&[], false),
        ] {
            assert_eq!(trims_paths(&flags(tokens)), expected, "{tokens:?}");
        }
    }

    #[test]
    fn write_go_mod_local_errors_on_missing_directory_or_missing_go_mod() {
        let project = tempfile::tempdir().unwrap();
        let target_dir = project.path().join("target");
        fs::create_dir_all(&target_dir).unwrap();

        let mut go_deps = BTreeMap::new();
        go_deps.insert("example.com/me/foo".to_string(), local_dep("foo"));
        let locator = TypedefLocator::new(
            go_deps.clone(),
            Some(project.path().to_path_buf()),
            Target::host(),
        );
        let error = write_go_mod(
            &target_dir,
            "example.com/app",
            &locator,
            &toolchain_go_directive(),
        )
        .unwrap_err();
        assert!(error.contains("example.com/me/foo"), "{}", error);
        assert!(error.contains("does not exist"), "{}", error);

        fs::create_dir_all(project.path().join("foo")).unwrap();
        let locator =
            TypedefLocator::new(go_deps, Some(project.path().to_path_buf()), Target::host());
        let error = write_go_mod(
            &target_dir,
            "example.com/app",
            &locator,
            &toolchain_go_directive(),
        )
        .unwrap_err();
        assert!(error.contains("no `go.mod`"), "{}", error);
    }

    #[test]
    fn go_mod_quote_escapes_backslashes_and_quotes() {
        assert_eq!(go_mod_quote("/plain/path"), "\"/plain/path\"");
        assert_eq!(go_mod_quote("/with space/x"), "\"/with space/x\"");
        assert_eq!(
            go_mod_quote("C:\\Users\\dev\\foo"),
            "\"C:\\\\Users\\\\dev\\\\foo\""
        );
    }

    fn flags(tokens: &[&str]) -> Vec<String> {
        tokens.iter().map(|token| token.to_string()).collect()
    }

    #[test]
    fn unchecked_settings_split_the_flags_that_change_go_files() {
        let settings = UncheckedSettings::from(
            &flags(&[
                "-trimpath",
                "-tags",
                "special",
                "--race",
                "-modfile=alt.mod",
                "-ldflags=-X main.tags=x",
            ]),
            Target::host(),
            None,
        )
        .unwrap();

        assert_eq!(
            settings.removed_flags,
            flags(&["-tags special", "--race", "-modfile=alt.mod"])
        );
        assert_eq!(
            settings.kept_flags,
            flags(&["-trimpath", "-ldflags=-X main.tags=x"])
        );
        assert_eq!(settings.checked_cgo_enabled, None);
    }

    #[test]
    fn unchecked_settings_are_absent_without_a_changed_setting() {
        let go_flags = flags(&["-trimpath", "-v"]);

        assert!(UncheckedSettings::from(&go_flags, Target::host(), None).is_none());
        assert!(UncheckedSettings::from(&go_flags, Target::host(), Some("1")).is_none());
        assert!(UncheckedSettings::from(&go_flags, Target::host(), Some("")).is_none());
        assert!(UncheckedSettings::from(&go_flags, cross_target(), Some("0")).is_none());
    }

    #[test]
    fn unchecked_settings_use_the_cgo_value_of_the_typedefs() {
        let host = UncheckedSettings::from(&[], Target::host(), Some("0")).unwrap();
        let cross = UncheckedSettings::from(&[], cross_target(), Some("1")).unwrap();

        assert_eq!(host.checked_cgo_enabled, Some("1"));
        assert_eq!(cross.checked_cgo_enabled, Some("0"));
    }

    #[test]
    fn unchecked_settings_hint_names_each_setting() {
        let hint = |tokens: &[&str], cgo_enabled| {
            UncheckedSettings::from(&flags(tokens), Target::host(), cgo_enabled)
                .unwrap()
                .hint()
        };

        assert_eq!(
            hint(&["-tags=special"], None),
            "The build passes without `-tags=special`, and Lisette checks Go packages without it. Remove the flag, or change the code to match the Go error above"
        );
        assert_eq!(
            hint(&["-tags=special", "-race", "-asan"], None),
            "The build passes without `-tags=special`, `-race` and `-asan`, and Lisette checks Go packages without them. Remove the flags, or change the code to match the Go error above"
        );
        assert_eq!(
            hint(&[], Some("0")),
            "The build passes with `CGO_ENABLED=1`, and Lisette checks Go packages with cgo on. Build with cgo on, or change the code to match the Go error above"
        );
        assert_eq!(
            hint(&["-race"], Some("0")),
            "The build passes without `-race` and with `CGO_ENABLED=1`, and Lisette checks Go packages with these settings. Change the settings, or change the code to match the Go error above"
        );
    }

    fn cross_target() -> Target {
        if Target::host() == linux() {
            windows()
        } else {
            linux()
        }
    }

    #[test]
    fn is_go_output_flag_catches_every_go_spelling() {
        assert!(is_go_output_flag("-o"));
        assert!(is_go_output_flag("--o"));
        assert!(is_go_output_flag("-o=dist/app"));
        assert!(is_go_output_flag("--o=dist/app"));
        assert!(!is_go_output_flag("-trimpath"));
        assert!(!is_go_output_flag("-ofoo"));
        assert!(!is_go_output_flag("--output"));
    }

    #[test]
    fn binary_name_appends_exe_on_windows() {
        assert_eq!(binary_name("myproj", windows()), "myproj.exe");
        assert_eq!(run_binary_name(windows()), "lis-run.exe");
        assert_eq!(run_binary_name(linux()), "lis-run");
    }

    #[test]
    fn sanitize_replaces_illegal_chars() {
        assert_eq!(sanitize_binary_stem("weird name!"), "weird_name_");
    }

    #[test]
    fn sanitize_never_ends_in_go() {
        assert_eq!(sanitize_binary_stem("foo.go"), "foo");
        assert_eq!(sanitize_binary_stem("foo.go.go"), "foo");
    }

    #[test]
    fn sanitize_strips_leading_reserved_prefixes() {
        assert_eq!(sanitize_binary_stem(".hidden"), "hidden");
        assert_eq!(sanitize_binary_stem("_x"), "x");
    }

    #[test]
    fn sanitize_falls_back_for_empty_or_reserved() {
        assert_eq!(sanitize_binary_stem("___"), "app");
        assert_eq!(sanitize_binary_stem("testdata"), "app");
        assert_eq!(sanitize_binary_stem("vendor"), "app");
    }

    #[test]
    fn sanitize_avoids_windows_reserved_device_names() {
        assert_eq!(sanitize_binary_stem("con"), "app");
        assert_eq!(sanitize_binary_stem("CON"), "app");
        assert_eq!(sanitize_binary_stem("NuL"), "app");
        assert_eq!(sanitize_binary_stem("com1"), "app");
        assert_eq!(sanitize_binary_stem("LPT9"), "app");
        assert_eq!(sanitize_binary_stem("com0"), "com0");
        assert_eq!(sanitize_binary_stem("com10"), "com10");
        assert_eq!(sanitize_binary_stem("console"), "console");
    }

    #[test]
    fn sanitize_avoids_dotted_windows_reserved_names() {
        assert_eq!(sanitize_binary_stem("con.txt"), "app");
        assert_eq!(sanitize_binary_stem("NUL.anything"), "app");
        assert_eq!(sanitize_binary_stem("com1.foo"), "app");
        assert_eq!(sanitize_binary_stem("foo.con"), "foo.con");
        assert_eq!(sanitize_binary_stem("console.txt"), "console.txt");
    }
}
