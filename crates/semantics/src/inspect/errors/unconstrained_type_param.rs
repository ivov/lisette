use diagnostics::LocalSink;
use syntax::ast::{Expression, Span};
use syntax::types::{Type, TypeKind};

use crate::inspect::walk::FileVisitState;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    if let Expression::Call {
        expression: callee,
        span,
        ..
    } = expression
    {
        let callee_ty = callee.get_type();
        if !callee_ty.get_bounds().is_empty() {
            check_unconstrained_type_params(
                &callee_ty,
                callee_name(callee).as_deref(),
                span,
                state.sink,
            );
        }
    }
}

fn callee_name(callee: &Expression) -> Option<String> {
    match callee.unwrap_parens() {
        Expression::Identifier { value, .. } => Some(value.to_string()),
        Expression::DotAccess {
            expression, member, ..
        } => Some(match expression.get_var_name() {
            Some(base) => format!("{base}.{member}"),
            None => member.to_string(),
        }),
        _ => None,
    }
}

fn check_unconstrained_type_params(
    callee_ty: &Type,
    callee_name: Option<&str>,
    span: &Span,
    sink: &LocalSink,
) {
    let signature = callee_ty.as_function_type();
    let example_args = match signature {
        Some(f) if f.params.is_empty() => "()",
        _ => "(...)",
    };
    let example = format!("{}<SomeType>{example_args}", callee_name.unwrap_or("f"));
    for bound in callee_ty.get_bounds() {
        if !matches!(bound.generic.kind(), TypeKind::Var { .. }) {
            continue;
        }
        let in_signature = signature.is_some_and(|function| {
            function
                .params
                .iter()
                .any(|p| p.ty.contains_type(&bound.generic))
                || function.return_type.contains_type(&bound.generic)
        });

        sink.push(diagnostics::infer::unconstrained_type_param(
            &bound.param_name,
            &example,
            in_signature,
            *span,
        ));
    }
}
