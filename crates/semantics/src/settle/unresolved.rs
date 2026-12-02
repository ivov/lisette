use crate::model::facts::obligations::{
    GenericBoundOrigin, PackageObligations, SliceMakeObligation,
};
use diagnostics::LocalSink;
use rustc_hash::FxHashSet;
use syntax::ast::Expression;
use syntax::types::{CompoundKind, Symbol, Type, TypeVarId};

use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::types::bounds::bound_display_name;
use crate::types::zero::{self, MapZero};

pub(crate) fn variables_reported_as_uninferred(ctx: &InferCtx<'_>) -> FxHashSet<TypeVarId> {
    let package_id = ctx.cursor.package_id();
    let obligations = ctx.facts.package_obligations();
    let bounds = obligations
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
    let calls = obligations
        .generic_calls
        .iter()
        .filter(|obligation| obligation.package_id == package_id)
        .map(|obligation| &obligation.ty);
    let collections = obligations
        .empty_collections
        .iter()
        .filter(|obligation| obligation.package_id == package_id)
        .map(|obligation| &obligation.ty);
    let literals = obligations
        .empty_slice_literals
        .iter()
        .filter(|obligation| obligation.package_id == package_id)
        .map(|obligation| &obligation.ty);
    let mut variables = Vec::new();
    for ty in bounds.chain(calls).chain(collections).chain(literals) {
        ty.resolve_in(&ctx.env)
            .collect_unbound_variables(&mut variables);
    }
    variables.into_iter().collect()
}

pub(crate) fn copy_constant_types_to_definitions(
    store: &mut Store,
    package_id: &str,
    items: &[Expression],
) {
    let inferred_types: Vec<(Symbol, Type)> = items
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
    for (name, ty) in inferred_types {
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

pub(crate) fn mentions_type_variable(ty: &Type) -> bool {
    ty.is_variable() || ty.children().into_iter().any(mentions_type_variable)
}

pub(crate) fn report_failed_package_obligations(
    store: &Store,
    checks: &PackageObligations,
    sink: &LocalSink,
) {
    let PackageObligations {
        generic_calls,
        generic_bounds,
        empty_collections,
        empty_slice_literals,
        slice_makes,
    } = checks;
    let mut reported_vars: FxHashSet<(String, TypeVarId)> = FxHashSet::default();
    let mut collected = Vec::new();
    let mut record_new_variables = |ty: &Type, package_id: &str| {
        collected.clear();
        ty.collect_unbound_variables(&mut collected);
        let mut is_new = false;
        for var in &collected {
            is_new |= reported_vars.insert((package_id.to_string(), *var));
        }
        is_new
    };
    for obligation in generic_bounds {
        if obligation.argument.has_unbound_variables()
            && record_new_variables(&obligation.argument, &obligation.package_id)
        {
            let required_name = bound_display_name(store, &obligation.required);
            let diagnostic = match &obligation.origin {
                GenericBoundOrigin::FunctionReference { is_call: true, .. }
                | GenericBoundOrigin::Written { .. } => continue,
                GenericBoundOrigin::FunctionReference { name, .. } => {
                    diagnostics::infer::cannot_infer_bounded_function_reference(
                        name,
                        &obligation.param_name,
                        &required_name,
                        obligation.span,
                    )
                }
                GenericBoundOrigin::Construction { name, .. } => {
                    diagnostics::infer::cannot_infer_struct_type_argument(
                        name,
                        &obligation.param_name,
                        &required_name,
                        obligation.span,
                    )
                }
            };
            sink.push(diagnostic);
        }
    }

    for obligation in generic_calls {
        if obligation.ty.has_unbound_variables()
            && record_new_variables(&obligation.ty, &obligation.package_id)
        {
            sink.push(diagnostics::infer::cannot_infer_type_argument(
                obligation.span,
            ));
        }
    }
    for obligation in empty_collections {
        if obligation.ty.has_unbound_variables()
            && record_new_variables(&obligation.ty, &obligation.package_id)
        {
            sink.push(diagnostics::infer::uninferred_binding(
                &obligation.name,
                obligation.span,
            ));
        }
    }
    let mut reported_literal_spans = FxHashSet::default();
    for obligation in empty_slice_literals {
        if !obligation.ty.has_unbound_variables() {
            continue;
        }
        let mut literal_vars = Vec::new();
        obligation.ty.collect_unbound_variables(&mut literal_vars);
        if literal_vars
            .iter()
            .any(|v| reported_vars.contains(&(obligation.package_id.clone(), *v)))
        {
            continue;
        }
        if reported_literal_spans.insert(obligation.span) {
            sink.push(diagnostics::infer::empty_slice_no_element_type(
                obligation.span,
            ));
        }
    }
    report_slice_makes_without_zero(store, slice_makes, sink);
}

fn report_slice_makes_without_zero(
    store: &Store,
    slice_makes: &[SliceMakeObligation],
    sink: &LocalSink,
) {
    for obligation in slice_makes {
        let slice_ty = store.unaliased(&obligation.ty).into_type();
        let Some((CompoundKind::Slice, args)) = slice_ty.as_compound() else {
            continue;
        };
        let Some(element_ty) = args.first() else {
            continue;
        };
        if element_ty.is_error() || element_ty.is_variable() {
            continue;
        }
        if let Err(no_zero) = zero::has_zero_in_scope(
            store,
            element_ty,
            &obligation.package_id,
            MapZero::Built,
            &obligation.param_bounds,
        ) {
            sink.push(diagnostics::infer::slice_make_no_zero(
                &no_zero.leaf_ty.stringify(),
                no_zero.hidden_go_state(),
                matches!(*no_zero.leaf_ty, Type::Parameter(_)),
                obligation.span,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::facts::obligations::EmptySliceLiteralObligation;
    use crate::model::facts::obligations::GenericCallObligation;
    use syntax::ast::Span;
    use syntax::types::{CompoundKind, Type};

    fn unbound_slice(id: u32) -> Type {
        Type::Compound {
            kind: CompoundKind::Slice,
            writable: false,
            args: vec![Type::Var {
                id: TypeVarId::new(id),
                hint: Some("T".into()),
            }]
            .into(),
        }
    }

    fn run_checks(call_package: &str, literal_package: &str) -> Vec<String> {
        let mut checks = PackageObligations::default();
        checks.generic_calls.push(GenericCallObligation {
            ty: unbound_slice(5),
            span: Span::new(0, 0, 10),
            package_id: call_package.to_string(),
        });
        checks
            .empty_slice_literals
            .push(EmptySliceLiteralObligation {
                ty: unbound_slice(5),
                span: Span::new(1, 4, 2),
                package_id: literal_package.to_string(),
            });
        let sink = LocalSink::new();
        report_failed_package_obligations(&Store::new(), &checks, &sink);
        sink.into_diagnostics()
            .iter()
            .filter_map(|d| d.code_str().map(str::to_string))
            .collect()
    }

    #[test]
    fn same_package_shared_var_suppresses_literal() {
        assert_eq!(run_checks("a", "a"), vec!["infer.missing_type_argument"]);
    }

    #[test]
    fn same_var_id_across_packages_does_not_suppress() {
        assert_eq!(
            run_checks("a", "b"),
            vec![
                "infer.missing_type_argument",
                "infer.empty_slice_no_element_type"
            ]
        );
    }
}
