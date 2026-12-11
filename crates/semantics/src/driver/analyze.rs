use diagnostics::infer;
use std::sync::Arc;
use syntax::ENTRY_PACKAGE_ID;
use syntax::collections::DenseMap;

use rustc_hash::{FxHashMap, FxHashSet};

use diagnostics::{Lint, LisetteDiagnostic, drop_fixes_that_change_comments};
use std::path::Path;
use stdlib::Target;
use syntax::FileParseStatus;
use syntax::ast::BindingId;
use syntax::package_id::{is_go_import, is_internal_package_id};
use syntax::program::{Definition, EmitInput, File, UnusedImports};
use syntax::types::Symbol;

use crate::driver::cache::{CachedInterfaceSatisfactions, EmitStamp, save_package_cache};
use crate::driver::package_graph::DependencyGraph;
use crate::driver::{InferenceOutput, UnreachablePackage, run_inference};
use crate::input::AnalyzeInput;
use crate::model::facts::interface_satisfactions::{
    InterfaceSatisfiedMethods, satisfactions_by_writer, satisfactions_of,
};
use crate::model::facts::{BindingFact, UsageIndex};
use crate::model::map_above_threshold;
use crate::model::store::ENTRY_FILE_ID;
use crate::settle::freeze::RetainedFacts;

use crate::driver::cache::CompiledPackage;
use crate::inspect;
use crate::model::store::Store;
use std::io;
use std::mem;

pub struct Analysis {
    pub emit_input: EmitInput,
    pub emit_stamps: Vec<EmitStamp>,
    pub unreachable_packages: Vec<UnreachablePackage>,
    pub cache_write_failures: Vec<CacheWriteFailure>,
    dependencies: Option<DependencyGraph>,
    bindings: DenseMap<BindingId, BindingFact>,
    usages: UsageIndex,
    errors: Vec<LisetteDiagnostic>,
    lints: Vec<LisetteDiagnostic>,
}

pub struct CacheWriteFailure {
    pub package_id: String,
    pub error: io::Error,
}

#[derive(Clone, Copy)]
pub struct Diagnostics<'a> {
    errors: &'a [LisetteDiagnostic],
    lints: &'a [LisetteDiagnostic],
}

impl<'a> Diagnostics<'a> {
    pub fn iter(self) -> impl Iterator<Item = &'a LisetteDiagnostic> {
        self.errors.iter().chain(self.lints)
    }
}

impl Analysis {
    pub fn dependencies(&self) -> Option<&DependencyGraph> {
        self.dependencies.as_ref()
    }

    pub fn diagnostics(&self) -> Diagnostics<'_> {
        Diagnostics {
            errors: &self.errors,
            lints: &self.lints,
        }
    }

    pub fn bindings(&self) -> &DenseMap<BindingId, BindingFact> {
        &self.bindings
    }

    pub fn usages(&self) -> &UsageIndex {
        &self.usages
    }

    pub fn errors(&self) -> &[LisetteDiagnostic] {
        &self.errors
    }

    pub fn lints(&self) -> &[LisetteDiagnostic] {
        &self.lints
    }

    pub fn push_error(&mut self, error: LisetteDiagnostic) {
        assert!(error.is_error());
        self.errors.push(error);
    }

    pub fn take_diagnostics(&mut self) -> Vec<LisetteDiagnostic> {
        let mut diagnostics = mem::take(&mut self.errors);
        diagnostics.append(&mut self.lints);
        diagnostics
    }

    pub fn failed(&self) -> bool {
        !self.errors().is_empty()
    }

    pub fn entry_has_parse_errors(&self) -> bool {
        self.parse_status(ENTRY_FILE_ID) != FileParseStatus::Clean
    }

    pub fn parse_status(&self, file_id: u32) -> FileParseStatus {
        self.emit_input
            .files
            .get(&file_id)
            .map(|file| file.parse_status)
            .unwrap_or_default()
    }

    pub fn entry_parse_failed(&self) -> bool {
        self.parse_status(ENTRY_FILE_ID) == FileParseStatus::Failed
    }
}

pub fn analyze(input: AnalyzeInput) -> Analysis {
    let target = input.locator.target();
    let reports_unused_items = input.compile_phase.includes_tests();
    let cancellation = input.cancellation.clone();
    let InferenceOutput {
        dependencies,
        mut store,
        facts,
        sink,
        has_pre_check_errors,
        compiled_packages,
        reused_packages,
        cached_packages,
        cached_diagnostics,
        cache_root,
        unreachable_packages,
        entry_parse_errors,
        stale_packages: _,
    } = run_inference_with_current_caches(&input);

    let lint_mode = lint_mode_for_entry(&store);

    let unused_imports = if has_pre_check_errors || cancellation.is_cancelled() {
        UnusedImports::default()
    } else {
        inspect::run_inspection(&store, &facts, &sink, lint_mode)
    };
    let interface_satisfactions =
        cached_interface_satisfactions(&compiled_packages, facts.interface_satisfied_methods());
    let emit_bindings = facts.emit_bindings();
    let RetainedFacts {
        bindings,
        usages,
        checked_bodies,
        files_with_unspellable_types,
        pattern_positions,
    } = facts.into_retained();

    let mut all_diagnostics = sink.into_diagnostics();
    if !has_pre_check_errors && lint_mode == inspect::LintMode::Run {
        all_diagnostics.extend(cached_diagnostics);
    }
    drop_fixes_that_change_comments(&mut all_diagnostics, |file_id| {
        store.get_file(file_id).map(|file| file.source.as_str())
    });
    sort_and_dedup_diagnostics(&store, &mut all_diagnostics, entry_parse_errors);
    drop_unnecessary_mut_after_permission_errors(&mut all_diagnostics);

    let emit_stamps = emit_stamps(&compiled_packages, &reused_packages);

    let writes_caches =
        !cancellation.is_cancelled() && !all_diagnostics.iter().any(LisetteDiagnostic::is_error);
    let cache_write_failures = match cache_root {
        Some(ref cache_root) if writes_caches => save_package_caches(
            &compiled_packages,
            &store,
            cache_root,
            target,
            &all_diagnostics,
            &interface_satisfactions,
        ),
        _ => Vec::new(),
    };
    if !reports_unused_items {
        all_diagnostics.retain(|diagnostic| !inspect::is_unused_item_lint(diagnostic));
    }

    let go_method_policy = store.go_method_policy().clone();
    let go_package_ids: FxHashSet<String> = store
        .packages()
        .keys()
        .filter(|id| is_go_import(id))
        .cloned()
        .collect();
    let exposed_private_types = inspect::exposed_private_types(&store);

    let (files, definitions) = take_files_and_definitions(&mut store);

    let (errors, lints) = classify_diagnostics(all_diagnostics);
    Analysis {
        dependencies,
        emit_input: EmitInput {
            checked_bodies,
            files,
            definitions,
            entry_package_id: ENTRY_PACKAGE_ID.to_string(),
            unused_imports,
            bindings: emit_bindings,
            cached_packages,
            equality_index: store.equality_index,
            test_index: store.test_index,
            go_package_names: store.go_package_names,
            go_package_ids,
            files_with_unspellable_types,
            pattern_positions,
            go_method_policy,
            exposed_private_types,
        },
        emit_stamps,
        unreachable_packages,
        cache_write_failures,
        bindings,
        usages,
        errors,
        lints,
    }
}

fn run_inference_with_current_caches(input: &AnalyzeInput) -> InferenceOutput {
    let mut inference = run_inference(input, &FxHashSet::default());
    if !inference.stale_packages.is_empty()
        && !inference.has_pre_check_errors
        && !input.cancellation.is_cancelled()
    {
        let stale_packages = mem::take(&mut inference.stale_packages);
        inference = run_inference(input, &stale_packages);
    }
    inference
}

fn lint_mode_for_entry(store: &Store) -> inspect::LintMode {
    let entry_parse_status = store
        .get_file(ENTRY_FILE_ID)
        .map(|file| file.parse_status)
        .unwrap_or_default();
    if entry_parse_status == FileParseStatus::Clean {
        inspect::LintMode::Run
    } else {
        inspect::LintMode::Skip
    }
}

fn sort_and_dedup_diagnostics(
    store: &Store,
    diagnostics: &mut Vec<LisetteDiagnostic>,
    entry_parse_errors: Vec<syntax::ParseError>,
) {
    let file_order = |diagnostic: &LisetteDiagnostic| {
        diagnostic
            .file_id()
            .and_then(|file_id| store.get_file(file_id))
            .map(|file| (file.package_id.as_str(), file.name.as_str()))
    };

    diagnostics.sort_by(|a, b| {
        file_order(a)
            .cmp(&file_order(b))
            .then_with(|| LisetteDiagnostic::sort_key(a, b))
    });
    let mut seen = FxHashSet::default();
    diagnostics.retain(|diagnostic| seen.insert(diagnostic.dedup_key()));
    diagnostics.splice(0..0, entry_parse_errors.into_iter().map(Into::into));
}

fn drop_unnecessary_mut_after_permission_errors(diagnostics: &mut Vec<LisetteDiagnostic>) {
    let has_permission_errors = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.is_error() && infer::is_permission_error(diagnostic));

    if has_permission_errors {
        diagnostics.retain(|diagnostic| diagnostic.reported_lint() != Some(Lint::unnecessary_mut));
    }
}

fn save_package_caches(
    compiled_packages: &[CompiledPackage],
    store: &Store,
    cache_root: &Path,
    target: Target,
    all_diagnostics: &[LisetteDiagnostic],
    interface_satisfactions: &FxHashMap<String, CachedInterfaceSatisfactions>,
) -> Vec<CacheWriteFailure> {
    let save = |compiled: &CompiledPackage| {
        let package = store.get_package(&compiled.package_id)?;
        let file_ids: FxHashSet<u32> = package.file_ids().collect();

        let package_lints: Vec<_> = all_diagnostics
            .iter()
            .filter(|diagnostic| {
                !diagnostic.is_error()
                    && diagnostic.file_id().is_none_or(|id| file_ids.contains(&id))
            })
            .collect();
        if !package_lints
            .iter()
            .all(|diagnostic| is_cacheable_lint(diagnostic))
        {
            return None;
        }
        save_package_cache(
            compiled,
            store,
            cache_root,
            target,
            &package_lints,
            interface_satisfactions
                .get(&compiled.package_id)
                .cloned()
                .unwrap_or_default(),
        )
        .err()
        .map(|error| CacheWriteFailure {
            package_id: compiled.package_id.clone(),
            error,
        })
    };

    let failures: Vec<Option<CacheWriteFailure>> =
        map_above_threshold(compiled_packages.len(), compiled_packages, save);
    failures.into_iter().flatten().collect()
}

fn emit_stamps(compiled: &[CompiledPackage], reused: &[CompiledPackage]) -> Vec<EmitStamp> {
    let stamp = |package: &CompiledPackage, reused| EmitStamp {
        package_id: package.package_id.clone(),
        artifact_hash: package.artifact_hash,
        reused,
    };
    compiled
        .iter()
        .map(|package| stamp(package, false))
        .chain(reused.iter().map(|package| stamp(package, true)))
        .collect()
}

fn cached_interface_satisfactions(
    compiled_packages: &[CompiledPackage],
    methods_by_package: &InterfaceSatisfiedMethods,
) -> FxHashMap<String, CachedInterfaceSatisfactions> {
    let mut written_by = satisfactions_by_writer(methods_by_package);
    compiled_packages
        .iter()
        .map(|compiled| {
            let package_id = &compiled.package_id;
            let satisfactions = CachedInterfaceSatisfactions {
                written: written_by.remove(package_id).unwrap_or_default(),
                received: satisfactions_of(methods_by_package, package_id),
            };
            (package_id.clone(), satisfactions)
        })
        .collect()
}

fn take_files_and_definitions(
    store: &mut Store,
) -> (FxHashMap<u32, File>, FxHashMap<Symbol, Definition>) {
    let mut files = FxHashMap::default();
    let mut definitions = FxHashMap::default();
    #[expect(clippy::iter_over_hash_type)]
    for (_, package) in store.take_packages() {
        let package = Arc::try_unwrap(package).unwrap_or_else(|shared| (*shared).clone());
        let is_internal = is_internal_package_id(&package.id);
        definitions.extend(package.definitions);

        if is_internal {
            files.extend(
                package
                    .files
                    .into_iter()
                    .filter(|(_, file)| file.is_d_lis()),
            );
            continue;
        }

        files.extend(package.files);
    }
    (files, definitions)
}

fn is_cacheable_lint(diagnostic: &LisetteDiagnostic) -> bool {
    diagnostic.display_path().is_none() && diagnostic.file_id().is_some()
}

fn classify_diagnostics(
    diagnostics: Vec<LisetteDiagnostic>,
) -> (Vec<LisetteDiagnostic>, Vec<LisetteDiagnostic>) {
    diagnostics
        .into_iter()
        .partition(LisetteDiagnostic::is_error)
}
