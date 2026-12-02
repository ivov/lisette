use syntax::ast::{Annotation, Expression, Generic, Span};
use syntax::types::Type;

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::call_effects::CallKind;

pub(crate) fn record_instantiation_obligations(ctx: &mut InferCtx<'_>, items: &[Expression]) {
    for item in items {
        visit_instantiations(ctx, item);
    }
}

fn visit_instantiations(ctx: &mut InferCtx<'_>, expression: &Expression) {
    match expression {
        Expression::Function {
            generics,
            return_type,
            ..
        } => {
            ctx.with_scope(|ctx| {
                put_type_parameters_and_bounds_in_scope(ctx, generics);
                ctx.scopes.set_fn_return_type(return_type.clone());
                visit_children(ctx, expression);
            });
            return;
        }
        Expression::Lambda {
            ty,
            return_annotation,
            ..
        } => {
            let return_type = match return_annotation {
                Annotation::Unknown => Type::unit(),
                _ => match ty {
                    Type::Function(function) => (*function.return_type).clone(),
                    Type::Error(reported) => Type::Error(*reported),
                    _ => Type::Error(
                        ctx.sink
                            .delay_error("a lambda without a function type has no diagnostic"),
                    ),
                },
            };
            ctx.with_scope(|ctx| {
                ctx.scopes.mark_lambda_scope();
                ctx.scopes.set_fn_return_type(return_type);
                visit_children(ctx, expression);
            });
            return;
        }
        Expression::Task { .. } => {
            ctx.with_scope(|ctx| {
                ctx.scopes.mark_lambda_scope();
                ctx.scopes.set_fn_return_type(Type::unit());
                visit_children(ctx, expression);
            });
            return;
        }
        Expression::ImplBlock { generics, ty, .. } => {
            let store = ctx.store;
            ctx.with_scope(|ctx| {
                put_type_parameters_and_bounds_in_scope(ctx, generics);
                if let Type::Nominal { id, .. } = ty
                    && ctx
                        .declarer()
                        .receiver_parameters_are_impl_generics(ty, generics)
                {
                    ctx.declarer()
                        .put_receiver_type_bounds_in_scope(store, id, generics);
                }
                visit_children(ctx, expression);
            });
            return;
        }
        Expression::Call {
            expression: callee,
            ty,
            span,
            ..
        } => {
            record_tuple_struct_obligations(ctx, callee, ty, *span);
        }
        Expression::StructCall { name, ty, span, .. } => {
            record_struct_call_obligations(ctx, name, ty, *span);
        }
        Expression::Identifier {
            value, ty, span, ..
        } => {
            let store = ctx.store;
            if let Some(enum_id) = ctx.enum_of_variant(store, value) {
                let constructed = match ty {
                    Type::Function(function) => function.return_type.as_ref(),
                    other => other,
                };
                if matches!(constructed, Type::Nominal { .. }) {
                    ctx.record_construction_obligations(&enum_id, constructed, *span);
                }
            }
            record_contextless_function_value_obligations(ctx, value, ty, *span);
        }
        Expression::DotAccess {
            member, ty, span, ..
        } => {
            record_contextless_function_value_obligations(ctx, member, ty, *span);
        }
        _ => {}
    }
    visit_children(ctx, expression);
}

fn visit_children(ctx: &mut InferCtx<'_>, expression: &Expression) {
    expression.for_each_child(|child| {
        visit_instantiations(ctx, child);
    });
}

fn put_type_parameters_and_bounds_in_scope(ctx: &mut InferCtx<'_>, generics: &[Generic]) {
    ctx.put_type_parameters_in_scope(generics);
    for generic in generics {
        for bound in generic.resolved_bounds().into_iter().flatten() {
            ctx.scopes
                .insert_parameter_bound(&generic.name, bound.clone());
        }
    }
}

fn record_tuple_struct_obligations(
    ctx: &mut InferCtx<'_>,
    callee: &Expression,
    return_type: &Type,
    span: Span,
) {
    if ctx.classify_call(callee) == CallKind::TupleStructConstructor
        && let Type::Nominal { id, .. } = ctx.store.unaliased(return_type).into_type()
    {
        let written_name = callee
            .unwrap_parens()
            .as_dotted_path()
            .unwrap_or_else(|| id.to_string());
        ctx.record_construction_obligations(&written_name, return_type, span);
    }
}

fn record_struct_call_obligations(ctx: &mut InferCtx<'_>, name: &str, ty: &Type, span: Span) {
    let store = ctx.store;
    let Type::Nominal { id, .. } = store.unaliased(ty).into_type() else {
        return;
    };
    let written_name = if store.variants_of(&id).is_some() {
        id.to_string()
    } else {
        name.to_string()
    };
    ctx.record_construction_obligations(&written_name, ty, span);
}

fn record_contextless_function_value_obligations(
    ctx: &mut InferCtx<'_>,
    written_name: &str,
    ty: &Type,
    span: Span,
) {
    if ctx.function_values_without_context.contains(&span) {
        ctx.record_function_value_obligations(written_name, ty, span);
    }
}
