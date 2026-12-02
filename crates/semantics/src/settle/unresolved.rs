use crate::model::facts::deferred::{DeferredChecks, GenericBoundOrigin};
use diagnostics::LocalSink;
use rustc_hash::FxHashSet;
use syntax::ast::Expression;
use syntax::types::{CompoundKind, Symbol, Type, TypeVarId};

use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::types::bounds::bound_display_name;
use crate::types::zero::{self, MapZero};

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

pub(crate) fn mentions_type_variable(ty: &Type) -> bool {
    ty.is_variable() || ty.children().into_iter().any(mentions_type_variable)
}

pub(crate) fn report_deferred_checks(store: &Store, checks: &DeferredChecks, sink: &LocalSink) {
    let DeferredChecks {
        generic_calls,
        generic_bounds,
        empty_collections,
        empty_literals,
        slice_makes,
    } = checks;
    let mut reported_vars: FxHashSet<(String, TypeVarId)> = FxHashSet::default();
    let mut collected = Vec::new();
    let mut report_vars = |ty: &Type, package_id: &str| {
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
            && report_vars(&obligation.argument, &obligation.package_id)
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

    for check in generic_calls {
        if check.ty.has_unbound_variables() && report_vars(&check.ty, &check.package_id) {
            sink.push(diagnostics::infer::cannot_infer_type_argument(check.span));
        }
    }
    for check in empty_collections {
        if check.ty.has_unbound_variables() && report_vars(&check.ty, &check.package_id) {
            sink.push(diagnostics::infer::uninferred_binding(
                &check.name,
                check.span,
            ));
        }
    }
    let mut reported_literal_spans = FxHashSet::default();
    for check in empty_literals {
        if !check.ty.has_unbound_variables() {
            continue;
        }
        let mut literal_vars = Vec::new();
        check.ty.collect_unbound_variables(&mut literal_vars);
        if literal_vars
            .iter()
            .any(|v| reported_vars.contains(&(check.package_id.clone(), *v)))
        {
            continue;
        }
        if reported_literal_spans.insert(check.span) {
            sink.push(diagnostics::infer::empty_slice_no_element_type(check.span));
        }
    }
    for check in slice_makes {
        let slice_ty = store.unaliased(&check.ty).into_type();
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
            &check.package_id,
            MapZero::Built,
            &check.param_bounds,
        ) {
            sink.push(diagnostics::infer::slice_make_no_zero(
                &no_zero.leaf_ty.stringify(),
                no_zero.hidden_go_state(),
                matches!(*no_zero.leaf_ty, Type::Parameter(_)),
                check.span,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::facts::deferred::EmptyLiteralCheck;
    use crate::model::facts::deferred::GenericCallCheck;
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
        let mut checks = DeferredChecks::default();
        checks.generic_calls.push(GenericCallCheck {
            ty: unbound_slice(5),
            span: Span::new(0, 0, 10),
            package_id: call_package.to_string(),
        });
        checks.empty_literals.push(EmptyLiteralCheck {
            ty: unbound_slice(5),
            span: Span::new(1, 4, 2),
            package_id: literal_package.to_string(),
        });
        let sink = LocalSink::new();
        report_deferred_checks(&Store::new(), &checks, &sink);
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
