use rustc_hash::FxHashSet;

use super::normalized_pattern::NormalizedPattern::{Literal, UnevaluatedConst, Wildcard};
use super::normalized_pattern::{
    Constructor, NormalizedPattern, Row, TagId, TypeName, Union, UnionTable,
};
use super::pattern_matrix::{
    HeadIndex, ScrutineeSignature, get_scrutinee_signature, is_complete, specialize_by_constructor,
    specialize_by_literal, specialize_by_unevaluated_const, specialize_by_wildcard,
};

enum FirstColumnCase<'u> {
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

pub(super) fn missing_patterns(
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

fn classify_first_column<'u>(rows: &[Row], unions: &'u UnionTable) -> FirstColumnCase<'u> {
    let columns = column_count(rows);

    if columns == 0 {
        return FirstColumnCase::NoColumnsLeft {
            has_rows: !rows.is_empty(),
        };
    }

    if rows.is_empty() {
        return FirstColumnCase::NoRows {
            column_count: columns,
        };
    }

    match get_scrutinee_signature(rows, unions) {
        None | Some(ScrutineeSignature::WildcardsOrLiterals) => {
            FirstColumnCase::OnlyWildcardsOrLiterals
        }
        Some(ScrutineeSignature::Constructors {
            type_name,
            union,
            seen_tags,
        }) => {
            if seen_tags.len() < union.len() {
                return FirstColumnCase::IncompleteConstructors {
                    type_name,
                    union,
                    seen_tags,
                };
            }

            FirstColumnCase::AllConstructors { type_name, union }
        }
    }
}

fn find_witnesses(rows: &[Row], unions: &UnionTable) -> Vec<Row> {
    match classify_first_column(rows, unions) {
        FirstColumnCase::NoColumnsLeft { has_rows } => {
            if has_rows {
                vec![]
            } else {
                vec![vec![]]
            }
        }

        FirstColumnCase::NoRows { column_count } => {
            vec![vec![Wildcard; column_count]]
        }

        FirstColumnCase::OnlyWildcardsOrLiterals => {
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

        FirstColumnCase::IncompleteConstructors {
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

        FirstColumnCase::AllConstructors { type_name, union } => {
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

pub(super) fn is_useful(
    rows: &[Row],
    index: Option<&HeadIndex>,
    row: &Row,
    unions: &UnionTable,
) -> bool {
    if row.is_empty() {
        return rows.is_empty();
    }

    if rows.is_empty() {
        return true;
    }

    match &row[0] {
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
            let mut specialized_row = args.clone();
            specialized_row.extend_from_slice(&row[1..]);
            is_useful(&specialized_rows, None, &specialized_row, unions)
        }

        Wildcard => {
            if !is_complete(rows, unions) {
                let specialized_rows = specialize_by_wildcard(rows);
                let specialized_row = row[1..].to_vec();
                is_useful(&specialized_rows, None, &specialized_row, unions)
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
                    let mut specialized_row = vec![Wildcard; *arity];
                    specialized_row.extend_from_slice(&row[1..]);

                    if is_useful(&specialized_rows, None, &specialized_row, unions) {
                        return true;
                    }
                }
                false
            }
        }

        Literal(literal) => {
            let specialized_rows = specialize_by_literal(rows, literal);
            let specialized_row = row[1..].to_vec();
            is_useful(&specialized_rows, None, &specialized_row, unions)
        }

        UnevaluatedConst(qualified_name) => {
            let specialized_rows = specialize_by_unevaluated_const(rows, qualified_name);
            let specialized_row = row[1..].to_vec();
            is_useful(&specialized_rows, None, &specialized_row, unions)
        }
    }
}
