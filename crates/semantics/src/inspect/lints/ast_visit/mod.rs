mod attributes;
mod checks;
mod deprecated;
mod superseded_api;

use std::sync::Arc;

use crate::inspect::walk::{
    FileVisitState, FunctionRole, PatternRole, apply_expression_checks, apply_pattern_checks,
    walk_ast_with_exit,
};
use crate::model::facts::UsageFacts;
use crate::model::map_above_threshold;
use crate::model::store::Store;
use crate::settle::freeze::FrozenFacts;
use diagnostics::{LisetteDiagnostic, LocalSink};
use rustc_hash::FxHashMap;
use syntax::ast::{Expression, Pattern, Span};
use syntax::program::{Package, is_internal_package_id};

#[expect(clippy::too_many_lines)]
fn run_expression_checks(
    expression: &Expression,
    state: &mut FileVisitState<'_>,
    role: FunctionRole<'_>,
) {
    state.insert_local_constant(expression);
    apply_expression_checks!(
        expression,
        state,
        (checks::double_negation::check, &[Unary]),
        (checks::self_comparison::check, &[Binary]),
        (checks::float_comparison::check, &[Binary]),
        (checks::float_equality_without_abs::check, &[Binary]),
        (checks::redundant_comparison::check, &[Binary]),
        (checks::double_comparison::check, &[Binary]),
        (checks::bad_bit_mask::check, &[Binary]),
        (checks::ineffective_bit_mask::check, &[Binary]),
        (checks::equal_operands::check, &[Binary]),
        (checks::unsigned_comparison::check, &[Binary]),
        (checks::type_limit_comparison::check, &[Binary]),
        (checks::non_negative_comparison::check, &[Binary]),
        (checks::goos_goarch_comparison::check, &[Binary]),
        (checks::redundant_operation::check, &[Binary]),
        (checks::integer_division_to_zero::check, &[Binary]),
        (checks::self_assignment::check, &[Assignment]),
        (checks::manual_compound_assignment::check, &[Assignment]),
        (
            checks::misrefactored_compound_assignment::check,
            &[Assignment]
        ),
        (checks::multiply_by_minus_one::check, &[Binary]),
        (checks::manual_bytes_equal::check, &[Binary]),
        (checks::manual_rotate::check, &[Binary]),
        (checks::manual_replace_all::check, &[Call]),
        (checks::replace_count_zero::check, &[Call]),
        (checks::unnecessary_splitn::check, &[Call]),
        (checks::redundant_sprintf::check, &[Call]),
        (checks::manual_equal_fold::check, &[Binary]),
        (checks::manual_find::check, &[Call]),
        (checks::manual_contains::check, &[Call]),
        (checks::unnecessary_first_then_check::check, &[Call]),
        (checks::unnecessary_min_or_max::check, &[Call]),
        (checks::manual_is_empty::check, &[Binary]),
        (checks::bool_literal_comparison::check, &[Binary]),
        (checks::identical_if_branches::check, &[If]),
        (checks::collapsible_if::check, &[If]),
        (checks::collapsible_else_if::check, &[If]),
        (checks::unnecessary_bool_assignment::check, &[If]),
        (checks::collapsible_match::check, &[Match, IfLet]),
        (checks::identical_match_arms::check, &[Match]),
        (checks::duplicate_match_arms::check, &[Match]),
        (checks::redundant_guards::check, &[Match]),
        (checks::loop_runs_once::check, &[Loop, While, WhileLet, For]),
        (checks::unit_go_callback_result::check, &[Lambda, Call]),
        (
            checks::unnecessary_continue::check,
            &[Loop, While, WhileLet, For]
        ),
        (checks::regexp_in_loop::check, &[Loop, While, WhileLet, For]),
        (checks::single_element_loop::check, &[For]),
        (checks::eager_split_in_loop::check, &[For]),
        (checks::while_let_loop::check, &[Loop]),
        (checks::empty_match_arm::check, &[Match]),
        (
            checks::excess_parens_on_condition::check,
            &[If, IfLet, While, Match]
        ),
        (checks::match_on_literal::check, &[Match]),
        (checks::match_on_bool::check, &[Match]),
        (checks::match_single_binding::check, &[Match]),
        (checks::negated_equality::check, &[Unary]),
        (checks::let_and_return::check, &[Block]),
        (
            checks::almost_swapped::check,
            &[Block, TryBlock, RecoverBlock]
        ),
        (
            checks::redundant_trim_guard::check,
            &[Block, TryBlock, RecoverBlock]
        ),
        (checks::append_to_zero_filled::check, &[Block, Call]),
        (
            checks::manual_extend::check,
            &[Block, TryBlock, RecoverBlock]
        ),
        (checks::unnecessary_bool::check, &[If]),
        (checks::manual_min_max::check, &[If]),
        (checks::unnecessary_range_loop::check, &[For]),
        (checks::unnecessary_return::check, &[Function]),
        (checks::match_as_if_let::check, &[Match]),
        (checks::single_arm_select::check, &[Select]),
        (checks::task_argument_call::check, &[Task]),
        (checks::redundant_slice_bounds::check, &[IndexedAccess]),
        (checks::redundant_pattern_matching::check, &[Match]),
        (checks::equatable_if_let::check, &[IfLet]),
        (checks::unreachable_partial_err::check, &[IfLet]),
        (checks::manual_map::check, &[Match]),
        (checks::manual_map_or::check, &[Match]),
        (checks::manual_filter::check, &[Match]),
        (checks::manual_ok_or::check, &[Match]),
        (checks::manual_ok_err::check, &[Match]),
        (checks::unnecessary_match::check, &[Match]),
        (checks::manual_time_since::check, &[Call]),
        (checks::manual_time_until::check, &[Call]),
        (checks::map_unwrap_or::check, &[Call]),
        (checks::and_then_instead_of_map::check, &[Call]),
        (checks::map_flatten::check, &[Call]),
        (checks::map_identity::check, &[Call]),
        (checks::unnecessary_map_on_constructor::check, &[Call]),
        (checks::map_or_none::check, &[Call]),
        (checks::or_fn_call::check, &[Call]),
        (checks::unnecessary_lazy_evaluations::check, &[Call]),
        (checks::manual_option_zip::check, &[Call]),
        (
            checks::unnecessary_question_mark::check,
            &[Function, Return]
        ),
        (checks::manual_unwrap_or::check, &[Match]),
        (checks::uninterpolated_fstring::check, &[Literal]),
        (checks::nested_fstring::check, &[Literal]),
        (checks::redundant_fstring_conversion::check, &[Literal]),
        (checks::unnecessary_raw_string::check_expression, &[Literal]),
        (checks::invisible_in_string::check_expression, &[Literal]),
        (checks::verbose_failure_propagation::check, &[Match, IfLet]),
        (checks::duplicate_arguments::check, &[Call]),
        (checks::printf_verb_mismatch::check, &[Call]),
        (checks::trim_charset_misuse::check, &[Call]),
        (attributes::check_struct, &[Struct]),
        (checks::ineffective_omitempty::check, &[Struct]),
        (
            attributes::check_function_and_type_alias,
            &[Function, TypeAlias]
        ),
        (attributes::check_enum, &[Enum]),
        (checks::duplicate_logical_operand::check, &[Binary]),
        (checks::negated_logical_operand::check, &[Binary]),
    );
    if matches!(
        expression,
        Expression::Struct { .. }
            | Expression::Enum { .. }
            | Expression::TypeAlias { .. }
            | Expression::Interface { .. }
            | Expression::Function { .. }
            | Expression::ImplBlock { .. }
    ) {
        checks::naming::check_expression(expression, state, role);
    }
    apply_expression_checks!(
        expression,
        state,
        (checks::enum_variant_names::check, &[Enum]),
        (checks::self_named_constructors::check, &[ImplBlock]),
        (checks::replaceable_with_autofill::check, &[StructCall]),
        (checks::redundant_field_names::check, &[StructCall]),
        (checks::unnecessary_update::check, &[StructCall]),
        (checks::lost_query_mutation::check, &[Call]),
        (checks::json_skipped_field::check, &[Call]),
        (checks::lost_cancel::check, &[Let]),
        (checks::redundant_rebinding::check, &[Let]),
        (checks::discarded_unit_binding::check, &[Let]),
        (checks::redundant_closure::check, &[Lambda]),
        (checks::redundant_closure_call::check, &[Call]),
        (checks::redundant_else::check, &[Block]),
        (checks::out_of_domain_value::check, &[Literal, Unary, Call]),
        (checks::infallible_assertion::check, &[Function, Lambda]),
    );
}

struct LintVisitState<'a> {
    node: FileVisitState<'a>,
    enclosing_function_contents: Vec<checks::function_lints::FunctionBodyContents>,
}

fn enter_expression<'ast>(
    expression: &'ast Expression,
    role: FunctionRole<'ast>,
    state: &mut LintVisitState<'_>,
) {
    if matches!(
        expression,
        Expression::Function { .. } | Expression::Lambda { .. }
    ) {
        state
            .enclosing_function_contents
            .push(checks::function_lints::FunctionBodyContents::new(
                expression,
                &state.node,
                role,
            ));
    } else if let Some(features) = state.enclosing_function_contents.last_mut() {
        features.observe(expression);
    }
    run_expression_checks(expression, &mut state.node, role);
}

fn exit_expression<'ast>(
    expression: &'ast Expression,
    role: FunctionRole<'ast>,
    state: &mut LintVisitState<'_>,
) {
    if matches!(
        expression,
        Expression::Function { .. } | Expression::Lambda { .. }
    ) {
        debug_assert!(
            !state.enclosing_function_contents.is_empty(),
            "function feature stack must match the AST walk"
        );
        let Some(features) = state.enclosing_function_contents.pop() else {
            return;
        };
        checks::function_lints::check(expression, &state.node, role, features);
    }
}

fn visit_pattern(pattern: &Pattern, role: PatternRole, state: &mut LintVisitState<'_>) {
    run_pattern_checks(pattern, &mut state.node, role);
}

fn run_pattern_checks(pattern: &Pattern, state: &mut FileVisitState<'_>, role: PatternRole) {
    apply_pattern_checks!(
        pattern,
        state,
        (checks::rest_only_pattern::check, &[Slice, Or],),
        (checks::unnecessary_raw_string::check_pattern, &[Literal],),
        (checks::invisible_in_string::check_pattern, &[Literal]),
    );
    if role != PatternRole::GuardedArm {
        checks::wildcard_in_or_patterns::check(pattern, state);
    }
    if matches!(
        pattern,
        Pattern::Identifier { .. } | Pattern::AsBinding { .. } | Pattern::Slice { .. }
    ) {
        checks::naming::check_pattern(pattern, state, role);
    }
}

struct ApiUsageIndexes<'a> {
    deprecated: FxHashMap<Span, String>,
    superseded: FxHashMap<Span, String>,
    usages: &'a UsageFacts,
}

impl ApiUsageIndexes<'_> {
    fn check_api_usages_in_file(&self, file_id: u32, sink: &LocalSink) {
        if !self.deprecated.is_empty() {
            deprecated::check(self.usages.in_file(file_id), &self.deprecated, sink);
        }
        if !self.superseded.is_empty() {
            superseded_api::check(self.usages.in_file(file_id), &self.superseded, sink);
        }
    }
}

pub(crate) fn run(store: &Store, facts: &FrozenFacts) -> Vec<LisetteDiagnostic> {
    let deprecated = deprecated::deprecation_messages_by_span(store);
    let superseded = superseded_api::successors_by_span(store);
    let api_indexes = ApiUsageIndexes {
        deprecated,
        superseded,
        usages: facts.usages(),
    };

    let mut packages: Vec<&Package> = store
        .packages()
        .values()
        .map(Arc::as_ref)
        .filter(|m| !is_internal_package_id(&m.id))
        .collect();
    packages.sort_unstable_by(|a, b| a.id.cmp(&b.id));

    map_above_threshold::<_, _, _, Vec<_>>(packages.len(), &packages, |package| {
        let sink = LocalSink::new();
        run_package(package, store, facts, &sink, &api_indexes);
        sink
    })
    .into_iter()
    .flat_map(LocalSink::into_diagnostics)
    .collect()
}

fn run_package(
    package: &Package,
    store: &Store,
    facts: &FrozenFacts,
    sink: &LocalSink,
    api_indexes: &ApiUsageIndexes<'_>,
) {
    for (file_id, file) in package.source_file_entries() {
        let file_sink = LocalSink::new();
        let mut state = LintVisitState {
            node: FileVisitState::new(store, facts, package, file, &file_sink),
            enclosing_function_contents: Vec::new(),
        };
        walk_ast_with_exit(
            &file.items,
            &mut state,
            &mut enter_expression,
            &mut visit_pattern,
            &mut exit_expression,
        );

        api_indexes.check_api_usages_in_file(*file_id, &file_sink);

        let produced = file_sink.into_diagnostics();
        if produced.is_empty() {
            continue;
        }
        let allows = super::suppression::collect_function_allows(&file.items);
        sink.extend(super::suppression::filter_allowed(produced, &allows));
    }
}
