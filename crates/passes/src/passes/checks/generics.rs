//! Hard errors over generic-parameter shapes.

use diagnostics::LocalSink;
use syntax::ast::{Expression, Span};
use syntax::types::Type;

pub(crate) fn run(typed_ast: &[Expression], sink: &LocalSink) {
    for item in typed_ast {
        visit_expression(item, sink);
    }
}

fn visit_expression(expression: &Expression, sink: &LocalSink) {
    if let Expression::Call {
        expression: callee,
        span,
        ..
    } = expression
    {
        let callee_ty = callee.get_type();
        if !callee_ty.get_bounds().is_empty() {
            check_unconstrained_bounded(&callee_ty, callee_name(callee).as_deref(), span, sink);
        }
    }

    expression.for_each_child(|child| {
        visit_expression(child, sink);
    });
}

/// The callee as written, so the suggested type argument pastes back.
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

fn check_unconstrained_bounded(
    callee_ty: &Type,
    callee: Option<&str>,
    span: &Span,
    sink: &LocalSink,
) {
    let signature = callee_ty.as_function_type();
    let example_args = match signature {
        Some(f) if f.params.is_empty() => "()",
        _ => "(...)",
    };
    let example = format!("{}<SomeType>{example_args}", callee.unwrap_or("f"));
    for bound in callee_ty.get_bounds() {
        if !matches!(&bound.generic, Type::Var { .. }) {
            continue;
        }
        // Absent from the signature, no call could ever pin the parameter down.
        let in_signature = signature.is_some_and(|f| {
            f.params.iter().any(|p| p.ty.contains_type(&bound.generic))
                || f.return_type.contains_type(&bound.generic)
        });
        sink.push(diagnostics::infer::unconstrained_type_param(
            &bound.param_name,
            &example,
            in_signature,
            *span,
        ));
    }
}
