use std::sync::Arc;
use syntax::ENTRY_PACKAGE_ID;
use syntax::collections::DenseMap;

use rustc_hash::{FxHashMap, FxHashSet};

use diagnostics::LisetteDiagnostic;
use std::path::Path;
use stdlib::Target;
use syntax::FileParseStatus;
use syntax::ast::BindingId;
use syntax::program::{
    Definition, EmitInput, File, UnusedImports, is_go_import, is_internal_package_id,
};
use syntax::types::Symbol;

use crate::driver::cache::{EmitStamp, save_package_cache};
use crate::driver::package_graph::DependencyGraph;
use crate::driver::{InferenceOutput, run_inference};
use crate::input::AnalyzeInput;
use crate::model::PARALLEL_THRESHOLD;
use crate::model::facts::{BindingFact, UsageIndex};
use crate::model::store::ENTRY_FILE_ID;
use crate::settle::freeze::RetainedFacts;

use crate::driver::cache::CompiledPackage;
use crate::inspect;
use crate::model::store::Store;
use std::mem;

pub struct Analysis {
    pub emit_input: EmitInput,
    pub emit_stamps: Vec<EmitStamp>,
    pub unreachable_packages: Vec<String>,
    dependencies: Option<DependencyGraph>,
    bindings: DenseMap<BindingId, BindingFact>,
    usages: UsageIndex,
    errors: Vec<LisetteDiagnostic>,
    lints: Vec<LisetteDiagnostic>,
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
    let unused_item_reporting = if input.compile_phase.includes_tests() {
        inspect::UnusedItemReporting::Report
    } else {
        inspect::UnusedItemReporting::Suppress
    };
    let cancellation = input.cancellation.clone();
    let InferenceOutput {
        dependencies,
        mut store,
        facts,
        sink,
        has_pre_check_errors,
        compiled_packages,
        cached_packages,
        cached_diagnostics,
        cache_root,
        unreachable_packages,
        entry_parse_errors,
    } = run_inference(input);
    let lint_mode = lint_mode_for_entry(&store);

    let unused_imports = if has_pre_check_errors || cancellation.is_cancelled() {
        UnusedImports::default()
    } else {
        inspect::run_inspection(&store, &facts, &sink, lint_mode, unused_item_reporting)
    };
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
    sort_and_dedup_diagnostics(&mut all_diagnostics, entry_parse_errors);
    drop_unnecessary_mut_after_permission_errors(&mut all_diagnostics);

    let emit_stamps: Vec<EmitStamp> = compiled_packages
        .iter()
        .map(|c| EmitStamp {
            package_id: c.package_id.clone(),
            artifact_hash: c.artifact_hash,
        })
        .collect();

    if let Some(ref cache_root) = cache_root
        && !cancellation.is_cancelled()
        && !all_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.is_error())
    {
        save_package_caches(
            &compiled_packages,
            &store,
            cache_root,
            target,
            &all_diagnostics,
        );
    }

    let go_method_policy = store.go_method_policy().clone();
    let go_package_ids: FxHashSet<String> = store
        .packages()
        .keys()
        .filter(|id| is_go_import(id))
        .cloned()
        .collect();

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
        },
        emit_stamps,
        unreachable_packages,
        bindings,
        usages,
        errors,
        lints,
    }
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
    diagnostics: &mut Vec<LisetteDiagnostic>,
    entry_parse_errors: Vec<syntax::ParseError>,
) {
    diagnostics.sort_by(LisetteDiagnostic::sort_key);
    let mut seen = FxHashSet::default();
    diagnostics.retain(|diagnostic| seen.insert(diagnostic.dedup_key()));
    diagnostics.splice(0..0, entry_parse_errors.into_iter().map(Into::into));
}

fn drop_unnecessary_mut_after_permission_errors(diagnostics: &mut Vec<LisetteDiagnostic>) {
    let has_permission_errors = diagnostics.iter().any(|diagnostic| {
        diagnostic.is_error()
            && matches!(
                diagnostic.code_str(),
                Some(
                    "infer.write_through_read_only"
                        | "infer.needs_writable"
                        | "infer.immutable"
                        | "infer.value_receiver_immutable"
                        | "infer.aliased_writable_argument"
                )
            )
    });
    if has_permission_errors {
        diagnostics.retain(|diagnostic| diagnostic.code_str() != Some("lint.unnecessary_mut"));
    }
}

fn save_package_caches(
    compiled_packages: &[CompiledPackage],
    store: &Store,
    cache_root: &Path,
    target: Target,
    all_diagnostics: &[LisetteDiagnostic],
) {
    let save = |compiled: &CompiledPackage| {
        let Some(package) = store.get_package(&compiled.package_id) else {
            return;
        };
        let file_ids: FxHashSet<u32> = package.file_ids().collect();

        let package_lints: Vec<_> = all_diagnostics
            .iter()
            .filter(|diagnostic| {
                !diagnostic.is_error()
                    && diagnostic.file_id().is_none_or(|id| file_ids.contains(&id))
            })
            .collect();
        let has_methods = package.definitions.values().any(|definition| {
            definition
                .methods()
                .is_some_and(|methods| !methods.is_empty())
        });
        if (package_lints.is_empty() || !has_methods)
            && package_lints
                .iter()
                .all(|diagnostic| is_cacheable_lint(diagnostic))
            && let Err(error) =
                save_package_cache(compiled, store, cache_root, target, &package_lints)
        {
            eprintln!(
                "warning: failed to write cache for {}: {error}",
                compiled.package_id
            );
        }
    };
    if compiled_packages.len() < PARALLEL_THRESHOLD {
        compiled_packages.iter().for_each(save);
    } else {
        use rayon::prelude::*;
        compiled_packages.par_iter().for_each(save);
    }
}

fn take_files_and_definitions(
    store: &mut Store,
) -> (FxHashMap<u32, File>, FxHashMap<Symbol, Definition>) {
    let mut files = FxHashMap::default();
    let mut definitions = FxHashMap::default();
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
    diagnostic.file_location().is_none()
        && diagnostic.file_id().is_some()
        && matches!(
            diagnostic.code_str(),
            Some(
                "lint.unused_variable"
                    | "lint.unused_param"
                    | "lint.unnecessary_mut"
                    | "lint.assigned_but_never_read"
                    | "lint.shadowed_capture"
                    | "lint.unnecessary_reference"
                    | "lint.redundant_operation"
                    | "lint.self_comparison"
                    | "lint.self_assignment"
                    | "lint.double_bool_negation"
                    | "lint.double_int_negation"
                    | "lint.excess_parens_on_condition"
                    | "lint.let_and_return"
                    | "lint.redundant_rebinding"
                    | "lint.discarded_unit_binding"
                    | "lint.uninterpolated_fstring"
                    | "lint.unprefixed_fstring"
                    | "lint.expression_only_fstring"
                    | "lint.redundant_pipeline_placeholder"
                    | "lint.unnecessary_raw_string"
            )
        )
}

fn classify_diagnostics(
    diagnostics: Vec<LisetteDiagnostic>,
) -> (Vec<LisetteDiagnostic>, Vec<LisetteDiagnostic>) {
    diagnostics
        .into_iter()
        .partition(LisetteDiagnostic::is_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::input::loader::MemoryLoader;
    use crate::input::{AnalysisScope, CompilePhase, EntryFile, ProjectKind, RecoverTarget};

    #[test]
    fn analysis_classifies_diagnostics_by_severity() {
        let (errors, lints) = classify_diagnostics(vec![
            LisetteDiagnostic::warn("warning"),
            LisetteDiagnostic::error("error"),
            LisetteDiagnostic::info("info"),
        ]);

        let messages = errors
            .iter()
            .chain(&lints)
            .map(LisetteDiagnostic::plain_message)
            .collect::<Vec<_>>();
        assert_eq!(messages, vec!["error", "warning", "info"]);
    }

    #[test]
    fn analysis_retains_navigation_links() {
        let source = "fn main() {\n  let value = 1\n  let _ = value\n}\n";
        let mut loader = MemoryLoader::new();
        loader.add_file(ENTRY_PACKAGE_ID, "main.lis", source);
        let locator = Default::default();

        let analysis = analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: false,
            scope: AnalysisScope::Script {
                inside_project: false,
            },
            loader: &loader,
            entry: Some(EntryFile::new(
                source.to_string(),
                "main.lis".to_string(),
                "main.lis".to_string(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &locator,
            go_module: "",
            disable_cache: true,
            recover_target: RecoverTarget::None,
        });

        let value_span = analysis
            .bindings()
            .values()
            .find(|binding| binding.name == "value")
            .map(|binding| binding.span)
            .expect("value binding should be retained");
        assert!(
            analysis
                .usages()
                .into_iter()
                .any(|usage| usage.definition_span == value_span),
            "value usage should link back to its retained binding"
        );
    }

    #[test]
    fn analysis_derives_recovered_entry_status_from_the_file() {
        let source = "fn valid() {}\nfn broken(";
        let loader = MemoryLoader::new();
        let locator = Default::default();

        let analysis = analyze(AnalyzeInput {
            cancellation: Default::default(),
            load_siblings: false,
            scope: AnalysisScope::Script {
                inside_project: false,
            },
            loader: &loader,
            entry: Some(EntryFile::recovering(
                source.to_string(),
                "main.lis".to_string(),
                "main.lis".to_string(),
            )),
            compile_phase: CompilePhase::Check,
            project_kind: ProjectKind::Binary,
            locator: &locator,
            go_module: "",
            disable_cache: true,
            recover_target: RecoverTarget::None,
        });

        assert_eq!(
            analysis.parse_status(ENTRY_FILE_ID),
            FileParseStatus::Recovered
        );
        assert!(analysis.entry_has_parse_errors());
        assert!(!analysis.entry_parse_failed());
    }
}
