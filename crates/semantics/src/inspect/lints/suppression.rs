use rustc_hash::{FxHashMap, FxHashSet};

use crate::inspect::walk::walk_ast;
use diagnostics::{Lint, LisetteDiagnostic};
use syntax::ast::{AttributeArg, Expression, Span};

struct Allow {
    span: Span,
    lints: FxHashSet<Lint>,
}

#[derive(Default)]
pub(super) struct AllowIndex {
    by_file: FxHashMap<u32, Vec<Allow>>,
}

impl Extend<AllowIndex> for AllowIndex {
    fn extend<T: IntoIterator<Item = AllowIndex>>(&mut self, iter: T) {
        for index in iter {
            #[expect(clippy::iter_over_hash_type)]
            for (file_id, mut allows) in index.by_file {
                self.by_file.entry(file_id).or_default().append(&mut allows);
            }
        }
    }
}

impl FromIterator<AllowIndex> for AllowIndex {
    fn from_iter<T: IntoIterator<Item = AllowIndex>>(iter: T) -> Self {
        let mut combined = Self::default();
        combined.extend(iter);
        combined
    }
}

pub(super) fn collect_function_allows(items: &[Expression]) -> AllowIndex {
    collect_allows(items, |expression| {
        matches!(expression, Expression::Function { .. })
    })
}

pub(super) fn collect_declaration_allows(items: &[Expression]) -> AllowIndex {
    collect_allows(items, |_| true)
}

fn collect_allows(
    items: &[Expression],
    mut include: impl FnMut(&Expression) -> bool,
) -> AllowIndex {
    let mut out = AllowIndex::default();
    walk_ast(
        items,
        &mut |expression, _| {
            if !include(expression) {
                return;
            }
            let lints = allowed_lints(expression);
            if !lints.is_empty() {
                let span = expression.get_span();
                out.by_file
                    .entry(span.file_id)
                    .or_default()
                    .push(Allow { span, lints });
            }
        },
        &mut |_, _| {},
    );
    out
}

fn allowed_lints(expression: &Expression) -> FxHashSet<Lint> {
    let attributes = match expression {
        Expression::Function { attributes, .. }
        | Expression::Struct { attributes, .. }
        | Expression::Enum { attributes, .. }
        | Expression::TypeAlias { attributes, .. } => attributes,
        _ => return FxHashSet::default(),
    };

    attributes
        .iter()
        .filter(|attribute| attribute.name == "allow")
        .flat_map(|attribute| {
            attribute.args.iter().filter_map(|arg| match arg {
                AttributeArg::Flag(name) => Lint::from_name(name),
                _ => None,
            })
        })
        .collect()
}

pub(super) fn filter_allowed(
    diagnostics: Vec<LisetteDiagnostic>,
    allows: &AllowIndex,
) -> Vec<LisetteDiagnostic> {
    diagnostics
        .into_iter()
        .filter(|diagnostic| !is_allowed(diagnostic, allows, AllowedLints::Any))
        .collect()
}

pub(super) fn filter_unused_allowed(
    diagnostics: Vec<LisetteDiagnostic>,
    allows: &AllowIndex,
) -> Vec<LisetteDiagnostic> {
    diagnostics
        .into_iter()
        .filter(|diagnostic| !is_allowed(diagnostic, allows, AllowedLints::UnusedItemsOnly))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AllowedLints {
    Any,
    UnusedItemsOnly,
}

fn is_allowed(
    diagnostic: &LisetteDiagnostic,
    allows: &AllowIndex,
    allowed_lints: AllowedLints,
) -> bool {
    let Some(lint) = diagnostic.reported_lint() else {
        return false;
    };
    if allowed_lints == AllowedLints::UnusedItemsOnly && !is_suppressible_unused_lint(lint) {
        return false;
    }
    let Some(point) = diagnostic.location_offset() else {
        return false;
    };
    let point = point as u32;
    let Some(file_id) = diagnostic.file_id() else {
        return false;
    };
    allows.by_file.get(&file_id).is_some_and(|file_allows| {
        file_allows.iter().any(|allow| {
            allow.span.byte_offset <= point
                && point < allow.span.end()
                && allow.lints.contains(&lint)
        })
    })
}

fn is_suppressible_unused_lint(lint: Lint) -> bool {
    matches!(
        lint,
        Lint::unused_function
            | Lint::unused_type
            | Lint::unused_struct_field
            | Lint::unused_enum_variant
    )
}
