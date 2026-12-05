use syntax::ast::Expression;
use syntax::program::{is_go_import, resolved_definition_name};
use syntax::types::{Type, TypeKind};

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
    if !names_type(store, callee) || !matches!(callee_ty.kind(), TypeKind::Function(_)) {
        return None;
    }
    let innermost = *store.alias_chain(callee_ty).last()?;
    Some(if is_go_import(innermost) {
        TypeConversion::GoFunction(callee_ty.without_spelling())
    } else {
        TypeConversion::FunctionAlias
    })
}
