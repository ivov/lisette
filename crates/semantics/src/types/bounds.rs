use ecow::EcoString;
use syntax::ast::Generic;
use syntax::program::{interface_declares_any_method, interface_instances};
use syntax::types::{
    Symbol, Type, TypeKind, TypeList, build_substitution_map, substitute, unqualified_name,
};

use crate::model::store::Store;
use crate::types::comparability::BuiltinBound;
use crate::types::relate::identical;

#[derive(Debug, Clone)]
pub(crate) struct AppliedGenericBound {
    pub(crate) parameter_name: EcoString,
    pub(crate) argument: Type,
    pub(crate) required: Type,
}

pub(crate) fn apply_bounds(generics: &[Generic], arguments: &[Type]) -> Vec<AppliedGenericBound> {
    let substitution = build_substitution_map(generics, arguments);
    generics
        .iter()
        .zip(arguments)
        .flat_map(|(generic, argument)| {
            let substitution = &substitution;
            generic
                .resolved_bounds()
                .expect("generic bounds must be resolved before use")
                .map(move |bound| AppliedGenericBound {
                    parameter_name: generic.name.clone(),
                    argument: argument.clone(),
                    required: substitute(bound, substitution),
                })
        })
        .collect()
}

pub(crate) fn nested_applied_bounds(store: &Store, ty: &Type) -> Vec<AppliedGenericBound> {
    let mut obligations = Vec::new();
    collect_nested_applied_bounds(store, ty, &mut obligations);
    obligations
}

fn collect_nested_applied_bounds(store: &Store, ty: &Type, out: &mut Vec<AppliedGenericBound>) {
    out.extend(type_applied_bounds(store, ty));
    for child in children_outside_forall(ty) {
        collect_nested_applied_bounds(store, child, out);
    }
}

pub(crate) fn type_applied_bounds(store: &Store, resolved: &Type) -> Vec<AppliedGenericBound> {
    let TypeKind::Nominal { id, params, .. } = resolved.kind() else {
        return Vec::new();
    };
    let Some(generics) = store
        .get_definition(id)
        .and_then(|definition| definition.body.generics())
    else {
        return Vec::new();
    };
    apply_bounds(generics, params)
}

pub(crate) fn children_outside_forall(ty: &Type) -> Vec<&Type> {
    match ty.kind() {
        TypeKind::Forall { .. } => Vec::new(),
        _ => ty.children().collect(),
    }
}

pub(crate) fn bound_needs_obligation(store: &Store, bound: &Type) -> bool {
    bound.get_qualified_id().is_some_and(|id| {
        BuiltinBound::from_qualified_id(id).is_some() || interface_requires_methods(store, id)
    })
}

pub(crate) fn bound_display_name(ty: &Type) -> String {
    match ty.kind() {
        TypeKind::Nominal { id, params, .. } if params.is_empty() => {
            unqualified_name(id).to_string()
        }
        TypeKind::Nominal { id, params, .. } => {
            let arguments = params.iter().map(bound_display_name).collect::<Vec<_>>();
            format!("{}<{}>", unqualified_name(id), arguments.join(", "))
        }
        _ => ty.to_string(),
    }
}

pub(crate) fn bound_implied(
    store: &Store,
    available_bounds: &[Type],
    required_bound: &Type,
) -> bool {
    let builtin = |ty: &Type| {
        ty.get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id)
    };
    if let Some(method) = builtin(required_bound)
        && available_bounds.iter().any(|available| {
            builtin(available).is_some_and(|available| available.satisfies(method))
        })
    {
        return true;
    }
    available_bounds
        .iter()
        .any(|available| bound_satisfies(store, available, required_bound))
}

fn bound_satisfies(store: &Store, start: &Type, target: &Type) -> bool {
    interface_instances(start, |id| store.get_definition(id))
        .into_iter()
        .any(|current| identical(store, &current.ty, target))
}

fn interface_requires_methods(store: &Store, id: &str) -> bool {
    let interface_ty = TypeKind::Nominal {
        id: Symbol::from_raw(id),
        params: TypeList::new(),
        writable: false,
    }
    .into();
    interface_declares_any_method(&interface_ty, |id| store.get_definition(id))
}
