use syntax::ast::{Expression, Span};
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};

use crate::snapshot::AnalysisSnapshot;

pub(crate) fn get_root_expression(e: &Expression) -> &Expression {
    let mut current = e;
    while let Expression::DotAccess { expression, .. } = current {
        current = expression;
    }
    current
}

/// True when the span points into a generated typedef (`go:` or prelude), which rename must refuse.
pub(crate) fn is_generated_typedef_span(snapshot: &AnalysisSnapshot, span: &Span) -> bool {
    snapshot
        .files()
        .get(&span.file_id)
        .is_some_and(|f| is_go_import(&f.package_id) || f.package_id == PRELUDE_PACKAGE_ID)
}
