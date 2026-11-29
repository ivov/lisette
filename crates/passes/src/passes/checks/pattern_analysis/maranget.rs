use rustc_hash::FxHashSet;

use super::NormalizedPattern::{Literal, OpaqueConst, Wildcard};
use super::pattern_matrix::{
    HeadIndex, ScrutineeSignature, get_scrutinee_signature, is_complete, specialize_by_constructor,
    specialize_by_literal, specialize_by_opaque_const, specialize_by_wildcard,
};
use super::types::*;

enum AlgorithmCase<'u> {
    NoColumnsLeft {
        has_rows: bool,
    },
    NoRows {
        column_count: usize,
    },
    OnlyWildcardsOrLiterals,
    IncompleteConstructors {
        type_name: TypeName,
        union: &'u Union,
        seen_tags: FxHashSet<TagId>,
    },
    AllConstructors {
        type_name: TypeName,
        union: &'u Union,
    },
}

pub fn check_exhaustiveness(
    rows: &[Row],
    unions: &UnionTable,
) -> Result<(), Vec<NormalizedPattern>> {
    let witnesses = find_witnesses(rows, unions);

    if witnesses.is_empty() {
        return Ok(());
    }

    let heads: Vec<NormalizedPattern> = witnesses
        .into_iter()
        .map(|w| w.into_iter().next().unwrap_or(Wildcard))
        .collect();

    Err(heads)
}

fn column_count(rows: &[Row]) -> usize {
    rows.first().map(|r| r.len()).unwrap_or(0)
}

fn pad_columns(mut witness: Row, width: usize) -> Row {
    if witness.len() < width {
        witness.resize(width, Wildcard);
    }
    witness
}

fn classify_case<'u>(rows: &[Row], unions: &'u UnionTable) -> AlgorithmCase<'u> {
    let columns = column_count(rows);

    if columns == 0 {
        return AlgorithmCase::NoColumnsLeft {
            has_rows: !rows.is_empty(),
        };
    }

    if rows.is_empty() {
        return AlgorithmCase::NoRows {
            column_count: columns,
        };
    }

    match get_scrutinee_signature(rows, unions) {
        None | Some(ScrutineeSignature::WildcardsOrLiterals) => {
            AlgorithmCase::OnlyWildcardsOrLiterals
        }
        Some(ScrutineeSignature::Constructors {
            type_name,
            union,
            seen_tags,
        }) => {
            if seen_tags.len() < union.len() {
                return AlgorithmCase::IncompleteConstructors {
                    type_name,
                    union,
                    seen_tags,
                };
            }

            AlgorithmCase::AllConstructors { type_name, union }
        }
    }
}

fn find_witnesses(rows: &[Row], unions: &UnionTable) -> Vec<Row> {
    match classify_case(rows, unions) {
        AlgorithmCase::NoColumnsLeft { has_rows } => {
            if has_rows {
                vec![]
            } else {
                vec![vec![]]
            }
        }

        AlgorithmCase::NoRows { column_count } => {
            vec![vec![Wildcard; column_count]]
        }

        AlgorithmCase::OnlyWildcardsOrLiterals => {
            let remaining = column_count(rows).saturating_sub(1);
            let specialized = specialize_by_wildcard(rows);
            find_witnesses(&specialized, unions)
                .into_iter()
                .map(|witness| {
                    let mut witness = pad_columns(witness, remaining);
                    witness.insert(0, Wildcard);
                    witness
                })
                .collect()
        }

        AlgorithmCase::IncompleteConstructors {
            type_name,
            union,
            seen_tags,
        } => {
            let remaining = column_count(rows).saturating_sub(1);
            let specialized = specialize_by_wildcard(rows);
            let rest: Vec<Row> = find_witnesses(&specialized, unions)
                .into_iter()
                .map(|witness| pad_columns(witness, remaining))
                .collect();

            if rest.is_empty() {
                return vec![];
            }

            let (missing, present): (Vec<_>, Vec<_>) = union
                .iter()
                .partition(|constructor| !seen_tags.contains(&constructor.tag_id));

            let mut result = Vec::new();
            for Constructor { arity, tag_id } in missing {
                let pattern = NormalizedPattern::Constructor {
                    type_name: type_name.clone(),
                    tag: tag_id.clone(),
                    args: vec![Wildcard; *arity],
                };
                for witness in &rest {
                    let mut new_witness = vec![pattern.clone()];
                    new_witness.extend(witness.iter().cloned());
                    result.push(new_witness);
                }
            }
            result.extend(witnesses_under_constructors(
                rows, unions, &type_name, present,
            ));
            result
        }

        AlgorithmCase::AllConstructors { type_name, union } => {
            witnesses_under_constructors(rows, unions, &type_name, union)
        }
    }
}

fn witnesses_under_constructors<'a>(
    rows: &[Row],
    unions: &UnionTable,
    type_name: &TypeName,
    constructors: impl IntoIterator<Item = &'a Constructor>,
) -> Vec<Row> {
    let index = HeadIndex::new(rows);
    constructors
        .into_iter()
        .flat_map(|Constructor { arity, tag_id }| {
            let specialized = index.specialize_by_constructor(rows, tag_id, *arity);
            find_witnesses(&specialized, unions)
                .into_iter()
                .map(|witness| {
                    let (args, rest) = witness.split_at(witness.len().min(*arity));
                    let constructor = NormalizedPattern::Constructor {
                        type_name: type_name.clone(),
                        tag: tag_id.clone(),
                        args: args.to_vec(),
                    };
                    let mut result = vec![constructor];
                    result.extend(rest.iter().cloned());
                    result
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn is_useful(
    rows: &[Row],
    index: Option<&HeadIndex>,
    pattern: &Row,
    unions: &UnionTable,
) -> bool {
    if pattern.is_empty() {
        return rows.is_empty();
    }

    if rows.is_empty() {
        return true;
    }

    match &pattern[0] {
        NormalizedPattern::Constructor {
            type_name,
            tag,
            args,
        } => {
            if let Some(union) = unions.get(type_name)
                && !union.contains_tag(tag)
            {
                return false;
            }

            let specialized_rows = match index {
                Some(index) => index.specialize_by_constructor(rows, tag, args.len()),
                None => specialize_by_constructor(rows, tag, args.len()),
            };
            let mut specialized_pattern = args.clone();
            specialized_pattern.extend_from_slice(&pattern[1..]);
            is_useful(&specialized_rows, None, &specialized_pattern, unions)
        }

        Wildcard => {
            if !is_complete(rows, unions) {
                let specialized_rows = specialize_by_wildcard(rows);
                let specialized_pattern = pattern[1..].to_vec();
                is_useful(&specialized_rows, None, &specialized_pattern, unions)
            } else {
                let Some(ScrutineeSignature::Constructors { union, .. }) =
                    get_scrutinee_signature(rows, unions)
                else {
                    return false;
                };

                let built_index;
                let index = match index {
                    Some(index) => index,
                    None => {
                        built_index = HeadIndex::new(rows);
                        &built_index
                    }
                };
                for Constructor { arity, tag_id, .. } in union {
                    let specialized_rows = index.specialize_by_constructor(rows, tag_id, *arity);
                    let mut specialized_pattern = vec![Wildcard; *arity];
                    specialized_pattern.extend_from_slice(&pattern[1..]);

                    if is_useful(&specialized_rows, None, &specialized_pattern, unions) {
                        return true;
                    }
                }
                false
            }
        }

        Literal(literal) => {
            let specialized_rows = specialize_by_literal(rows, literal);
            let specialized_pattern = pattern[1..].to_vec();
            is_useful(&specialized_rows, None, &specialized_pattern, unions)
        }

        OpaqueConst(key) => {
            let specialized_rows = specialize_by_opaque_const(rows, key);
            let specialized_pattern = pattern[1..].to_vec();
            is_useful(&specialized_rows, None, &specialized_pattern, unions)
        }
    }
}
