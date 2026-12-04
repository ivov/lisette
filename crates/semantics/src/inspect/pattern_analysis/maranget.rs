use std::borrow::Cow;
use std::iter;

use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Literal;

use super::escape::{equals_target, runtime_bytes};
use super::normalized_pattern::NormalizedPattern::{Literal as LiteralPattern, Wildcard};
use super::normalized_pattern::{
    Constructor, NormalizedPattern, Row, TagId, TypeName, Union, UnionTable,
};
use super::pattern_matrix::{
    HeadIndex, ScrutineeSignature, get_scrutinee_signature, specialize_by_wildcard,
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

enum WitnessFrame {
    Wildcards {
        count: usize,
        remaining: usize,
    },
    Constructor {
        type_name: TypeName,
        tag_id: TagId,
        arity: usize,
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

fn leading_wildcard_columns<'a>(rows: impl IntoIterator<Item = &'a Row>) -> usize {
    let mut rows = rows.into_iter();
    let Some(first) = rows.next() else {
        return 0;
    };
    let mut count = first.iter().take_while(|p| matches!(p, Wildcard)).count();
    for row in rows {
        if count == 0 {
            break;
        }
        count = row[..count]
            .iter()
            .take_while(|p| matches!(p, Wildcard))
            .count();
    }
    count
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
    let mut rows = Cow::Borrowed(rows);
    let mut frames = Vec::new();
    let witnesses = loop {
        let skipped = leading_wildcard_columns(rows.iter());
        if skipped > 0 {
            let remaining = column_count(&rows) - skipped;
            for row in rows.to_mut() {
                row.drain(..skipped);
            }
            frames.push(WitnessFrame::Wildcards {
                count: skipped,
                remaining,
            });
            continue;
        }
        match classify_first_column(&rows, unions) {
            FirstColumnCase::NoColumnsLeft { has_rows } => {
                break if has_rows { vec![] } else { vec![vec![]] };
            }
            FirstColumnCase::NoRows { column_count } => {
                break vec![vec![Wildcard; column_count]];
            }
            FirstColumnCase::OnlyWildcardsOrLiterals => {
                let remaining = column_count(&rows) - 1;
                rows = Cow::Owned(specialize_by_wildcard(&rows));
                frames.push(WitnessFrame::Wildcards {
                    count: 1,
                    remaining,
                });
            }
            FirstColumnCase::AllConstructors { type_name, union } if union.len() == 1 => {
                let Constructor { arity, tag_id } = &union[0];
                rows = Cow::Owned(
                    HeadIndex::new(&rows).specialize_by_constructor(&rows, tag_id, *arity),
                );
                frames.push(WitnessFrame::Constructor {
                    type_name,
                    tag_id: tag_id.clone(),
                    arity: *arity,
                });
            }
            FirstColumnCase::AllConstructors { type_name, union } => {
                break witnesses_under_constructors(&rows, unions, &type_name, union);
            }
            FirstColumnCase::IncompleteConstructors {
                type_name,
                union,
                seen_tags,
            } => {
                break witnesses_of_incomplete_column(&rows, unions, &type_name, union, &seen_tags);
            }
        }
    };

    witnesses
        .into_iter()
        .map(|witness| {
            frames
                .iter()
                .rev()
                .fold(witness, |witness, frame| frame.wrap(witness))
        })
        .collect()
}

impl WitnessFrame {
    fn wrap(&self, witness: Row) -> Row {
        match self {
            WitnessFrame::Wildcards { count, remaining } => {
                let mut wrapped = vec![Wildcard; *count];
                wrapped.extend(pad_columns(witness, *remaining));
                wrapped
            }
            WitnessFrame::Constructor {
                type_name,
                tag_id,
                arity,
            } => {
                let (args, rest) = witness.split_at(witness.len().min(*arity));
                let mut wrapped = vec![NormalizedPattern::Constructor {
                    type_name: type_name.clone(),
                    tag: tag_id.clone(),
                    args: args.to_vec(),
                }];
                wrapped.extend(rest.iter().cloned());
                wrapped
            }
        }
    }
}

fn witnesses_of_incomplete_column(
    rows: &[Row],
    unions: &UnionTable,
    type_name: &TypeName,
    union: &Union,
    seen_tags: &FxHashSet<TagId>,
) -> Vec<Row> {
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
        rows, unions, type_name, present,
    ));
    result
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
            let frame = WitnessFrame::Constructor {
                type_name: type_name.clone(),
                tag_id: tag_id.clone(),
                arity: *arity,
            };
            find_witnesses(&specialized, unions)
                .into_iter()
                .map(move |witness| frame.wrap(witness))
                .collect::<Vec<_>>()
        })
        .collect()
}

pub(super) fn is_useful(rows: &[Row], row: &Row, unions: &UnionTable) -> bool {
    let mut matrix = rows.to_vec();
    matrix.push(row.clone());
    let guarded = vec![false; matrix.len()];
    useful_rows(&matrix, &guarded, unions)[rows.len()]
}

pub(super) fn useful_rows(rows: &[Row], guarded: &[bool], unions: &UnionTable) -> Vec<bool> {
    let mut useful = vec![false; rows.len()];
    let matrix = rows.iter().cloned().enumerate().collect();
    mark_useful_rows(matrix, guarded, unions, &mut useful);
    useful
}

type Matrix = Vec<(usize, Row)>;

fn mark_useful_rows(matrix: Matrix, guarded: &[bool], unions: &UnionTable, useful: &mut [bool]) {
    let mut pending = vec![matrix];
    while let Some(mut matrix) = pending.pop() {
        let Some((_, first)) = matrix.first() else {
            continue;
        };
        let columns = first.len();
        let skipped = leading_wildcard_columns(matrix.iter().map(|(_, row)| row));
        if skipped == columns {
            for (origin, _) in &matrix {
                useful[*origin] = true;
                if !guarded[*origin] {
                    break;
                }
            }
            continue;
        }
        if skipped > 0 {
            for (_, row) in &mut matrix {
                row.drain(..skipped);
            }
        }
        let (branches, isolated) = split_first_column(&matrix, unions);
        let first_unguarded = matrix
            .iter()
            .position(|(origin, _)| !guarded[*origin])
            .unwrap_or(matrix.len());
        for position in isolated {
            if position <= first_unguarded {
                useful[matrix[position].0] = true;
            }
        }
        pending.extend(branches.into_iter().filter(|branch| !branch.is_empty()));
    }
}

struct TagRows {
    arity: usize,
    positions: Vec<usize>,
}

struct LiteralRows<'m> {
    literal: &'m Literal,
    bytes: Option<Cow<'m, [u8]>>,
    positions: Vec<usize>,
}

struct ColumnHeads<'m> {
    tags: Vec<TagRows>,
    literals: Vec<LiteralRows<'m>>,
    constants: Vec<Vec<usize>>,
    wildcards: Vec<usize>,
    isolated: Vec<usize>,
    is_complete: bool,
}

fn column_heads<'m>(matrix: &'m Matrix, unions: &UnionTable) -> ColumnHeads<'m> {
    let mut tags: Vec<TagRows> = Vec::new();
    let mut tag_positions: FxHashMap<&TagId, usize> = FxHashMap::default();
    let mut literals: Vec<LiteralRows<'m>> = Vec::new();
    let mut constants: Vec<Vec<usize>> = Vec::new();
    let mut constant_positions: FxHashMap<&str, usize> = FxHashMap::default();
    let mut wildcards = Vec::new();
    let mut isolated = Vec::new();
    let mut column_union: Option<&Union> = None;

    for (position, (_, row)) in matrix.iter().enumerate() {
        match &row[0] {
            Wildcard => wildcards.push(position),
            NormalizedPattern::Constructor {
                type_name,
                tag,
                args,
            } => {
                let union = unions.get(type_name);
                let declared_arity = union.map(|union| {
                    union
                        .iter()
                        .find(|constructor| constructor.tag_id == *tag)
                        .map(|constructor| constructor.arity)
                });

                if declared_arity.is_some_and(|arity| arity != Some(args.len())) {
                    isolated.push(position);
                    continue;
                }
                column_union = column_union.or(union);
                let slot = *tag_positions.entry(tag).or_insert_with(|| {
                    tags.push(TagRows {
                        arity: args.len(),
                        positions: Vec::new(),
                    });
                    tags.len() - 1
                });

                tags[slot].positions.push(position);
            }
            LiteralPattern(literal) => {
                match literals
                    .iter_mut()
                    .find(|rows| equals_target(literal, rows.literal, rows.bytes.as_deref()))
                {
                    Some(rows) => rows.positions.push(position),
                    None => literals.push(LiteralRows {
                        literal,
                        bytes: runtime_bytes(literal),
                        positions: vec![position],
                    }),
                }
            }
            NormalizedPattern::UnevaluatedConst(name) => {
                let slot = *constant_positions.entry(name).or_insert_with(|| {
                    constants.push(Vec::new());
                    constants.len() - 1
                });
                constants[slot].push(position);
            }
        }
    }

    let is_complete = column_union.is_some_and(|union| {
        union
            .iter()
            .all(|constructor| tag_positions.contains_key(&constructor.tag_id))
    });

    ColumnHeads {
        tags,
        literals,
        constants,
        wildcards,
        isolated,
        is_complete,
    }
}

fn split_first_column(matrix: &Matrix, unions: &UnionTable) -> (Vec<Matrix>, Vec<usize>) {
    let heads = column_heads(matrix, unions);
    let mut branches = Vec::new();

    for TagRows { arity, positions } in &heads.tags {
        branches.push(
            merge_positions(positions, &heads.wildcards)
                .map(|position| {
                    let (origin, row) = &matrix[position];
                    let mut columns = match &row[0] {
                        NormalizedPattern::Constructor { args, .. } => args.clone(),
                        _ => vec![Wildcard; *arity],
                    };
                    columns.extend_from_slice(&row[1..]);
                    (*origin, columns)
                })
                .collect(),
        );
    }

    let rest_of = |position: usize| {
        let (origin, row) = &matrix[position];
        (*origin, row[1..].to_vec())
    };
    for LiteralRows { positions, .. } in &heads.literals {
        branches.push(
            merge_positions(positions, &heads.wildcards)
                .map(rest_of)
                .collect(),
        );
    }
    for positions in &heads.constants {
        branches.push(
            merge_positions(positions, &heads.wildcards)
                .map(rest_of)
                .collect(),
        );
    }
    if !heads.is_complete {
        branches.push(heads.wildcards.iter().copied().map(rest_of).collect());
    }

    (branches, heads.isolated)
}

fn merge_positions<'p>(left: &'p [usize], right: &'p [usize]) -> impl Iterator<Item = usize> + 'p {
    let mut left = left.iter().copied().peekable();
    let mut right = right.iter().copied().peekable();
    iter::from_fn(move || match (left.peek(), right.peek()) {
        (Some(l), Some(r)) if l < r => left.next(),
        (Some(_), Some(_)) | (None, Some(_)) => right.next(),
        (Some(_), None) => left.next(),
        (None, None) => None,
    })
}
