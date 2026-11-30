use rustc_hash::FxHashSet;

use crate::model::store::Store;
use syntax::ast::{Annotation, Generic};
use syntax::program::{AliasKind, ElementEquality, EqualityRecipe, is_go_import};
use syntax::program::{DefinitionBody, Visibility, interface_instances, interface_requirements};
use syntax::types::{CompoundKind, Type, substitute};

pub trait Resolve {
    fn resolve(&self, ty: &Type) -> Type;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BuiltinBound {
    Ordered,
    Comparable,
    Zeroable,
}

impl BuiltinBound {
    pub(crate) fn from_qualified_id(qualified: &str) -> Option<Self> {
        match qualified {
            "go:cmp.Ordered" | "prelude.Ordered" => Some(Self::Ordered),
            "prelude.Comparable" => Some(Self::Comparable),
            "prelude.Zeroable" => Some(Self::Zeroable),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Ordered => "cmp.Ordered",
            Self::Comparable => "Comparable",
            Self::Zeroable => "Zeroable",
        }
    }

    /// True when a parameter declared `T: self` satisfies a callee that
    /// requires `T: target`. Encodes Go's `cmp.Ordered ⊂ Comparable`.
    pub(crate) fn satisfies(self, target: Self) -> bool {
        self == target || (self == Self::Ordered && target == Self::Comparable)
    }
}

const RECURSIVE_TYPES: &str = "recursive types";
const GO_HIDDEN_FIELDS: &str = "Go types with incomparable hidden fields";

fn nested_reason(inner: &'static str, wrapper: &'static str) -> &'static str {
    if inner == RECURSIVE_TYPES {
        RECURSIVE_TYPES
    } else {
        wrapper
    }
}

pub fn check_not_comparable(env: &dyn Resolve, store: &Store, ty: &Type) -> Option<&'static str> {
    check_not_comparable_impl(
        env,
        store,
        ty,
        &mut FxHashSet::default(),
        false,
        &mut |_| false,
    )
}

pub fn check_never_comparable(env: &dyn Resolve, store: &Store, ty: &Type) -> Option<&'static str> {
    check_not_comparable_impl(env, store, ty, &mut FxHashSet::default(), true, &mut |_| {
        false
    })
}

pub(crate) fn check_not_comparable_with_bounds(
    env: &dyn Resolve,
    store: &Store,
    ty: &Type,
    comparable_parameter: &mut dyn FnMut(&str) -> bool,
) -> Option<&'static str> {
    check_not_comparable_impl(
        env,
        store,
        ty,
        &mut FxHashSet::default(),
        false,
        comparable_parameter,
    )
}

pub(crate) fn check_never_comparable_with_bounds(
    env: &dyn Resolve,
    store: &Store,
    ty: &Type,
    comparable_parameter: &mut dyn FnMut(&str) -> bool,
) -> Option<&'static str> {
    check_not_comparable_impl(
        env,
        store,
        ty,
        &mut FxHashSet::default(),
        true,
        comparable_parameter,
    )
}

fn check_not_comparable_impl(
    env: &dyn Resolve,
    store: &Store,
    ty: &Type,
    visiting: &mut FxHashSet<Type>,
    definite_only: bool,
    comparable_parameter: &mut dyn FnMut(&str) -> bool,
) -> Option<&'static str> {
    let resolved = store.peel_alias(ty);
    let ty = &resolved;

    if let Some(definition) = store.resolved_definition(ty) {
        if definition.is_incomparable() {
            return Some(GO_HIDDEN_FIELDS);
        }
        let arguments = ty.get_type_params().unwrap_or_default();
        for (position, argument) in arguments.iter().enumerate() {
            if definition.requires_comparable_argument(position)
                && let Some(inner) = check_not_comparable_impl(
                    env,
                    store,
                    &env.resolve(argument),
                    visiting,
                    definite_only,
                    comparable_parameter,
                )
            {
                return Some(nested_reason(inner, GO_HIDDEN_FIELDS));
            }
        }
    }

    if is_opaque_go_handle(store, ty) {
        return (!definite_only).then_some("opaque Go handles");
    }

    if matches!(ty, Type::Function(_)) {
        return Some("functions");
    }

    if ty.is_slice() {
        return Some("slices");
    }
    if ty.is_map() {
        return Some("maps");
    }

    if ty.is_ref() || ty.is_channel() {
        return None;
    }

    if matches!(ty, Type::Var { .. }) {
        return None;
    }

    if ty.is_unknown() {
        return (!definite_only).then_some("interface values");
    }

    if let Some(underlying) = store.underlying_type(ty) {
        return check_not_comparable_impl(
            env,
            store,
            &underlying,
            visiting,
            definite_only,
            comparable_parameter,
        );
    }

    if let Type::Parameter(parameter) = ty {
        if comparable_parameter(parameter) {
            return None;
        }
        return (!definite_only).then_some("type parameters");
    }

    if let Some(name) = ty.get_qualified_id()
        && let Some(definition) = store.get_definition(name)
    {
        if definition_reaches_itself(env, store, name) {
            return Some(RECURSIVE_TYPES);
        }

        if !visiting.insert(ty.clone()) {
            return Some(RECURSIVE_TYPES);
        }

        let type_args = ty.get_type_params().unwrap_or_default();
        let generics = match &definition.body {
            DefinitionBody::Struct { generics, .. } | DefinitionBody::Enum { generics, .. } => {
                generics.as_slice()
            }
            _ => &[],
        };
        let sub_map = generics
            .iter()
            .map(|g| g.name.clone())
            .zip(type_args.iter().cloned())
            .collect();

        match &definition.body {
            DefinitionBody::Struct { fields, .. } => {
                for f in fields {
                    let field_ty = substitute(&env.resolve(&f.ty), &sub_map);
                    if let Some(inner) = check_not_comparable_impl(
                        env,
                        store,
                        &field_ty,
                        visiting,
                        definite_only,
                        comparable_parameter,
                    ) {
                        return Some(nested_reason(
                            inner,
                            "a struct containing non-comparable fields",
                        ));
                    }
                }
            }
            DefinitionBody::Enum { variants, .. } => {
                for v in variants {
                    for f in v.fields.iter() {
                        let field_ty = substitute(&env.resolve(&f.ty), &sub_map);
                        if let Some(inner) = check_not_comparable_impl(
                            env,
                            store,
                            &field_ty,
                            visiting,
                            definite_only,
                            comparable_parameter,
                        ) {
                            return Some(nested_reason(
                                inner,
                                "an enum containing non-comparable fields",
                            ));
                        }
                    }
                }
            }
            DefinitionBody::Interface { .. } if !definite_only => {
                return Some("interface values");
            }
            _ => {}
        }

        visiting.remove(ty);
    }

    if let Type::Tuple(elems) = ty {
        for e in elems {
            if let Some(inner) = check_not_comparable_impl(
                env,
                store,
                &env.resolve(e),
                visiting,
                definite_only,
                comparable_parameter,
            ) {
                return Some(nested_reason(
                    inner,
                    "a tuple containing non-comparable elements",
                ));
            }
        }
    }

    // Arrays are comparable iff their element is (Go's rule).
    if let Type::Array { element, .. } = ty
        && let Some(inner) = check_not_comparable_impl(
            env,
            store,
            &env.resolve(element),
            visiting,
            definite_only,
            comparable_parameter,
        )
    {
        return Some(nested_reason(
            inner,
            "an array containing non-comparable elements",
        ));
    }

    None
}

/// Bounds the walk under non-uniform generic recursion, where instantiations never repeat.
const REACHES_DEPTH_LIMIT: usize = 256;

/// Whether a definition's value layout transitively contains itself.
fn definition_reaches_itself(env: &dyn Resolve, store: &Store, target: &str) -> bool {
    let Some(definition) = store.get_definition(target) else {
        return false;
    };
    let mut visited = FxHashSet::default();
    let mut field_reaches = |field_ty: &Type| {
        reaches_definition(env, store, &env.resolve(field_ty), target, &mut visited, 0)
    };
    match &definition.body {
        DefinitionBody::Struct { fields, .. } => fields.iter().any(|f| field_reaches(&f.ty)),
        DefinitionBody::Enum { variants, .. } => variants
            .iter()
            .flat_map(|v| v.fields.iter())
            .any(|f| field_reaches(&f.ty)),
        _ => false,
    }
}

fn reaches_definition(
    env: &dyn Resolve,
    store: &Store,
    ty: &Type,
    target: &str,
    visited: &mut FxHashSet<Type>,
    depth: usize,
) -> bool {
    if depth > REACHES_DEPTH_LIMIT {
        return false;
    }
    let resolved = store.peel_alias(ty);
    match &resolved {
        Type::Nominal { id, params, .. } => {
            if id.as_str() == target {
                return true;
            }
            if !visited.insert(resolved.clone()) {
                return false;
            }
            let field_types: Vec<(Type, &[Generic])> =
                match store.get_definition(id.as_str()).map(|d| &d.body) {
                    Some(DefinitionBody::Struct {
                        generics, fields, ..
                    }) => fields
                        .iter()
                        .map(|f| (f.ty.clone(), generics.as_slice()))
                        .collect(),
                    Some(DefinitionBody::Enum {
                        generics, variants, ..
                    }) => variants
                        .iter()
                        .flat_map(|v| v.fields.iter())
                        .map(|f| (f.ty.clone(), generics.as_slice()))
                        .collect(),
                    Some(_) => return false,
                    None => {
                        return params.iter().any(|param| {
                            reaches_definition(env, store, param, target, visited, depth + 1)
                        });
                    }
                };
            field_types.iter().any(|(field_ty, generics)| {
                let sub_map = generics
                    .iter()
                    .map(|g| g.name.clone())
                    .zip(params.iter().cloned())
                    .collect();
                let substituted = substitute(&env.resolve(field_ty), &sub_map);
                reaches_definition(env, store, &substituted, target, visited, depth + 1)
            })
        }
        Type::Tuple(elements) => elements.iter().any(|element| {
            reaches_definition(
                env,
                store,
                &env.resolve(element),
                target,
                visited,
                depth + 1,
            )
        }),
        _ => false,
    }
}

fn is_opaque_go_handle(store: &Store, ty: &Type) -> bool {
    let Some(id) = ty.get_qualified_id() else {
        return false;
    };
    if !is_go_import(id) {
        return false;
    }
    let Some(definition) = store.get_definition(id) else {
        return false;
    };
    definition.visibility == Visibility::Private
        && matches!(
            &definition.body,
            DefinitionBody::TypeAlias {
                alias: AliasKind::Opaque(Annotation::Opaque { .. }),
                ..
            }
        )
}

pub(crate) fn is_interface_or_unknown(store: &Store, ty: &Type) -> bool {
    let resolved = store.peel_alias(ty);
    resolved.is_unknown() || store.is_interface(&resolved)
}

/// The equality of two values of `ty` seen from `package`, where a bound in `generics` can give a type parameter an `equals`.
pub(crate) fn select_equality(
    store: &Store,
    ty: &Type,
    package: &str,
    generics: &[Generic],
) -> EqualityRecipe {
    let peeled = store.peel_alias(ty);
    let element = |element: Option<Type>| {
        let element = element?;
        let recipe = select_equality(store, &element, package, generics);
        (recipe != EqualityRecipe::Operator).then(|| {
            Box::new(ElementEquality {
                ty: element,
                recipe,
            })
        })
    };
    if peeled.is_ref() {
        return EqualityRecipe::Operator;
    }
    if peeled.is_slice() {
        return EqualityRecipe::Slice(element(peeled.inner()));
    }
    if peeled.is_map() {
        let value = peeled
            .as_compound()
            .and_then(|(_, arguments)| arguments.get(1).cloned());
        return EqualityRecipe::Map(element(value));
    }
    if let Type::Parameter(name) = &peeled {
        let declares_equals = generics
            .iter()
            .find(|generic| generic.name == *name)
            .and_then(Generic::resolved_bounds)
            .is_some_and(|mut bounds| {
                bounds.any(|bound| {
                    interface_bound_guarantees_equals(store, &store.peel_alias(bound), name)
                })
            });
        return if declares_equals {
            EqualityRecipe::Method { owner: None }
        } else {
            EqualityRecipe::Operator
        };
    }
    match peeled.nominal_id() {
        Some(id) if type_has_usable_equals(store, &peeled, package) => EqualityRecipe::Method {
            owner: Some(id.clone()),
        },
        _ => EqualityRecipe::Operator,
    }
}

pub(crate) fn type_has_usable_equals(store: &Store, ty: &Type, current_package: &str) -> bool {
    let resolved = store.peel_alias(ty);
    let Some(qualified) = resolved.get_qualified_id() else {
        return false;
    };
    store.equality_index.usable_from(qualified, current_package)
}

pub(crate) fn check_not_equatable(
    env: &dyn Resolve,
    store: &Store,
    ty: &Type,
    current_package: &str,
    equatable_param: &dyn Fn(&str) -> bool,
    comparable_param: &dyn Fn(&str) -> bool,
) -> Option<&'static str> {
    let resolved = store.peel_alias(&env.resolve(ty));

    if let Type::Parameter(name) = &resolved
        && equatable_param(name)
    {
        return None;
    }
    if type_has_usable_equals(store, &resolved, current_package) {
        return None;
    }

    let Some(reason) = check_not_comparable(env, store, &resolved) else {
        let id = resolved.get_qualified_id()?;
        return store
            .equality_index
            .is_ufcs_lowered_from(id, current_package)
            .then_some("a type whose `equals` is not a method");
    };

    match resolved.as_compound() {
        Some((CompoundKind::Slice, args)) => check_not_equatable(
            env,
            store,
            args.first()?,
            current_package,
            equatable_param,
            comparable_param,
        ),
        Some((CompoundKind::Map, args)) => {
            if map_key_not_comparable(env, store, args.first()?, comparable_param) {
                return None;
            }
            check_not_equatable(
                env,
                store,
                args.get(1)?,
                current_package,
                equatable_param,
                comparable_param,
            )
        }
        _ => Some(reason),
    }
}

fn map_key_not_comparable(
    env: &dyn Resolve,
    store: &Store,
    key: &Type,
    comparable_param: &dyn Fn(&str) -> bool,
) -> bool {
    let resolved = store.peel_alias(&env.resolve(key));
    check_not_comparable_with_bounds(env, store, &resolved, &mut |parameter| {
        comparable_param(parameter)
    })
    .is_some()
}

pub(crate) fn bound_implied(store: &Store, type_bounds: &[Type], method_bound: &Type) -> bool {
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
    let target = store.peel_alias(target);
    interface_instances(start, |id| store.get_definition(id))
        .into_iter()
        .any(|current| current.ty == target)
}

pub(crate) fn interface_bound_guarantees_equals(
    store: &Store,
    bound: &Type,
    param_name: &str,
) -> bool {
    interface_requirements(bound, |id| store.get_definition(id))
        .into_iter()
        .any(|requirement| {
            requirement.name == "equals"
                && requirement
                    .ty
                    .is_equals_bound_signature(param_name, |ty| store.peel_alias(ty))
        })
}
