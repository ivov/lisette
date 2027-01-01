use rustc_hash::{FxHashMap, FxHashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::go_cli;
use crate::output;
use crate::reference;
use deps::TypedefLocator;
use diagnostics::render::{self, Filter, OutputFormat};
use diagnostics::{Fix, apply_fixes};
use lisette::fs::LocalFileSystem;
use lisette::fs::collect_lis_filepaths_recursive;
use lisette::fs::relative_to_cwd;
use lisette::pipeline::{
    CompileConfig, CompileEntry, CompileInput, CompileMode, CompileResult, CompileScope,
    ProjectKind, compile,
};
use std::time::Duration;

use semantics::{Loader, MemoryLoader};

use crate::cli_error;
use crate::command::CheckAction;
use crate::handlers::build::ProjectLayout;
use crate::handlers::project::FileTarget;
use crate::lock::acquire_target_lock;
use crate::workspace::WorkspaceBindgen;
use semantics::is_typedef_file;

struct CheckOptions {
    filter: Filter,
    format: OutputFormat,
    action: CheckAction,
    target: stdlib::Target,
}

#[derive(Clone)]
struct ScannedSources {
    sources: Vec<PathBuf>,
    test_sources: Vec<PathBuf>,
}

struct ReadFailure;

impl CheckOptions {
    fn fixes(&self) -> bool {
        matches!(self.action, CheckAction::Fix { .. })
    }

    fn deny_warnings(&self) -> bool {
        match self.action {
            CheckAction::Inspect { deny_warnings } | CheckAction::Fix { deny_warnings } => {
                deny_warnings
            }
        }
    }
}

pub fn check(
    path: Option<String>,
    filter: Filter,
    action: CheckAction,
    format: OutputFormat,
    build_target: stdlib::Target,
) -> i32 {
    let target = path.unwrap_or_else(|| ".".to_string());
    let target_path = Path::new(&target);

    if !target_path.exists() {
        cli_error!(
            "Failed to check",
            format!("Path `{}` does not exist", target),
            "Check the path and try again"
        );
        return 1;
    }

    let options = CheckOptions {
        filter,
        format,
        action,
        target: build_target,
    };

    if !target_path.is_dir() {
        return check_file(target_path, &options);
    }

    if target_path.join("lisette.toml").exists() {
        return check_project(target_path, &options);
    }

    check_loose_dir(target_path, &options)
}

struct Snapshot {
    source: Option<String>,
    locator: TypedefLocator,
}

impl Snapshot {
    fn read(file: &Path, target: stdlib::Target) -> Self {
        let bare = || TypedefLocator::new(Default::default(), None, target);
        let Ok(source) = fs::read_to_string(file) else {
            return Self {
                source: None,
                locator: bare(),
            };
        };
        let locator =
            super::script::script_locator(&source, file, super::script_deps::Mode::Offline, target)
                .map_or_else(|_| bare(), |(locator, _)| locator);
        Self {
            source: Some(source),
            locator,
        }
    }

    fn of(locator: TypedefLocator) -> Self {
        Self {
            source: None,
            locator,
        }
    }
}

fn check_file(file_path: &Path, options: &CheckOptions) -> i32 {
    match super::project::resolve_file_target(file_path) {
        FileTarget::ProjectEntry { root } | FileTarget::ProjectPackage { root } => {
            check_project(&root, options)
        }
        FileTarget::Script { inside_project } => check_single_file(
            file_path,
            options,
            CompileScope::Script { inside_project },
            Snapshot::read(file_path, options.target),
            "main",
            None,
        ),
    }
}

fn check_project(project_path: &Path, options: &CheckOptions) -> i32 {
    let layout = match super::build::resolve_project_layout(project_path) {
        Some(layout) => layout,
        None => return 1,
    };

    let (manifest, locator) =
        match TypedefLocator::from_project_with_manifest(project_path, options.target) {
            Ok(pair) => pair,
            Err(msg) => {
                cli_error!("Failed to check project", msg, "Fix `lisette.toml`");
                return 1;
            }
        };

    let target_dir = project_path.join("target");
    if let Err(e) = fs::create_dir_all(&target_dir) {
        cli_error!(
            "Failed to check project",
            format!("Failed to create target directory: {}", e),
            "Check directory permissions"
        );
        return 1;
    }

    let target_lock = match acquire_target_lock(&target_dir) {
        Ok(f) => f,
        Err(code) => return code,
    };

    let _ = reference::write_to(project_path);

    let go_directive = go_cli::go_directive_for(layout.kind);
    if let Err(e) =
        go_cli::write_go_mod(&target_dir, &manifest.project.name, &locator, &go_directive)
    {
        cli_error!(
            "Failed to check project",
            e,
            "Check file permissions on `target/go.mod`"
        );
        return 1;
    }

    let typedef_cache_dir = deps::typedef_cache_dir(project_path);

    let bindgen = Arc::new(WorkspaceBindgen::new(
        target_dir,
        typedef_cache_dir,
        locator.target(),
    ));
    // Batch-warm the typedef cache so the lazy path during compile is all hits.
    bindgen.warm(project_path, &locator);
    let locator = locator.with_bindgen(bindgen);

    let go_module = manifest.project.name;
    let ProjectLayout {
        kind,
        sources,
        test_sources,
    } = layout;
    let scanned = ScannedSources {
        sources,
        test_sources,
    };
    let result = match kind {
        ProjectKind::Binary => {
            let src_main = project_path.join("src").join("main.lis");
            check_single_file(
                &src_main,
                options,
                CompileScope::Project(project_path.to_path_buf()),
                Snapshot::of(locator),
                &go_module,
                Some(scanned),
            )
        }
        ProjectKind::Library => {
            let start = Instant::now();
            let src_dir = project_path.join("src");
            let compile = || {
                Ok(compile_project_entry(
                    &src_dir,
                    CompileInput::Library,
                    CompileScope::Project(project_path.to_path_buf()),
                    locator.clone(),
                    &go_module,
                    Some(scanned.clone()),
                ))
            };
            let mut fixes = FixSummary::default();
            match compile_with_fixes(compile, options, &mut fixes) {
                Ok(result) => report_check(&result, options, start, &fixes),
                Err(ReadFailure) => 1,
            }
        }
    };
    drop(target_lock);
    result
}

fn check_single_file(
    file_path: &Path,
    options: &CheckOptions,
    scope: CompileScope,
    snapshot: Snapshot,
    go_module: &str,
    scanned: Option<ScannedSources>,
) -> i32 {
    let start = Instant::now();
    let Snapshot {
        mut source,
        locator,
    } = snapshot;
    let compile = || {
        let snapshot = Snapshot {
            source: source.take(),
            locator: locator.clone(),
        };
        compile_single_file(
            file_path,
            scope.clone(),
            snapshot,
            go_module,
            scanned.clone(),
        )
    };
    let mut fixes = FixSummary::default();
    match compile_with_fixes(compile, options, &mut fixes) {
        Ok(result) => report_check(&result, options, start, &fixes),
        Err(ReadFailure) => 1,
    }
}

fn report_check(
    result: &CompileResult,
    options: &CheckOptions,
    start: Instant,
    fixes: &FixSummary,
) -> i32 {
    let unix = matches!(options.format, OutputFormat::Unix);
    let get_source = |file_id: u32| {
        result
            .sources
            .get(&file_id)
            .map(|info| (info.source.clone(), info.filename.clone()))
    };
    let counts = if unix {
        let (output, counts) = render::render_unix(
            &result.diagnostics,
            render::SourceCache::new(get_source),
            result.user_file_count,
            &options.filter,
        );
        print!("{}", output);
        counts
    } else {
        render::render_all(
            &result.diagnostics,
            render::SourceCache::new(get_source),
            result.user_file_count,
            &options.filter,
        )
    };
    if !unix {
        if counts.errors + counts.warnings + counts.info == 0 {
            eprintln!();
        }
        if options.fixes() {
            print_fix_summary(fixes, start.elapsed());
        }
        render::print_summary(
            counts.files,
            start.elapsed(),
            counts.errors,
            counts.warnings,
            counts.info,
        );
    }
    exit_code(counts.errors, counts.warnings, options.deny_warnings()) | fixes.exit_code()
}

fn compile_single_file(
    file_path: &Path,
    scope: CompileScope,
    snapshot: Snapshot,
    go_module: &str,
    scanned: Option<ScannedSources>,
) -> Result<CompileResult, ReadFailure> {
    let Snapshot { source, locator } = snapshot;
    let source = match source.ok_or(()).or_else(|_| fs::read_to_string(file_path)) {
        Ok(s) => s,
        Err(e) => {
            cli_error!(
                "Failed to check",
                format!("Failed to read `{}`: {}", file_path.display(), e),
                "Check file permissions"
            );
            return Err(ReadFailure);
        }
    };

    let entry_name = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("main.lis")
        .to_string();
    let entry_display =
        relative_to_cwd(file_path).unwrap_or_else(|| file_path.display().to_string());

    let input = CompileInput::Binary(CompileEntry {
        source: &source,
        filename: &entry_name,
        display_path: &entry_display,
    });
    if matches!(scope, CompileScope::Script { .. }) {
        return Ok(compile_entry(
            input,
            scope,
            &locator,
            go_module,
            &MemoryLoader::new(),
        ));
    }

    let working_dir = file_path.parent().unwrap_or_else(|| Path::new("."));
    Ok(compile_project_entry(
        working_dir,
        input,
        scope,
        locator,
        go_module,
        scanned,
    ))
}

fn compile_project_entry(
    dir: &Path,
    input: CompileInput<'_>,
    scope: CompileScope,
    locator: TypedefLocator,
    go_module: &str,
    scanned: Option<ScannedSources>,
) -> CompileResult {
    let project_root = locator.project_root().map(|p| p.to_path_buf());

    let fs = match scanned {
        Some(ScannedSources {
            sources,
            test_sources,
        }) => LocalFileSystem::with_scanned_sources(
            dir,
            project_root.as_deref(),
            sources,
            test_sources,
        ),
        None => LocalFileSystem::new(dir.to_str().unwrap_or("."), project_root.as_deref()),
    };
    compile_entry(input, scope, &locator, go_module, &fs)
}

fn compile_entry(
    input: CompileInput<'_>,
    scope: CompileScope,
    locator: &TypedefLocator,
    go_module: &str,
    loader: &dyn Loader,
) -> CompileResult {
    let config = CompileConfig {
        mode: CompileMode::Check,
        go_module,
        entry_package_name: "main",
        scope,
        locator,
        trimmed_source_root: None,
    };
    compile(input, config, loader)
}

fn check_loose_dir(dir: &Path, options: &CheckOptions) -> i32 {
    let mut files = collect_lis_filepaths_recursive(dir);
    files.sort();

    if files.is_empty() {
        cli_error!(
            "Failed to check",
            format!("No `.lis` files found in `{}`", dir.display()),
            "Provide a path to a `.lis` file or directory containing `.lis` files"
        );
        return 1;
    }

    let mut projects: Vec<PathBuf> = Vec::new();
    let mut loose: Vec<(&PathBuf, bool)> = Vec::new();
    for file in &files {
        match super::project::resolve_file_target(file) {
            FileTarget::ProjectEntry { root } | FileTarget::ProjectPackage { root } => {
                if !projects.contains(&root) {
                    projects.push(root);
                }
            }
            FileTarget::Script { .. } if is_typedef_file(&file.to_string_lossy()) => {}
            FileTarget::Script { inside_project } => loose.push((file, inside_project)),
        }
    }

    let mut project_code = 0;
    for root in &projects {
        project_code |= check_project(root, options);
    }
    if loose.is_empty() && !projects.is_empty() {
        return project_code;
    }

    let mut total_errors = 0;
    let mut total_warnings = 0;
    let mut total_info = 0;
    let mut total_files = 0;
    let mut read_failures = 0;

    let unix = matches!(options.format, OutputFormat::Unix);
    let start = Instant::now();

    let mut fix_summary = FixSummary::default();

    for (file, inside_project) in loose {
        let compile = || {
            compile_single_file(
                file,
                CompileScope::Script { inside_project },
                Snapshot::read(file, options.target),
                "main",
                None,
            )
        };
        let Ok(compiled) = compile_with_fixes(compile, options, &mut fix_summary) else {
            read_failures += 1;
            continue;
        };

        let get_source = |file_id: u32| {
            compiled
                .sources
                .get(&file_id)
                .map(|info| (info.source.clone(), info.filename.clone()))
        };
        let counts = if unix {
            let (output, counts) = render::render_unix(
                &compiled.diagnostics,
                render::SourceCache::new(get_source),
                compiled.user_file_count,
                &options.filter,
            );
            print!("{}", output);
            counts
        } else {
            render::render_all(
                &compiled.diagnostics,
                render::SourceCache::new(get_source),
                compiled.user_file_count,
                &options.filter,
            )
        };
        total_errors += counts.errors;
        total_warnings += counts.warnings;
        total_info += counts.info;
        total_files += compiled.user_file_count;
    }

    let elapsed = start.elapsed();

    let all_errors = total_errors + read_failures;
    if !unix {
        if total_errors + total_warnings + total_info == 0 {
            eprintln!();
        }
        if options.fixes() {
            print_fix_summary(&fix_summary, elapsed);
        }
        render::print_summary(total_files, elapsed, all_errors, total_warnings, total_info);
    }

    project_code
        | exit_code(all_errors, total_warnings, options.deny_warnings())
        | fix_summary.exit_code()
}

fn exit_code(errors: usize, warnings: usize, deny_warnings: bool) -> i32 {
    i32::from(errors > 0 || (deny_warnings && warnings > 0))
}

const MAX_FIX_PASSES: usize = 10;

#[derive(Default)]
struct FixSummary {
    applied: usize,
    changed_files: FxHashSet<String>,
    failed_files: FxHashSet<String>,
}

impl FixSummary {
    fn exit_code(&self) -> i32 {
        i32::from(!self.failed_files.is_empty())
    }
}

fn compile_with_fixes(
    mut compile: impl FnMut() -> Result<CompileResult, ReadFailure>,
    options: &CheckOptions,
    summary: &mut FixSummary,
) -> Result<CompileResult, ReadFailure> {
    if !options.fixes() {
        return compile();
    }
    for _ in 0..MAX_FIX_PASSES {
        let result = compile()?;
        let applied_before = summary.applied;
        apply_result_fixes(&result, summary);
        if summary.applied == applied_before {
            return Ok(result);
        }
    }
    compile()
}

fn apply_result_fixes(result: &CompileResult, summary: &mut FixSummary) {
    let mut by_file: FxHashMap<u32, Vec<&Fix>> = FxHashMap::default();
    for diagnostic in result.diagnostics.iter() {
        let Some(fix) = diagnostic.suggested_fix() else {
            continue;
        };
        let Some(file_id) = diagnostic.file_id() else {
            continue;
        };
        by_file.entry(file_id).or_default().push(fix);
    }

    #[expect(clippy::iter_over_hash_type)]
    for (file_id, fixes) in by_file {
        let Some(info) = result.sources.get(&file_id) else {
            continue;
        };
        let path = Path::new(&info.filename);
        if !path.is_file() || summary.failed_files.contains(&info.filename) {
            continue;
        }

        let applied = apply_fixes(&info.source, fixes);
        if applied.applied == 0 {
            continue;
        }

        let errors_before = syntax::build_ast(&info.source, file_id).errors.len();
        let errors_after = syntax::build_ast(&applied.source, file_id).errors.len();
        if errors_after >= errors_before.max(1) {
            cli_error!(
                "Skipped a fix",
                format!(
                    "Applying fixes to `{}` would produce invalid syntax",
                    info.filename
                ),
                "A lint fix that breaks syntax is a bug in Lisette. Please report it at https://github.com/ivov/lisette/issues"
            );
            summary.failed_files.insert(info.filename.clone());
            continue;
        }

        match fs::File::create(path).and_then(|mut file| file.write_all(applied.source.as_bytes()))
        {
            Ok(()) => {
                summary.applied += applied.applied;
                summary.changed_files.insert(info.filename.clone());
            }
            Err(e) => {
                cli_error!(
                    "Failed to write fix",
                    format!("Failed to write `{}`: {}", info.filename, e),
                    "Check file permissions"
                );
                summary.failed_files.insert(info.filename.clone());
            }
        }
    }
}

fn print_fix_summary(summary: &FixSummary, elapsed: Duration) {
    let time_display = output::format_elapsed(elapsed);

    if summary.changed_files.is_empty() {
        eprintln!("  ✓ No fixes applied {}", time_display);
    } else {
        let fix_word = if summary.applied == 1 { "fix" } else { "fixes" };
        let location = if summary.changed_files.len() == 1 {
            "in 1 file".to_string()
        } else {
            format!("across {} files", summary.changed_files.len())
        };
        eprintln!(
            "  ✓ Applied {} {} {} {}",
            summary.applied, fix_word, location, time_display
        );
    }
}

#[cfg(test)]
mod tests {
    use super::exit_code;

    #[test]
    fn warnings_are_ignored_without_deny() {
        assert_eq!(exit_code(0, 3, false), 0);
        assert_eq!(exit_code(2, 3, false), 1);
    }

    #[test]
    fn deny_makes_warnings_fail_the_check() {
        assert_eq!(exit_code(0, 1, true), 1);
        assert_eq!(exit_code(0, 3, true), 1);
    }

    #[test]
    fn deny_with_no_warnings_still_passes() {
        assert_eq!(exit_code(0, 0, true), 0);
    }

    #[test]
    fn diagnostic_totals_never_wrap_to_a_false_success() {
        assert_eq!(exit_code(0, 256, true), 1);
        assert_eq!(exit_code(256, 0, false), 1);
        assert_eq!(exit_code(128, 128, true), 1);
    }
}
