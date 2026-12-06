use crate::inspect::walk::FileVisitState;
use diagnostics::infer;
use syntax::ast::{Expression, Span, Visibility};

use syntax::casing::to_pascal_case;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Some((name, name_span, visibility)) = type_declaration(expression)
        && visibility.is_public()
        && !is_exportable(name)
    {
        state.sink.push(infer::pub_type_not_exportable(
            name,
            &to_pascal_case(name),
            *name_span,
        ));
    }
}

fn type_declaration(expression: &Expression) -> Option<(&str, &Span, &Visibility)> {
    match expression {
        Expression::Struct {
            name,
            name_span,
            visibility,
            ..
        }
        | Expression::Enum {
            name,
            name_span,
            visibility,
            ..
        }
        | Expression::TypeAlias {
            name,
            name_span,
            visibility,
            ..
        }
        | Expression::Interface {
            name,
            name_span,
            visibility,
            ..
        } => Some((name.as_str(), name_span, visibility)),
        _ => None,
    }
}

fn is_exportable(name: &str) -> bool {
    name.chars().next().unwrap_or('A').is_uppercase()
}
