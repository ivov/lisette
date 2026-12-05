use crate::model::store::Store;
use crate::types::relate::identical;
use diagnostics::Fix;
use syntax::ast::{Expression, IdentifierResolution, Pattern};
use syntax::program::{CallOperation, DotAccessResolution};
use syntax::types::{Type, TypeKind};

use super::helpers::lambda_is_annotated;
use crate::inspect::walk::{ClaimKind, FileVisitState};
use crate::settle::freeze::FrozenFacts;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let Expression::Lambda {
        params,
        body,
        span,
        ty: lambda_ty,
        ..
    } = expression
    else {
        return;
    };

    if state.is_claimed(ClaimKind::RedundantClosure, span) {
        return;
    }

    let call = sole_body_expression(body);
    let Expression::Call {
        expression: callee,
        args,
        spread,
        type_arguments,
        ..
    } = call
    else {
        return;
    };

    if !matches!(
        state.facts.selections().call_operation(call),
        Some(CallOperation::Function | CallOperation::BoundMethod { .. })
    ) || spread.is_some()
        || !type_arguments.is_empty()
        || args.len() != params.len()
    {
        return;
    }

    let mut param_names = Vec::with_capacity(params.len());
    for (param, arg) in params.iter().zip(args) {
        let Pattern::Identifier { identifier, .. } = &param.pattern else {
            return;
        };
        let Expression::Identifier { value, .. } = arg.unwrap_parens() else {
            return;
        };
        if identifier.as_str() != value.as_str() {
            return;
        }
        param_names.push(identifier.as_str());
    }

    let callee = callee.unwrap_parens();
    let callee_ty = callee.get_type();

    if !signatures_match(state.store, lambda_ty, &callee_ty) {
        return;
    }

    let Some(callee_name) = hoistable_callee_name(callee, &callee_ty, &param_names, state.facts)
    else {
        return;
    };

    let mut diagnostic = diagnostics::lint::redundant_closure(span, &callee_name);
    if !lambda_is_annotated(expression) {
        diagnostic = diagnostic.with_fix(Fix::replace_with(*span, callee_name));
    }
    state.sink.push(diagnostic);
}

fn signatures_match(store: &Store, lambda_ty: &Type, callee_ty: &Type) -> bool {
    let (lambda_positions, callee_positions) = (
        lambda_ty.unwrap_forall().children(),
        callee_ty.unwrap_forall().children(),
    );

    lambda_positions.len() == callee_positions.len()
        && lambda_positions
            .zip(callee_positions)
            .all(|(closure_ty, callee_ty)| {
                identical(store, closure_ty, callee_ty)
                    || is_type_variable_or_parameter(closure_ty)
                    || is_type_variable_or_parameter(callee_ty)
            })
}

fn is_type_variable_or_parameter(ty: &Type) -> bool {
    matches!(ty.kind(), TypeKind::Var { .. } | TypeKind::Parameter(_))
}

fn sole_body_expression(body: &Expression) -> &Expression {
    match body.unwrap_parens() {
        Expression::Block { items, .. } if items.len() == 1 => items[0].unwrap_parens(),
        other => other,
    }
}

fn hoistable_callee_name(
    callee: &Expression,
    callee_ty: &Type,
    param_names: &[&str],
    facts: &FrozenFacts,
) -> Option<String> {
    if callee_ty.get_function_params().is_some_and(|params| {
        params
            .iter()
            .any(|param| param.ty.contains_write_permission())
    }) {
        return None;
    }
    match callee {
        Expression::Identifier {
            value, resolution, ..
        } => {
            if param_names.contains(&value.as_str()) {
                return None;
            }
            if let IdentifierResolution::Binding(id) = resolution {
                match facts.bindings().get(id) {
                    Some(binding) if !binding.kind.is_mutable() => {}
                    _ => return None,
                }
            }
            Some(value.to_string())
        }
        Expression::DotAccess {
            expression: base,
            member,
            resolution: DotAccessResolution::PackageMember { .. },
            ..
        } => {
            let Expression::Identifier { value: base, .. } = base.unwrap_parens() else {
                return None;
            };
            Some(format!("{base}.{member}"))
        }
        _ => None,
    }
}
