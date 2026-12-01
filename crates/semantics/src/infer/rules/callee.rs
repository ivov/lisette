use syntax::ast::Expression;
use syntax::program::{is_go_import, resolved_definition_name};
use syntax::types::Type;
use syntax::walk::{Visit, Walk};

use crate::model::store::Store;

pub(crate) enum TypeConversion {
    GoFunction(Type),
    FunctionAlias,
}

pub(crate) fn names_type(store: &Store, callee: &Expression) -> bool {
    resolved_definition_name(callee)
        .and_then(|name| store.get_definition(name))
        .is_some_and(|definition| definition.is_type_definition())
}

pub(crate) fn type_conversion(
    store: &Store,
    callee: &Expression,
    callee_ty: &Type,
) -> Option<TypeConversion> {
    if !names_type(store, callee) {
        return None;
    }
    let mut walk = Walk::default();
    let mut current = callee_ty.clone();
    loop {
        let Type::Nominal {
            id,
            params,
            writable,
        } = &current
        else {
            return None;
        };
        let Visit::First = walk.enter(id.clone()) else {
            return None;
        };
        let target = store
            .get_definition(id)?
            .instantiate_alias_target(params, *writable)?;
        if matches!(target, Type::Function(_)) {
            return Some(if is_go_import(id) {
                TypeConversion::GoFunction(target)
            } else {
                TypeConversion::FunctionAlias
            });
        }
        current = target;
    }
}

pub(crate) fn callee_label(expr: &Expression) -> String {
    match expr {
        Expression::Identifier { value, .. } => format!("`{}()`", value),
        Expression::DotAccess {
            expression, member, ..
        } => match expression.as_ref() {
            Expression::Identifier { value, .. } => format!("`{}.{}()`", value, member),
            _ => "the function".to_string(),
        },
        _ => "the function".to_string(),
    }
}
