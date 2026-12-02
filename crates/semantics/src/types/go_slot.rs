use syntax::program::{
    DefinitionBody, SlotOrigin, ValueKind, go_boundary_converts_container, is_go_import,
};
use syntax::types::Type;

use crate::model::store::Store;

pub(crate) fn converts_at_go_boundary(store: &Store, declared: &Type) -> bool {
    go_boundary_converts_container(declared, SlotOrigin::GoField, |id| store.get_definition(id))
}

pub(crate) fn converted_go_field<'a>(
    store: &'a Store,
    owner: &str,
    field: &str,
) -> Option<&'a Type> {
    if !is_go_import(owner) {
        return None;
    }
    store
        .fields_of(owner)?
        .iter()
        .find(|candidate| candidate.name == field)
        .map(|candidate| &candidate.ty)
        .filter(|declared| converts_at_go_boundary(store, declared))
}

pub(crate) fn is_converted_go_variable(store: &Store, qualified_name: &str) -> bool {
    if !is_go_import(qualified_name) {
        return false;
    }
    store
        .get_definition(qualified_name)
        .is_some_and(|definition| {
            matches!(
                definition.body,
                DefinitionBody::Value {
                    kind: ValueKind::Variable,
                    ..
                }
            ) && converts_at_go_boundary(store, &definition.ty)
        })
}
