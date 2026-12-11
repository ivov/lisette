use diagnostics::LocalSink;
use syntax::ast::Expression;
use syntax::program::UnusedImports;
use syntax::program::{File, Package};

use crate::model::store::Store;
use crate::settle::freeze::FrozenFacts;

mod comparison;
mod equivalence;
mod errors;
mod lints;
mod pattern_analysis;
mod walk;

pub(crate) use lints::package_level::is_unused_item_lint;

use rustc_hash::FxHashSet;
use std::sync::Arc;
use syntax::package_id::{is_go_import, is_internal_package_id};
use syntax::types::Symbol;

pub fn exposed_private_types(store: &Store) -> FxHashSet<Symbol> {
    store
        .packages()
        .values()
        .filter(|package| !is_go_import(&package.id) && !is_internal_package_id(&package.id))
        .flat_map(|package| lints::package_level::exposed_private_types(package, store))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LintMode {
    Skip,
    Run,
}

fn sorted_source_files(store: &Store) -> Vec<(&Package, &File)> {
    let mut work: Vec<_> = store
        .packages()
        .values()
        .map(Arc::as_ref)
        .flat_map(|package| package.source_files().map(move |file| (package, file)))
        .collect();
    work.sort_unstable_by(|left, right| {
        left.0
            .id
            .cmp(&right.0.id)
            .then_with(|| left.1.name.cmp(&right.1.name))
            .then_with(|| left.1.id.cmp(&right.1.id))
    });
    work
}

fn is_trivial_expression(expression: &Expression) -> bool {
    match expression {
        Expression::Unit { .. } => true,
        Expression::Block { items, .. } => {
            items.is_empty() || (items.len() == 1 && matches!(items[0], Expression::Unit { .. }))
        }
        Expression::Tuple { elements, .. } => elements.is_empty(),
        _ => false,
    }
}

pub fn run_inspection(
    store: &Store,
    facts: &FrozenFacts,
    sink: &LocalSink,
    lint_mode: LintMode,
) -> UnusedImports {
    let ((error_diagnostics, pattern_lints), lint_outputs) = rayon::join(
        || errors::run_all(store, facts, lint_mode),
        || match lint_mode {
            LintMode::Skip => None,
            LintMode::Run => {
                let (unused_diagnostics, (ast_visit_diagnostics, package_level_output)) =
                    rayon::join(
                        || lints::unused::run_all(store, facts.selections()),
                        || {
                            rayon::join(
                                || lints::ast_visit::run(store, facts),
                                || lints::package_level::run(store, facts),
                            )
                        },
                    );
                Some((
                    unused_diagnostics,
                    ast_visit_diagnostics,
                    package_level_output,
                ))
            }
        },
    );

    sink.extend(error_diagnostics);
    if let Some((unused_diagnostics, ast_visit_diagnostics, package_level_output)) = lint_outputs {
        lints::from_facts::run(store, facts, pattern_lints, unused_diagnostics, sink);
        let (package_level_diagnostics, unused) = package_level_output;
        sink.extend(ast_visit_diagnostics);
        sink.extend(package_level_diagnostics);
        unused
    } else {
        UnusedImports::default()
    }
}
