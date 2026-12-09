use syntax::ast::Expression;
use syntax::package_id::is_go_import;
use syntax::resolution::resolved_definition_name;
use syntax::types::Type;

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
    if !names_type(store, callee) || !callee_ty.is_function() {
        return None;
    }
    let innermost = *store.alias_chain(callee_ty).last()?;
    Some(if is_go_import(innermost) {
        TypeConversion::GoFunction(callee_ty.without_spelling())
    } else {
        TypeConversion::FunctionAlias
    })
}
