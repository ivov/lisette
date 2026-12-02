use std::iter;
use std::sync::Arc;

use stdlib::Target;

use crate::go_cli;
use crate::handlers::project::MutationProject;
use crate::handlers::reconciliation::{
    ReachedModules, declare_reached_modules, open_manifest_document,
    reconcile_declared_replacements, remove_unreachable_from_manifest, save_manifest_document,
};
use crate::output::{print_sync_summary, print_warning};
use crate::typedef_regen::{PrewarmOutcome, prewarm_typedef_cache};
use crate::typedef_scan::{SourceScanError, scan_project_imports};
use crate::workspace::WorkspaceBindgen;
use crate::{cli_error, error};
use std::path::Path;

pub fn sync(script: Option<&str>) -> i32 {
    if let Some(script) = script {
        return super::script_sync::run(Path::new(script));
    }

    let project = match MutationProject::open() {
        Ok(project) => project,
        Err(code) => return code,
    };
    let project_root = &project.root;
    let target_dir = &project.target_dir;

    let scanned = match scan_project_imports(project_root) {
        Ok(pkgs) => pkgs,
        Err(SourceScanError::Parse { path, message }) => {
            cli_error!(
                "Source parse error",
                format!("Failed to parse `{}`: {}", path.display(), message),
                "Fix the parse error and rerun `lis sync`"
            );
            return 1;
        }
        Err(SourceScanError::Read { path, error }) => {
            error!(
                "failed to read source",
                format!("Failed to read `{}`: {}", path.display(), error)
            );
            return 1;
        }
    };
    let all_imports: Vec<String> = scanned.all().map(str::to_string).collect();
    let non_blank_imports: Vec<String> = scanned.non_blank().map(str::to_string).collect();

    // Drop dead `via` entries (replaced ones included) before any go.mod write,
    // so a stale replacement cannot poison later Go commands.
    let possible_owners: Vec<String> = all_imports
        .iter()
        .flat_map(|import| {
            import
                .match_indices('/')
                .map(|(index, _)| import[..index].to_string())
                .chain(iter::once(import.clone()))
        })
        .collect();
    let mut changes = match remove_unreachable_from_manifest(project_root, &possible_owners) {
        Ok(changes) => changes,
        Err(code) => return code,
    };
    let manifest = match deps::parse_manifest(project_root) {
        Ok(m) => m,
        Err(msg) => {
            error!("failed to read manifest", msg);
            return 1;
        }
    };

    let mut added = match reconcile_declared_replacements(project_root, target_dir, &manifest) {
        Ok(added) => added,
        Err(code) => return code,
    };
    let (prewarm_result, reached, needs_separator) = if !all_imports.is_empty() {
        match prewarm_declaring_missing(&project, &non_blank_imports, &all_imports, &mut added) {
            Ok(prewarmed) => prewarmed,
            Err(code) => return code,
        }
    } else {
        (
            Ok(()),
            ReachedModules {
                complete: true,
                ..ReachedModules::default()
            },
            false,
        )
    };

    let scan_complete = prewarm_result.is_ok() && reached.complete;
    match remove_unused_direct(project_root, &all_imports, &reached, scan_complete) {
        Ok(direct_changes) => changes.extend(direct_changes),
        Err(code) => return code,
    }

    let post_changes = match remove_unreachable_from_manifest(project_root, &all_imports) {
        Ok(changes) => changes,
        Err(code) => return code,
    };
    changes.extend(post_changes);

    print_sync_summary("Manifest", &added, &changes, needs_separator);

    prewarm_result.err().unwrap_or(0)
}

fn remove_unused_direct(
    project_root: &Path,
    imports: &[String],
    reached: &ReachedModules,
    scan_complete: bool,
) -> Result<deps::ViaChanges, i32> {
    let mut manifest = open_manifest_document(project_root)?;
    let changes =
        deps::remove_unused_direct(&mut manifest.document, imports, &reached.parents_by_module)
            .map_err(|msg| {
                error!("failed to update manifest", msg);
                1
            })?;
    if changes.is_empty() {
        return Ok(changes);
    }
    if !scan_complete {
        let kept: Vec<String> = changes
            .demoted
            .iter()
            .chain(&changes.removed)
            .map(|module| format!("`{}`", module))
            .collect();
        print_warning(&format!(
            "kept direct dependencies that no source file imports ({}), because the Go import scan did not complete",
            kept.join(", ")
        ));
        return Ok(deps::ViaChanges::default());
    }
    save_manifest_document(&manifest)?;
    Ok(changes)
}

fn read_manifest(project_root: &Path) -> Result<deps::Manifest, i32> {
    deps::parse_manifest(project_root).map_err(|msg| {
        error!("failed to read manifest", msg);
        1
    })
}

/// Prewarm, declaring reached modules into `added` until none are missing.
fn prewarm_declaring_missing(
    project: &MutationProject,
    typedef_imports: &[String],
    all_imports: &[String],
    added: &mut Vec<String>,
) -> Result<(Result<(), i32>, ReachedModules, bool), i32> {
    let (mut outcome, mut printed) = prewarm(project, typedef_imports)?;
    let reached = loop {
        let manifest = read_manifest(&project.root)?;
        let reached =
            declare_reached_modules(&project.root, &project.target_dir, &manifest, all_imports)?;
        if reached.added.is_empty() {
            if outcome.missing_transitive.is_empty() {
                break reached;
            }
            let packages: Vec<String> = outcome
                .missing_transitive
                .iter()
                .map(|pkg| format!("`{}`", pkg))
                .collect();
            cli_error!(
                "Undeclared Go dependency",
                format!(
                    "No declared module contains {}, which Go typedefs import",
                    packages.join(", ")
                ),
                "Declare the module that contains each package with `lis add <module>`"
            );
            return Err(1);
        }
        added.extend(reached.added);
        let (next, next_printed) = prewarm(project, typedef_imports)?;
        outcome = next;
        printed |= next_printed;
    };
    Ok((outcome.result, reached, printed))
}

/// Write `target/go.mod`, then prewarm. The bool tells if progress was printed.
fn prewarm(project: &MutationProject, imports: &[String]) -> Result<(PrewarmOutcome, bool), i32> {
    let project_root = &project.root;
    let target_dir = &project.target_dir;
    let manifest = read_manifest(project_root)?;
    let target = Target::host();

    let locator = deps::TypedefLocator::new(
        manifest.go_deps().clone(),
        Some(project_root.clone()),
        target,
    );
    let go_directive = go_cli::project_go_directive(project_root);
    if let Err(msg) =
        go_cli::write_go_mod(target_dir, &manifest.project.name, &locator, &go_directive)
    {
        error!("failed to write target/go.mod", msg);
        return Err(1);
    }

    let typedef_cache_dir = &project.typedef_cache_dir;
    let runner = Arc::new(WorkspaceBindgen::new(
        target_dir.clone(),
        typedef_cache_dir.clone(),
        target,
    ));
    let locator = locator.with_bindgen(runner.clone());
    let warmed = runner.warm(project_root, &locator);
    let outcome = prewarm_typedef_cache(imports, &locator);
    Ok((outcome, warmed || runner.progress_emitted()))
}
