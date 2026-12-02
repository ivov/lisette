use rustc_hash::{FxHashMap, FxHashSet};

use syntax::ast::Literal;

use super::escape::{equals_target, runtime_bytes};
use super::normalized_pattern::{NormalizedPattern, Row, TagId, TypeName, Union, UnionTable};

pub(super) enum ScrutineeSignature<'u> {
    Constructors {
        type_name: TypeName,
        union: &'u Union,
        seen_tags: FxHashSet<TagId>,
    },
    WildcardsOrLiterals,
}

#[derive(Default)]
pub(super) struct HeadIndex {
    rows_by_tag: FxHashMap<TagId, Vec<usize>>,
    wildcard_rows: Vec<usize>,
}

impl HeadIndex {
    pub(super) fn new(rows: &[Row]) -> Self {
        let mut index = Self::default();
        for (row_index, row) in rows.iter().enumerate() {
            index.push(row_index, row);
        }
        index
    }

    pub(super) fn push(&mut self, row_index: usize, row: &Row) {
        match row.first() {
            Some(NormalizedPattern::Constructor { tag, .. }) => self
                .rows_by_tag
                .entry(tag.clone())
                .or_default()
                .push(row_index),
            Some(NormalizedPattern::Wildcard) => self.wildcard_rows.push(row_index),
            _ => {}
        }
    }

    pub(super) fn specialize_by_constructor(
        &self,
        rows: &[Row],
        tag_id: &TagId,
        arity: usize,
    ) -> Vec<Row> {
        let tagged = self.rows_by_tag.get(tag_id).map_or(&[][..], Vec::as_slice);
        let mut row_indices: Vec<usize> =
            tagged.iter().chain(&self.wildcard_rows).copied().collect();
        row_indices.sort_unstable();
        row_indices
            .into_iter()
            .filter_map(|row_index| specialize_row(&rows[row_index], tag_id, arity))
            .collect()
    }
}

pub(super) fn specialize_by_constructor(rows: &[Row], tag_id: &TagId, arity: usize) -> Vec<Row> {
    rows.iter()
        .filter_map(|row| specialize_row(row, tag_id, arity))
        .collect()
}

fn specialize_row(row: &Row, tag_id: &TagId, arity: usize) -> Option<Row> {
    match row.first()? {
        NormalizedPattern::Constructor { tag, args, .. } if tag == tag_id => {
            let mut new_row = args.clone();
            new_row.extend_from_slice(&row[1..]);
            Some(new_row)
        }
        NormalizedPattern::Wildcard => {
            let mut new_row = vec![NormalizedPattern::Wildcard; arity];
            new_row.extend_from_slice(&row[1..]);
            Some(new_row)
        }
        _ => None,
    }
}

pub(super) fn specialize_by_wildcard(rows: &[Row]) -> Vec<Row> {
    rows.iter()
        .filter_map(|row| {
            let first = row.first()?;
            if matches!(first, NormalizedPattern::Wildcard) {
                Some(row[1..].to_vec())
            } else {
                None
            }
        })
        .collect()
}

pub(super) fn specialize_by_literal(rows: &[Row], literal: &Literal) -> Vec<Row> {
    let target_bytes = runtime_bytes(literal);
    rows.iter()
        .filter_map(|row| {
            let first = row.first()?;
            match first {
                NormalizedPattern::Literal(lit)
                    if equals_target(lit, literal, target_bytes.as_deref()) =>
                {
                    Some(row[1..].to_vec())
                }
                NormalizedPattern::Wildcard => Some(row[1..].to_vec()),
                _ => None,
            }
        })
        .collect()
}

pub(super) fn specialize_by_unevaluated_const(rows: &[Row], qualified_name: &str) -> Vec<Row> {
    rows.iter()
        .filter_map(|row| {
            let first = row.first()?;
            match first {
                NormalizedPattern::UnevaluatedConst(name) if name == qualified_name => {
                    Some(row[1..].to_vec())
                }
                NormalizedPattern::Wildcard => Some(row[1..].to_vec()),
                _ => None,
            }
        })
        .collect()
}

pub(super) fn get_scrutinee_signature<'u>(
    rows: &[Row],
    unions: &'u UnionTable,
) -> Option<ScrutineeSignature<'u>> {
    if rows.is_empty() || rows[0].is_empty() {
        return None;
    }

    let mut type_name: Option<TypeName> = None;
    let mut union: Option<&Union> = None;
    let mut seen_tags = FxHashSet::default();

    for row in rows {
        if let Some(NormalizedPattern::Constructor {
            type_name: tn, tag, ..
        }) = row.first()
        {
            if type_name.is_none() {
                type_name = Some(tn.clone());
                union = unions.get(tn);
            }
            seen_tags.insert(tag.clone());
        }
    }

    match (type_name, union) {
        (Some(type_name), Some(union)) => Some(ScrutineeSignature::Constructors {
            type_name,
            union,
            seen_tags,
        }),
        _ => Some(ScrutineeSignature::WildcardsOrLiterals),
    }
}

pub(super) fn is_complete(rows: &[Row], unions: &UnionTable) -> bool {
    match get_scrutinee_signature(rows, unions) {
        Some(ScrutineeSignature::Constructors {
            union, seen_tags, ..
        }) => seen_tags.len() == union.len(),
        _ => false,
    }
}
