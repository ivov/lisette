use syntax::ast::{Expression, IdentifierResolution, Span, StructFieldAssignment};

use super::helpers::struct_field_names;
use crate::inspect::lints::span_edit::span_text;
use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::StructCall {
        name,
        field_assignments,
        ty,
        ..
    } = expression
    else {
        return;
    };

    if !field_assignments
        .iter()
        .any(|a| shorthand_value_span(a).is_some())
    {
        return;
    }

    let Some(fields) = struct_field_names(state.store, ty, name) else {
        return;
    };

    for assignment in field_assignments {
        if !fields.contains(&assignment.name) {
            continue;
        }
        let Some(value_span) = shorthand_value_span(assignment) else {
            continue;
        };
        let span = assignment.name_span.merge(value_span);
        let Some(written) = span_text(state.source(), span) else {
            continue;
        };
        state.sink.push(
            diagnostics::lint::redundant_field_names(&span, written, &assignment.name).with_fix(
                Fix::new(
                    format!("Use shorthand `{}`", assignment.name),
                    Edit::replacement(span, assignment.name.to_string()),
                ),
            ),
        );
    }
}

fn shorthand_value_span(assignment: &StructFieldAssignment) -> Option<Span> {
    let Expression::Identifier {
        value,
        span,
        resolution,
        ..
    } = assignment.value.as_ref()
    else {
        return None;
    };
    if value != &assignment.name {
        return None;
    }
    if matches!(resolution, IdentifierResolution::Unresolved) {
        return None;
    }
    if span.byte_offset == assignment.name_span.byte_offset {
        return None;
    }
    Some(*span)
}
