use syntax::ast::{Expression, Pattern};

use crate::inspect::walk::{
    FileVisitState, FunctionRole, PatternRole, apply_expression_checks, walk_ast_with_checks,
};

use super::{
    always_true_disjunction, complex_sub_expression, constant_not_screaming_snake_case,
    constant_overflow, convert_nan_to_int, decimal_file_mode, division_by_zero,
    duplicate_binding_in_pattern, duplicate_map_keys, empty_infinite_loop, empty_range,
    enum_variant_constructor_value, impossible_comparison, index_out_of_bounds,
    irrefutable_patterns, map_field_chain_assignment, min_max, nan_comparison, newtype,
    non_comparable_map_key, pub_type_not_exportable, receivers, repeated_if_condition, shift_count,
    stringer_signature_mismatch, unchanging_loop_condition,
};

fn run_expression_checks(
    expression: &Expression,
    state: &mut FileVisitState<'_>,
    _role: FunctionRole<'_>,
) {
    state.insert_local_constant(expression);
    apply_expression_checks!(
        expression,
        state,
        (nan_comparison::check, &[Binary]),
        (min_max::check, &[Call]),
        (convert_nan_to_int::check, &[Cast]),
        (
            constant_overflow::check,
            &[
                Binary, Unary, Identifier, DotAccess, Literal, Cast, Call, Paren
            ]
        ),
        (division_by_zero::check, &[Binary, Assignment]),
        (impossible_comparison::check, &[Binary]),
        (always_true_disjunction::check, &[Binary]),
        (empty_range::check, &[Range]),
        (empty_infinite_loop::check, &[Loop]),
        (shift_count::check, &[Binary, Assignment]),
        (repeated_if_condition::check, &[If]),
        (index_out_of_bounds::check, &[IndexedAccess, Call]),
        (decimal_file_mode::check, &[Literal]),
        (
            duplicate_binding_in_pattern::check,
            &[Let, For, IfLet, WhileLet, Match, Select, Function, Lambda],
        ),
        (
            irrefutable_patterns::check,
            &[Let, For, Function, Lambda, Select],
        ),
        (receivers::check, &[ImplBlock]),
        (stringer_signature_mismatch::check, &[ImplBlock]),
        (
            pub_type_not_exportable::check,
            &[Struct, Enum, TypeAlias, Interface],
        ),
        (
            complex_sub_expression::check,
            &[
                Call,
                StructCall,
                Binary,
                Unary,
                Reference,
                Cast,
                If,
                While,
                IndexedAccess,
                Range,
                Literal,
            ],
        ),
        (non_comparable_map_key::check, &[Let, TypeAlias, Call]),
        (duplicate_map_keys::check, &[Call]),
        (newtype::check, &[Assignment, Reference]),
        (map_field_chain_assignment::check, &[Assignment]),
        (
            enum_variant_constructor_value::check,
            &[Identifier, DotAccess]
        ),
        (unchanging_loop_condition::check, &[While]),
        (constant_not_screaming_snake_case::check, &[Const]),
    );
}

fn ignore_patterns(_: &Pattern, _: &mut FileVisitState<'_>, _: PatternRole) {}

pub(crate) fn run<'a>(items: &'a [Expression], state: &mut FileVisitState<'a>) {
    walk_ast_with_checks(items, state, run_expression_checks, ignore_patterns);
}
