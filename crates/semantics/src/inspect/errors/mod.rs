mod always_true_disjunction;
mod ast_visit;
mod complex_sub_expression;
mod constant_not_screaming_snake_case;
mod constant_overflow;
mod convert_nan_to_int;
mod decimal_file_mode;
mod division_by_zero;
mod duplicate_binding_in_pattern;
mod duplicate_map_keys;
mod empty_infinite_loop;
mod empty_range;
mod empty_select_default;
mod enum_variant_constructor_value;
mod impossible_comparison;
mod index_out_of_bounds;
mod instantiation_cycle;
mod interpolation_without_stringer;
mod irrefutable_patterns;
mod json_method_override;
mod json_non_serializable_field;
mod map_field_chain_assignment;
mod min_max;
mod nan_comparison;
mod native_value_usage;
mod newtype;
mod non_comparable_map_key;
mod prelude_shadowing;
mod pub_type_not_exportable;
mod receivers;
mod repeated_if_condition;
mod shift_count;
mod stringer_signature_mismatch;
mod type_argument_constraints;
mod unchanging_loop_condition;
mod unconstrained_type_param;

use super::pattern_analysis;
use diagnostics::{LisetteDiagnostic, LocalSink};
use syntax::program::{File, Package};

use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use crate::settle::freeze::FrozenFacts;

use super::{LintMode, sorted_source_files};
use crate::model::map_above_threshold;

pub(crate) fn run_all(
    store: &Store,
    facts: &FrozenFacts,
    lint_mode: LintMode,
) -> (Vec<LisetteDiagnostic>, Vec<LisetteDiagnostic>) {
    let sink = LocalSink::new();

    let mut package_ids: Vec<&str> = store.packages().keys().map(String::as_str).collect();
    package_ids.sort_unstable();
    for package_id in &package_ids {
        json_method_override::run_package(package_id, store, &sink);
    }
    instantiation_cycle::run(store, &sink);

    let pattern_error_spans = facts.pattern_error_spans();
    let files = sorted_source_files(store);
    let file_sinks: Vec<_> = map_above_threshold(files.len(), &files, |(package, file)| {
        let local_sink = LocalSink::new();
        let local_pattern_lint_sink = LocalSink::new();
        let mut pattern_ctx = pattern_analysis::PatternAnalysisContext::new(
            store,
            pattern_error_spans,
            facts.pattern_positions(),
            &local_sink,
            match lint_mode {
                LintMode::Skip => None,
                LintMode::Run => Some(&local_pattern_lint_sink),
            },
        );

        run_file_checks(package, file, store, facts, &mut pattern_ctx);
        drop(pattern_ctx);
        (local_sink, local_pattern_lint_sink)
    });

    let mut diagnostics = sink.into_diagnostics();
    let mut pattern_lints = Vec::new();
    for (file_sink, pattern_lint_sink) in file_sinks {
        diagnostics.extend(file_sink.into_diagnostics());
        pattern_lints.extend(pattern_lint_sink.into_diagnostics());
    }
    (diagnostics, pattern_lints)
}

fn run_file_checks(
    package: &Package,
    file: &File,
    store: &Store,
    facts: &FrozenFacts,
    pattern_ctx: &mut pattern_analysis::PatternAnalysisContext,
) {
    let sink = pattern_ctx.sink();
    let mut state = FileVisitState::new(store, facts, package, file, sink);
    ast_visit::run(&file.items, &mut state);

    prelude_shadowing::run(&file.items, store, sink);
    type_argument_constraints::run(&file.items, store, sink);
    native_value_usage::run(&file.items, &package.id, store, sink);
    json_non_serializable_field::run(&file.items, sink);
    empty_select_default::run(&file.items, sink);

    for expression in &file.items {
        pattern_analysis::check(expression, pattern_ctx);
    }
}
