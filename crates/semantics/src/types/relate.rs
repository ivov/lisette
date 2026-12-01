use syntax::program::is_go_import;
use syntax::types::{FunctionType, SimpleKind, Type};

use crate::model::store::Store;

pub(crate) enum Relation {
    Identical,
    Assignable,
    Newtype,
    Tuple(Vec<Relation>),
    Array(Box<Relation>),
    ImplicitSome(Box<Relation>),
    Interface { source: Type, slot: Type },
    Mismatch { source: Type, slot: Type },
}

pub(crate) fn relation(store: &Store, source: &Type, slot: &Type) -> Relation {
    if source.is_ignored() || slot.is_ignored() || source.is_never() {
        return Relation::Identical;
    }
    if identical(store, source, slot) {
        return Relation::Identical;
    }
    let unaliased_source = store.unaliased(source).into_type();
    let unaliased_slot = store.unaliased(slot).into_type();
    if is_newtype_over(store, &unaliased_slot, source) {
        return Relation::Newtype;
    }
    if is_newtype_over(store, &unaliased_source, slot) {
        return if matches!(unaliased_slot, Type::Tuple(_)) {
            Relation::Newtype
        } else {
            Relation::Assignable
        };
    }
    match (&unaliased_source, &unaliased_slot) {
        (Type::Tuple(sources), Type::Tuple(slots)) if sources.len() == slots.len() => {
            Relation::Tuple(
                sources
                    .iter()
                    .zip(slots)
                    .map(|(source, slot)| relation(store, source, slot))
                    .collect(),
            )
        }
        (
            Type::Array {
                length: source_length,
                element: source_element,
            },
            Type::Array {
                length: slot_length,
                element: slot_element,
            },
        ) if source_length == slot_length => {
            Relation::Array(Box::new(relation(store, source_element, slot_element)))
        }
        _ if unaliased_slot.is_option()
            && !unaliased_source.is_option()
            && is_go_package_interface(store, &unaliased_source) =>
        {
            Relation::ImplicitSome(Box::new(relation(
                store,
                &unaliased_source,
                &unaliased_slot.ok_type(),
            )))
        }
        _ if store.is_interface(&unaliased_slot) || store.resolves_to_unknown(&unaliased_slot) => {
            Relation::Interface {
                source: source.clone(),
                slot: slot.clone(),
            }
        }
        _ => Relation::Mismatch {
            source: source.clone(),
            slot: slot.clone(),
        },
    }
}

fn is_newtype_over(store: &Store, newtype: &Type, inner: &Type) -> bool {
    matches!(newtype, Type::Nominal { id, .. } if store.is_nominal_defined_type(id))
        && store
            .underlying_type(newtype)
            .is_some_and(|underlying| identical(store, &underlying, inner))
}

fn is_go_package_interface(store: &Store, ty: &Type) -> bool {
    matches!(ty, Type::Nominal { id, .. } if is_go_import(id) && store.is_interface(ty))
}

pub(crate) fn identical(store: &Store, left: &Type, right: &Type) -> bool {
    let left = store.unaliased(left).into_type();
    let right = store.unaliased(right).into_type();
    let all_identical = |lefts: &[Type], rights: &[Type]| {
        lefts.len() == rights.len()
            && lefts
                .iter()
                .zip(rights)
                .all(|(left, right)| identical(store, left, right))
    };
    match (&left, &right) {
        (Type::Simple(left), Type::Simple(right)) => {
            left == right || simple_kinds_are_go_aliases(*left, *right)
        }
        (
            Type::Compound {
                kind: left_kind,
                args: left_arguments,
                ..
            },
            Type::Compound {
                kind: right_kind,
                args: right_arguments,
                ..
            },
        ) => left_kind == right_kind && all_identical(left_arguments, right_arguments),
        (
            Type::Nominal {
                id: left_id,
                params: left_parameters,
                ..
            },
            Type::Nominal {
                id: right_id,
                params: right_parameters,
                ..
            },
        ) => {
            (left_id == right_id || are_go_type_aliases(left_id, right_id))
                && all_identical(left_parameters, right_parameters)
        }
        (Type::Function(left), Type::Function(right)) => {
            same_parameters(store, left, right)
                && identical(store, &left.return_type, &right.return_type)
        }
        (Type::Tuple(left), Type::Tuple(right)) => all_identical(left, right),
        (
            Type::Array {
                length: left_length,
                element: left_element,
            },
            Type::Array {
                length: right_length,
                element: right_element,
            },
        ) => left_length == right_length && identical(store, left_element, right_element),
        (
            Type::Forall {
                vars: left_variables,
                body: left_body,
            },
            Type::Forall {
                vars: right_variables,
                body: right_body,
            },
        ) => left_variables == right_variables && identical(store, left_body, right_body),
        _ => left == right,
    }
}

fn same_parameters(store: &Store, left: &FunctionType, right: &FunctionType) -> bool {
    left.params.len() == right.params.len()
        && left
            .params
            .iter()
            .zip(&right.params)
            .all(|(left, right)| identical(store, &left.ty, &right.ty))
}

pub(crate) fn same_definition(left: &Type, right: &Type) -> bool {
    matches!(
        (left, right),
        (Type::Nominal { id: left_id, .. }, Type::Nominal { id: right_id, .. }) if left_id == right_id
    )
}

pub(crate) fn are_go_type_aliases(left: &str, right: &str) -> bool {
    matches!(
        (left, right),
        ("prelude.byte", "prelude.uint8")
            | ("prelude.uint8", "prelude.byte")
            | ("prelude.rune", "prelude.int32")
            | ("prelude.int32", "prelude.rune")
    )
}

/// Go-level aliases between scalar builtins: `byte` is an alias for `uint8`,
/// and `rune` is an alias for `int32`.
fn simple_kinds_are_go_aliases(left: SimpleKind, right: SimpleKind) -> bool {
    matches!(
        (left, right),
        (SimpleKind::Byte, SimpleKind::Uint8)
            | (SimpleKind::Uint8, SimpleKind::Byte)
            | (SimpleKind::Rune, SimpleKind::Int32)
            | (SimpleKind::Int32, SimpleKind::Rune)
    )
}
