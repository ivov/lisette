use crate::inspect::lints::span_edit::match_arm_deletion;
use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use diagnostics::{Edit, Fix};
use syntax::ast::{
    ConstructorPatternResolution, Expression, Literal, MatchArm, Pattern, RecordPatternResolution,
    StructFieldPattern, collect_pattern_bindings,
};
use syntax::types::unqualified_name;

use super::helpers::{expressions_equivalent, is_empty_block};

pub(crate) fn check_match_same_arms(expression: &Expression, state: &FileVisitState) {
    let Expression::Match { arms, .. } = expression else {
        return;
    };

    if arms.len() < 3 {
        return;
    }

    let first = &arms[0].expression;
    if arms
        .iter()
        .all(|arm| expressions_equivalent(first, &arm.expression))
    {
        return;
    }

    let mergeable: Vec<bool> = arms
        .iter()
        .map(|arm| is_mergeable(arm, state.store))
        .collect();

    for (index, later) in arms.iter().enumerate().skip(1) {
        if !mergeable[index] {
            continue;
        }
        let later_pattern = &later.pattern;
        let earlier = arms[..index]
            .iter()
            .enumerate()
            .find_map(|(earlier_index, earlier)| {
                let safe = mergeable[earlier_index]
                    && expressions_equivalent(&earlier.expression, &later.expression)
                    && disjoint_from_later(earlier, later_pattern)
                    && arms[earlier_index + 1..index]
                        .iter()
                        .all(|between| disjoint_from_later(between, later_pattern));
                safe.then_some(earlier)
            });
        let Some(earlier) = earlier else {
            continue;
        };
        let earlier_span = earlier.pattern.get_span();
        let later_span = later.pattern.get_span();
        let (Some(earlier_text), Some(later_text)) = (
            state
                .source()
                .get(earlier_span.byte_offset as usize..earlier_span.end() as usize),
            state
                .source()
                .get(later_span.byte_offset as usize..later_span.end() as usize),
        ) else {
            continue;
        };

        let merged = format!("{earlier_text} | {later_text}");
        let arm_span = later_span.merge(later.expression.get_span());
        let deletion = match_arm_deletion(state.source(), arm_span);
        state.sink.push(
            diagnostics::lint::match_same_arms(&later_span, earlier_text).with_fix(Fix::multi(
                format!("Merge into `{merged}`"),
                Edit::replacement(earlier_span, merged),
                vec![Edit::deletion(deletion)],
            )),
        );
    }
}

fn is_mergeable(arm: &MatchArm, store: &Store) -> bool {
    !arm.has_guard()
        && !is_empty_block(&arm.expression)
        && collect_pattern_bindings(&arm.pattern).is_empty()
        && is_singleton_pattern(&arm.pattern, store)
}

fn disjoint_from_later(arm: &MatchArm, later_pattern: &Pattern) -> bool {
    patterns_provably_disjoint(&arm.pattern, later_pattern)
}

fn is_singleton_pattern(pattern: &Pattern, store: &Store) -> bool {
    match pattern {
        Pattern::Literal { .. } => true,
        Pattern::EnumVariant {
            resolution:
                ConstructorPatternResolution::Const { .. }
                | ConstructorPatternResolution::ConstValue { .. },
            ..
        } => true,
        Pattern::EnumVariant {
            fields, resolution, ..
        } => constructor_arity(resolution, store).is_some_and(|arity| {
            fields.len() == arity
                && fields
                    .iter()
                    .all(|field| is_singleton_pattern(field, store))
        }),
        Pattern::Struct {
            fields, resolution, ..
        } => record_arity(resolution, store).is_some_and(|arity| {
            fields.len() == arity
                && fields
                    .iter()
                    .all(|field| is_singleton_pattern(&field.value, store))
        }),
        Pattern::Tuple { elements, .. } => elements
            .iter()
            .all(|element| is_singleton_pattern(element, store)),
        Pattern::AsBinding { pattern, .. } => is_singleton_pattern(pattern, store),
        Pattern::Unit { .. }
        | Pattern::Identifier { .. }
        | Pattern::WildCard { .. }
        | Pattern::Slice { .. }
        | Pattern::Or { .. } => false,
    }
}

fn constructor_arity(resolution: &ConstructorPatternResolution, store: &Store) -> Option<usize> {
    let ConstructorPatternResolution::EnumVariant {
        enum_name,
        variant_name,
    } = resolution
    else {
        return None;
    };
    match store.fields_of(enum_name) {
        Some(fields) => Some(fields.len()),
        None => variant_arity(store, enum_name, variant_name),
    }
}

fn record_arity(resolution: &RecordPatternResolution, store: &Store) -> Option<usize> {
    match resolution {
        RecordPatternResolution::Struct { struct_name } => {
            store.fields_of(struct_name).map(<[_]>::len)
        }
        RecordPatternResolution::EnumVariant {
            enum_name,
            variant_name,
        } => variant_arity(store, enum_name, variant_name),
        RecordPatternResolution::Unresolved => None,
    }
}

fn variant_arity(store: &Store, enum_name: &str, variant_name: &str) -> Option<usize> {
    let variant = store
        .variants_of(enum_name)?
        .by_name(unqualified_name(variant_name))?;
    Some(variant.fields.len())
}

fn patterns_provably_disjoint(left: &Pattern, right: &Pattern) -> bool {
    match (left, right) {
        (Pattern::AsBinding { pattern, .. }, other)
        | (other, Pattern::AsBinding { pattern, .. }) => patterns_provably_disjoint(pattern, other),
        (
            Pattern::Literal {
                literal: left_literal,
                ..
            },
            Pattern::Literal {
                literal: right_literal,
                ..
            },
        ) => literals_provably_distinct(left_literal, right_literal),
        (
            Pattern::EnumVariant {
                resolution:
                    ConstructorPatternResolution::ConstValue {
                        value: left_literal,
                        ..
                    },
                ..
            },
            Pattern::EnumVariant {
                resolution:
                    ConstructorPatternResolution::ConstValue {
                        value: right_literal,
                        ..
                    },
                ..
            },
        ) => literals_provably_distinct(left_literal, right_literal),
        (
            Pattern::EnumVariant {
                resolution:
                    ConstructorPatternResolution::ConstValue {
                        value: const_value, ..
                    },
                ..
            },
            Pattern::Literal {
                literal: literal_value,
                ..
            },
        )
        | (
            Pattern::Literal {
                literal: literal_value,
                ..
            },
            Pattern::EnumVariant {
                resolution:
                    ConstructorPatternResolution::ConstValue {
                        value: const_value, ..
                    },
                ..
            },
        ) => literals_provably_distinct(const_value, literal_value),
        (Pattern::EnumVariant { .. }, Pattern::EnumVariant { .. }) => {
            enum_variant_patterns_provably_disjoint(left, right)
        }
        (Pattern::Struct { .. }, Pattern::Struct { .. }) => {
            struct_patterns_provably_disjoint(left, right)
        }
        (
            Pattern::Tuple {
                elements: left_elements,
                ..
            },
            Pattern::Tuple {
                elements: right_elements,
                ..
            },
        ) => {
            left_elements.len() == right_elements.len()
                && left_elements
                    .iter()
                    .zip(right_elements)
                    .any(|(x, y)| patterns_provably_disjoint(x, y))
        }
        _ => false,
    }
}

fn enum_variant_patterns_provably_disjoint(left: &Pattern, right: &Pattern) -> bool {
    let (
        Pattern::EnumVariant {
            fields: left_fields,
            resolution:
                ConstructorPatternResolution::EnumVariant {
                    enum_name: left_enum,
                    variant_name: left_variant,
                    ..
                },
            ..
        },
        Pattern::EnumVariant {
            fields: right_fields,
            resolution:
                ConstructorPatternResolution::EnumVariant {
                    enum_name: right_enum,
                    variant_name: right_variant,
                    ..
                },
            ..
        },
    ) = (left, right)
    else {
        return false;
    };
    left_enum == right_enum
        && (unqualified_name(left_variant) != unqualified_name(right_variant)
            || (left_fields.len() == right_fields.len()
                && left_fields
                    .iter()
                    .zip(right_fields)
                    .any(|(x, y)| patterns_provably_disjoint(x, y))))
}

fn struct_patterns_provably_disjoint(left: &Pattern, right: &Pattern) -> bool {
    match (left, right) {
        (
            Pattern::Struct {
                fields: left_fields,
                resolution:
                    RecordPatternResolution::EnumVariant {
                        enum_name: left_enum,
                        variant_name: left_variant,
                        ..
                    },
                ..
            },
            Pattern::Struct {
                fields: right_fields,
                resolution:
                    RecordPatternResolution::EnumVariant {
                        enum_name: right_enum,
                        variant_name: right_variant,
                        ..
                    },
                ..
            },
        ) => {
            left_enum == right_enum
                && (unqualified_name(left_variant) != unqualified_name(right_variant)
                    || struct_fields_provably_disjoint(left_fields, right_fields))
        }
        (
            Pattern::Struct {
                fields: left_fields,
                resolution: RecordPatternResolution::Struct { .. },
                ..
            },
            Pattern::Struct {
                fields: right_fields,
                resolution: RecordPatternResolution::Struct { .. },
                ..
            },
        ) => struct_fields_provably_disjoint(left_fields, right_fields),
        _ => false,
    }
}

fn struct_fields_provably_disjoint(
    left: &[StructFieldPattern],
    right: &[StructFieldPattern],
) -> bool {
    left.iter().any(|field| {
        right
            .iter()
            .find(|other| other.name == field.name)
            .is_some_and(|other| patterns_provably_disjoint(&field.value, &other.value))
    })
}

fn literals_provably_distinct(left: &Literal, right: &Literal) -> bool {
    match (left, right) {
        (
            Literal::Integer {
                value: left_value, ..
            },
            Literal::Integer {
                value: right_value, ..
            },
        ) => left_value != right_value,
        (Literal::Boolean(left_value), Literal::Boolean(right_value)) => left_value != right_value,
        (
            Literal::String {
                value: left_value, ..
            },
            Literal::String {
                value: right_value, ..
            },
        ) => left_value != right_value,
        (Literal::Char(left_value), Literal::Char(right_value)) => left_value != right_value,
        _ => false,
    }
}
