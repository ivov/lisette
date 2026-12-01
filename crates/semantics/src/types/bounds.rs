use ecow::EcoString;
use syntax::ast::Generic;
use syntax::program::{interface_declares_any_method, interface_instances};
use syntax::types::{Symbol, Type, TypeList, build_substitution_map, substitute, unqualified_name};

use crate::model::store::Store;
use crate::types::comparability::BuiltinBound;

#[derive(Debug, Clone)]
pub struct AppliedGenericBound {
    pub(crate) parameter_name: EcoString,
    pub argument: Type,
    pub required: Type,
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

/// Instantiate the bounds declared by a nominal type.
pub fn type_obligations(store: &Store, ty: &Type) -> Vec<AppliedGenericBound> {
    node_obligations(store, &store.unaliased(ty).into_type())
}

pub fn nested_type_obligations(store: &Store, ty: &Type) -> Vec<AppliedGenericBound> {
    let mut obligations = Vec::new();
    collect_nested_obligations(
        store,
        ty,
        &mut rustc_hash::FxHashSet::default(),
        &mut obligations,
    );
    obligations
}

fn collect_nested_obligations(
    store: &Store,
    ty: &Type,
    active_aliases: &mut rustc_hash::FxHashSet<Symbol>,
    out: &mut Vec<AppliedGenericBound>,
) {
    let guarded_alias = alias_head(store, ty);
    if let Some(id) = &guarded_alias
        && !active_aliases.insert(id.clone())
    {
        for child in type_argument_children(ty) {
            collect_nested_obligations(store, child, active_aliases, out);
        }
        return;
    }
    let resolved = store.unaliased(ty).into_type();
    out.extend(node_obligations(store, &resolved));
    for child in type_argument_children(&resolved) {
        collect_nested_obligations(store, child, active_aliases, out);
    }
    if let Some(id) = &guarded_alias {
        active_aliases.remove(id);
    }
}

fn alias_head(store: &Store, ty: &Type) -> Option<Symbol> {
    let Type::Nominal { id, .. } = ty else {
        return None;
    };
    store
        .get_definition(id.as_str())
        .is_some_and(|definition| definition.is_type_alias())
        .then(|| id.clone())
}

fn node_obligations(store: &Store, resolved: &Type) -> Vec<AppliedGenericBound> {
    let Type::Nominal { id, params, .. } = resolved else {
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

pub(crate) fn type_argument_children(ty: &Type) -> Vec<&Type> {
    match ty {
        // Bound checks visit instantiated types, not the body of a type scheme.
        Type::Forall { .. } => Vec::new(),
        _ => ty.children().collect(),
    }
}

pub fn bound_requires_evidence(store: &Store, bound: &Type) -> bool {
    let resolved = store.unaliased(bound).into_type();
    resolved.get_qualified_id().is_some_and(|id| {
        BuiltinBound::from_qualified_id(id).is_some() || interface_requires_methods(store, id)
    })
}

pub fn bound_display_name(store: &Store, bound: &Type) -> EcoString {
    bound_display(&store.unaliased(bound).into_type()).into()
}

fn bound_display(ty: &Type) -> String {
    match ty {
        Type::Nominal { id, params, .. } if params.is_empty() => unqualified_name(id).to_string(),
        Type::Nominal { id, params, .. } => {
            let arguments = params.iter().map(bound_display).collect::<Vec<_>>();
            format!("{}<{}>", unqualified_name(id), arguments.join(", "))
        }
        other => other.to_string(),
    }
}

pub fn bound_implied(store: &Store, type_bounds: &[Type], method_bound: &Type) -> bool {
    let builtin = |ty: &Type| {
        ty.get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id)
    };
    if let Some(method) = builtin(method_bound)
        && type_bounds
            .iter()
            .any(|tb| builtin(tb).is_some_and(|tb| tb.satisfies(method)))
    {
        return true;
    }
    type_bounds
        .iter()
        .any(|tb| bound_satisfies(store, tb, method_bound))
}

fn bound_satisfies(store: &Store, start: &Type, target: &Type) -> bool {
    let target = store.unaliased(target).into_type();
    interface_instances(start, |id| store.get_definition(id))
        .into_iter()
        .any(|current| current.ty == target)
}

pub(crate) fn interface_requires_methods(store: &Store, id: &str) -> bool {
    let interface_ty = Type::Nominal {
        id: Symbol::from_raw(id),
        params: TypeList::new(),
        writable: false,
    };
    interface_declares_any_method(&interface_ty, |id| store.get_definition(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    use syntax::ast::{Annotation, Span};
    use syntax::program::{AliasKind, Definition, DefinitionBody, Visibility};

    fn nominal(id: &str, params: Vec<Type>) -> Type {
        Type::Nominal {
            id: Symbol::from_raw(id),
            params: params.into(),
            writable: false,
        }
    }

    fn self_referential_alias() -> Definition {
        Definition {
            visibility: Visibility::Public,
            ty: Type::Forall {
                vars: vec!["T".into()],
                body: Box::new(nominal(
                    "Option",
                    vec![nominal("m.A", vec![Type::Parameter("T".into())])],
                )),
            },
            name_span: None,
            doc: None,
            body: DefinitionBody::TypeAlias {
                generics: vec![Generic::new("T", vec![], Span::new(0, 0, 0))],
                alias: AliasKind::Transparent {
                    annotation: Annotation::Unknown,
                    target: nominal(
                        "Option",
                        vec![nominal("m.A", vec![Type::Parameter("T".into())])],
                    ),
                },
                methods: Default::default(),
                attributes: Default::default(),
            },
        }
    }

    #[test]
    fn nested_type_obligations_terminates_on_self_referential_alias() {
        let mut store = Store::new();
        store.add_package("m");
        store
            .edit_package("m")
            .unwrap()
            .definitions
            .insert(Symbol::from_raw("m.A"), self_referential_alias());

        let obligations =
            nested_type_obligations(&store, &nominal("m.A", vec![Type::Parameter("E".into())]));

        assert!(obligations.is_empty());
    }
}
