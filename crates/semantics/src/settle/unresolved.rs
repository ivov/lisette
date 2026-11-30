use rustc_hash::FxHashSet;
use syntax::ast::Expression;
use syntax::types::{Symbol, Type, TypeVarId};

use crate::infer::core::context::InferCtx;
use crate::model::facts::GenericBoundOrigin;
use crate::model::store::Store;
use crate::task::EnvResolve;

pub(crate) fn variables_reported_by_deferred_pass(ctx: &InferCtx<'_>) -> FxHashSet<TypeVarId> {
    let package_id = ctx.cursor.package_id();
    let deferred = ctx.facts.deferred_checks();
    let bounds = deferred
        .generic_bounds
        .iter()
        .filter(|obligation| {
            obligation.package_id == package_id
                && !matches!(
                    obligation.origin,
                    GenericBoundOrigin::FunctionReference { is_call: true, .. }
                )
        })
        .map(|obligation| &obligation.argument);
    let calls = deferred
        .generic_calls
        .iter()
        .filter(|check| check.package_id == package_id)
        .map(|check| &check.ty);
    let collections = deferred
        .empty_collections
        .iter()
        .filter(|check| check.package_id == package_id)
        .map(|check| &check.ty);
    let literals = deferred
        .empty_literals
        .iter()
        .filter(|check| check.package_id == package_id)
        .map(|check| &check.ty);
    let mut variables = Vec::new();
    for ty in bounds.chain(calls).chain(collections).chain(literals) {
        ty.resolve_in(&ctx.env)
            .collect_unbound_variables(&mut variables);
    }
    variables.into_iter().collect()
}

pub(crate) fn settle_constant_types(store: &mut Store, package_id: &str, items: &[Expression]) {
    let settled: Vec<(Symbol, Type)> = items
        .iter()
        .filter_map(|item| {
            let Expression::Const { identifier, ty, .. } = item else {
                return None;
            };
            let name = Symbol::from_parts(package_id, identifier);
            store
                .get_definition(name.as_str())
                .is_some_and(|definition| definition.ty.is_variable())
                .then(|| (name, ty.clone()))
        })
        .collect();
    let Some(package) = store.edit_package(package_id) else {
        return;
    };
    for (name, ty) in settled {
        if let Some(definition) = package.definitions.get_mut(name.as_str()) {
            definition.ty = ty;
        }
    }
}

pub(crate) fn first_unresolved_definition<'a>(
    store: &'a Store,
    package_id: &str,
) -> Option<&'a str> {
    store
        .get_package(package_id)?
        .definitions
        .iter()
        .find(|(_, definition)| mentions_type_variable(&definition.ty))
        .map(|(name, _)| name.as_str())
}

fn mentions_type_variable(ty: &Type) -> bool {
    ty.is_variable() || ty.children().into_iter().any(mentions_type_variable)
}
