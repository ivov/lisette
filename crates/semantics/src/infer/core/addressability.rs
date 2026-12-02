use syntax::ast::{Expression, UnaryOperator};
use syntax::program::DotAccessResolution;
use syntax::types::{CompoundKind, peel_to_range_type};

use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::task::TypeEnv;

pub(crate) fn non_addressable_kind(
    expression: &Expression,
    env: &TypeEnv,
    store: &Store,
) -> Option<&'static str> {
    match expression {
        Expression::Identifier { .. } => None,
        Expression::DotAccess { expression, .. } => {
            let inner = expression.unwrap_parens();
            let is_non_addressable_origin = matches!(inner, Expression::StructCall { .. })
                || (matches!(inner, Expression::Call { .. })
                    && !store.is_reference(&expression.get_type().resolve_in(env)));
            if is_non_addressable_origin {
                Some("field access on non-addressable value")
            } else {
                non_addressable_kind(expression, env, store)
            }
        }
        Expression::IndexedAccess {
            expression, index, ..
        } => {
            let is_range_index = matches!(index.unwrap_parens(), Expression::Range { .. })
                || peel_to_range_type(&index.get_type(), |id| store.get_definition(id)).is_some();
            if is_range_index {
                return Some("sub-slice expression");
            }
            match store
                .unaliased(&expression.get_type().resolve_in(env))
                .compound_kind()
            {
                Some(CompoundKind::Map) => return Some("map index expression"),
                Some(CompoundKind::Slice) => return None,
                _ => {}
            }
            if matches!(expression.unwrap_parens(), Expression::Call { .. }) {
                Some("index access on function call")
            } else {
                non_addressable_kind(expression, env, store)
            }
        }
        Expression::Unary {
            operator: UnaryOperator::Deref,
            ..
        } => None,
        Expression::StructCall { .. } => None,
        Expression::Paren { expression, .. } => non_addressable_kind(expression, env, store),
        Expression::Call { .. } => None,
        Expression::Literal { .. } => Some("literal"),
        Expression::Binary { .. } => Some("binary expression"),
        Expression::If { .. } | Expression::IfLet { .. } => Some("conditional expression"),
        Expression::Match { .. } => Some("match expression"),
        Expression::Block { .. } => Some("block expression"),
        Expression::Lambda { .. } => Some("lambda"),
        Expression::Tuple { .. } => Some("tuple"),
        Expression::Range { .. } => Some("range expression"),
        _ => Some("expression"),
    }
}

pub(crate) fn non_addressable_assignment_root(
    expression: &Expression,
    env: &TypeEnv,
    store: &Store,
) -> Option<&'static str> {
    match expression.unwrap_parens() {
        Expression::Identifier { .. } => None,
        target if let Some(kind) = unwritable_package_value(target, store) => Some(kind),
        Expression::DotAccess { expression, .. } => {
            if matches!(expression.unwrap_parens(), Expression::Call { .. })
                && store.is_reference(&expression.get_type().resolve_in(env))
            {
                None
            } else {
                non_addressable_assignment_root(expression, env, store)
            }
        }
        Expression::IndexedAccess {
            expression: base, ..
        } => {
            if store.unaliased(&base.get_type().resolve_in(env)).is_array() {
                non_addressable_kind(base, env, store)
                    .or_else(|| non_addressable_assignment_root(base, env, store))
            } else {
                None
            }
        }
        Expression::Unary {
            operator: UnaryOperator::Deref,
            ..
        } => None,
        Expression::Call { .. } => Some("function call result"),
        Expression::StructCall { .. } => Some("struct literal"),
        Expression::Tuple { .. } => Some("tuple literal"),
        _ => None,
    }
}

pub(crate) fn unwritable_package_value(
    expression: &Expression,
    store: &Store,
) -> Option<&'static str> {
    let Expression::DotAccess {
        resolution:
            DotAccessResolution::PackageMember {
                definition: Some(definition),
                ..
            },
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    let definition = store.get_definition(definition)?;
    if definition.is_const() {
        Some("constant")
    } else if definition.is_read_only() {
        Some("read-only Go variable")
    } else {
        None
    }
}
