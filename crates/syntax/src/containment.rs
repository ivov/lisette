use rustc_hash::FxHashSet;

use crate::cycle_walk::{CycleWalk, Visit};
use crate::package_id::strip_prelude_prefix;
use crate::program::AliasKind;
use crate::program::{Definition, DefinitionBody};
use crate::types::{CompoundKind, Type, TypeKind};

type WrapKey = (String, usize, usize);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EnumPayloads {
    Traverse,
    Skip,
}

pub fn enum_payload_pointer_wrapped<'d, F>(
    enum_id: &str,
    variant: usize,
    field: usize,
    payload: &Type,
    lookup: F,
) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let severed = FxHashSet::default();
    let mut wrap_checking = CycleWalk::default();
    ContainmentWalk {
        lookup: &lookup,
        enum_payloads: EnumPayloads::Traverse,
        severed: &severed,
    }
    .payload_pointer_wrapped(enum_id, variant, field, payload, &mut wrap_checking)
}

pub fn definition_contains_by_value<'d, F>(
    current_id: &str,
    target_id: &str,
    enum_payloads: EnumPayloads,
    severed: &FxHashSet<String>,
    lookup: F,
) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let mut wrap_checking = CycleWalk::default();
    ContainmentWalk {
        lookup: &lookup,
        enum_payloads,
        severed,
    }
    .definition_contains(
        current_id,
        target_id,
        &mut CycleWalk::default(),
        &mut wrap_checking,
    )
}

pub fn newtype_contains_itself<'d, F>(
    newtype_id: &str,
    severed: &FxHashSet<String>,
    lookup: F,
) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let Some(field) = lookup(newtype_id).and_then(Definition::newtype_field) else {
        return false;
    };

    newtype_body_contains(
        field,
        newtype_id,
        severed,
        &lookup,
        &mut CycleWalk::default(),
    )
}

fn newtype_body_contains<'d, F>(
    ty: &Type,
    newtype_id: &str,
    severed: &FxHashSet<String>,
    lookup: &F,
    walk: &mut CycleWalk<String>,
) -> bool
where
    F: Fn(&str) -> Option<&'d Definition>,
{
    let peeled = ty.without_spelling();
    let TypeKind::Nominal { id, params, .. } = peeled.kind() else {
        return peeled
            .children()
            .any(|child| newtype_body_contains(child, newtype_id, severed, lookup, walk));
    };

    if id == newtype_id {
        return true;
    }
    if peeled.is_option() || peeled.is_result() || peeled.is_partial() {
        return params
            .iter()
            .any(|param| newtype_body_contains(param, newtype_id, severed, lookup, walk));
    }
    if severed.contains(id.as_str()) {
        return false;
    }
    let Some(field) = lookup(id.as_str()).and_then(Definition::newtype_field) else {
        return false;
    };

    let Visit::First = walk.enter(id.to_string()) else {
        return false;
    };

    let contains = newtype_body_contains(field, newtype_id, severed, lookup, walk);
    walk.leave();
    contains
}

struct ContainmentWalk<'w, F> {
    lookup: &'w F,
    enum_payloads: EnumPayloads,
    severed: &'w FxHashSet<String>,
}

impl<'d, F: Fn(&str) -> Option<&'d Definition>> ContainmentWalk<'_, F> {
    fn type_contains(
        &self,
        ty: &Type,
        target_id: &str,
        visited: &mut CycleWalk<String>,
        wrap_checking: &mut CycleWalk<WrapKey>,
    ) -> bool {
        let peeled = ty.without_spelling();
        match peeled.kind() {
            TypeKind::Nominal { id, params, .. } => {
                if is_indirection_type(id.as_str()) {
                    return false;
                }

                if id == target_id {
                    return true;
                }

                let contains_inline_argument =
                    params.iter().enumerate().any(|(position, param)| {
                        self.argument_stored_inline(
                            id.as_str(),
                            position,
                            &mut CycleWalk::default(),
                            wrap_checking,
                        ) && self.type_contains(param, target_id, visited, wrap_checking)
                    });

                if contains_inline_argument {
                    return true;
                }

                self.definition_contains(id.as_str(), target_id, visited, wrap_checking)
            }
            TypeKind::Tuple(elements) => elements
                .iter()
                .any(|e| self.type_contains(e, target_id, visited, wrap_checking)),
            TypeKind::Array { element, .. } => {
                self.type_contains(element, target_id, visited, wrap_checking)
            }
            _ => false,
        }
    }

    fn definition_contains(
        &self,
        current_id: &str,
        target_id: &str,
        visited: &mut CycleWalk<String>,
        wrap_checking: &mut CycleWalk<WrapKey>,
    ) -> bool {
        if self.severed.contains(current_id) {
            return false;
        }
        let Visit::First = visited.enter(current_id.to_string()) else {
            return false;
        };

        let contains = match (self.lookup)(current_id).map(|d| &d.body) {
            Some(DefinitionBody::Struct { fields, .. }) => fields
                .iter()
                .any(|field| self.type_contains(&field.ty, target_id, visited, wrap_checking)),
            Some(DefinitionBody::Enum { variants, .. })
                if self.enum_payloads == EnumPayloads::Traverse =>
            {
                variants
                    .iter()
                    .flat_map(|variant| variant.fields.iter())
                    .any(|field| self.type_contains(&field.ty, target_id, visited, wrap_checking))
            }
            _ => false,
        };

        visited.leave();
        contains
    }

    fn argument_stored_inline(
        &self,
        id: &str,
        position: usize,
        checking: &mut CycleWalk<(String, usize)>,
        wrap_checking: &mut CycleWalk<WrapKey>,
    ) -> bool {
        let Visit::First = checking.enter((id.to_string(), position)) else {
            return false;
        };

        let stored_inline =
            self.definition_stores_argument_inline(id, position, checking, wrap_checking);
        checking.leave();
        stored_inline
    }

    fn definition_stores_argument_inline(
        &self,
        id: &str,
        position: usize,
        checking: &mut CycleWalk<(String, usize)>,
        wrap_checking: &mut CycleWalk<WrapKey>,
    ) -> bool {
        let Some(definition) = (self.lookup)(id) else {
            return true;
        };

        match &definition.body {
            DefinitionBody::Struct {
                generics, fields, ..
            } => {
                let Some(generic) = generics.get(position) else {
                    return true;
                };

                fields.iter().any(|field| {
                    self.parameter_stored_inline(&field.ty, &generic.name, checking, wrap_checking)
                })
            }
            DefinitionBody::Enum {
                generics, variants, ..
            } => {
                let Some(generic) = generics.get(position) else {
                    return true;
                };

                variants
                    .iter()
                    .enumerate()
                    .flat_map(|(variant_index, variant)| {
                        variant
                            .fields
                            .iter()
                            .enumerate()
                            .map(move |(field_index, field)| (variant_index, field_index, field))
                    })
                    .any(|(variant_index, field_index, field)| {
                        !self.payload_pointer_wrapped(
                            id,
                            variant_index,
                            field_index,
                            &field.ty,
                            wrap_checking,
                        ) && self.parameter_stored_inline(
                            &field.ty,
                            &generic.name,
                            checking,
                            wrap_checking,
                        )
                    })
            }
            DefinitionBody::TypeAlias {
                generics, alias, ..
            } => {
                let Some(generic) = generics.get(position) else {
                    return true;
                };

                match alias {
                    AliasKind::Transparent { target, .. } => {
                        self.parameter_stored_inline(target, &generic.name, checking, wrap_checking)
                    }
                    AliasKind::Opaque(_) => true,
                }
            }
            DefinitionBody::Interface { .. } => false,
            _ => true,
        }
    }

    fn payload_pointer_wrapped(
        &self,
        enum_id: &str,
        variant: usize,
        field: usize,
        payload: &Type,
        wrap_checking: &mut CycleWalk<WrapKey>,
    ) -> bool {
        let Visit::First = wrap_checking.enter((enum_id.to_string(), variant, field)) else {
            return false;
        };

        let severed = FxHashSet::default();
        let wrapped = ContainmentWalk {
            lookup: self.lookup,
            enum_payloads: EnumPayloads::Traverse,
            severed: &severed,
        }
        .type_contains(payload, enum_id, &mut CycleWalk::default(), wrap_checking);
        wrap_checking.backtrack();
        wrapped
    }

    fn parameter_stored_inline(
        &self,
        ty: &Type,
        parameter: &str,
        checking: &mut CycleWalk<(String, usize)>,
        wrap_checking: &mut CycleWalk<WrapKey>,
    ) -> bool {
        match ty.kind() {
            TypeKind::Parameter(name) => name == parameter,
            TypeKind::Nominal { id, params, .. } => {
                if is_indirection_type(id.as_str()) {
                    return false;
                }
                params.iter().enumerate().any(|(position, argument)| {
                    self.parameter_stored_inline(argument, parameter, checking, wrap_checking)
                        && self.argument_stored_inline(
                            id.as_str(),
                            position,
                            checking,
                            wrap_checking,
                        )
                })
            }
            TypeKind::Tuple(elements) => elements
                .iter()
                .any(|e| self.parameter_stored_inline(e, parameter, checking, wrap_checking)),
            TypeKind::Array { element, .. } => {
                self.parameter_stored_inline(element, parameter, checking, wrap_checking)
            }
            _ => false,
        }
    }
}

fn is_indirection_type(id: &str) -> bool {
    CompoundKind::from_name(strip_prelude_prefix(id).unwrap_or(id)).is_some()
}
