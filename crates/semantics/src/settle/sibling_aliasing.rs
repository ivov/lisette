use syntax::EcoString;
use syntax::ast::{Expression, Span};
use syntax::types::{CompoundKind, Type, parameter_grants_write};

use crate::infer::core::aliasing::{PlaceKey, render_place};
use crate::infer::core::context::InferCtx;
use crate::task::EnvResolve;

pub(crate) fn check_reference_sibling_aliasing(ctx: &InferCtx<'_>, items: &[Expression]) {
    for item in items {
        walk_check_ref_aliasing(ctx, item);
    }
}

fn walk_check_ref_aliasing(ctx: &InferCtx<'_>, expression: &Expression) {
    match expression {
        Expression::Call {
            args,
            expression,
            spread,
            ..
        } => {
            let mut siblings: Vec<&Expression> = args.iter().collect();
            siblings.extend(spread.as_deref());
            check_sibling_reference_aliasing(ctx, &siblings);
            if let Some(spread) = spread.as_deref() {
                walk_check_ref_aliasing(ctx, spread);
            }
            walk_check_ref_aliasing(ctx, expression);
            for arg in args {
                walk_check_ref_aliasing(ctx, arg);
            }
        }
        Expression::Binary { .. }
        | Expression::Tuple { .. }
        | Expression::StructCall { .. }
        | Expression::IndexedAccess { .. }
        | Expression::Assignment { .. } => {
            let children = expression.children();
            check_sibling_reference_aliasing(ctx, &children);
            for child in children {
                walk_check_ref_aliasing(ctx, child);
            }
        }
        _ => {
            expression.for_each_child(|child| {
                walk_check_ref_aliasing(ctx, child);
            });
        }
    }
}

fn check_sibling_reference_aliasing(ctx: &InferCtx<'_>, siblings: &[&Expression]) {
    let accesses_per_sibling: Vec<_> = siblings
        .iter()
        .map(|sibling| {
            let mut accesses = PlaceAccesses::default();
            collect_accesses(ctx, sibling, false, false, &mut accesses);
            accesses
        })
        .collect();
    let mut previous: Vec<&PlaceAccess> = Vec::new();
    for sibling_accesses in &accesses_per_sibling {
        for read in &sibling_accesses.reads {
            if !sibling_accesses
                .references
                .iter()
                .any(|reference| reference.grants_write && reference.place.overlaps(&read.place))
                && let Some(reference) = previous
                    .iter()
                    .find(|reference| reference.place.overlaps(&read.place))
            {
                ctx.sink.push(diagnostics::infer::reference_aliases_sibling(
                    reference.span,
                    read.span,
                    &reference.name,
                    &read.name,
                ));
                return;
            }
        }

        previous.extend(
            sibling_accesses
                .references
                .iter()
                .filter(|reference| reference.grants_write),
        );
    }
}

fn collect_accesses(
    ctx: &InferCtx<'_>,
    expression: &Expression,
    grants_write: bool,
    inside_ref: bool,
    accesses: &mut PlaceAccesses,
) {
    let expression = expression.unwrap_parens();
    if let Some(place) = ctx.place_key(expression) {
        if !inside_ref {
            accesses.reads.push(PlaceAccess {
                place,
                name: render_place(expression).into(),
                span: expression.get_span(),
                grants_write: false,
            });
        }

        collect_place_indices(ctx, expression, accesses);
        return;
    }
    match expression {
        Expression::Reference {
            expression, span, ..
        } => {
            if let Some(place) = ctx.place_key(expression) {
                accesses.references.push(PlaceAccess {
                    place,
                    name: render_place(expression).into(),
                    span: *span,
                    grants_write,
                });
            }
            collect_accesses(ctx, expression, grants_write, true, accesses);
        }
        Expression::Call {
            expression: callee,
            args: arguments,
            spread,
            ..
        } => {
            collect_accesses(ctx, callee, false, false, accesses);
            let resolved = callee.get_type().resolve_in(&ctx.env);
            let function = ctx
                .store
                .resolve_to_function_type(&resolved)
                .unwrap_or(resolved);
            for (index, argument) in arguments.iter().enumerate() {
                collect_accesses(
                    ctx,
                    argument,
                    argument_grants_write(ctx, &function, index),
                    false,
                    accesses,
                );
            }
            if let Some(spread) = spread {
                collect_accesses(
                    ctx,
                    spread,
                    argument_grants_write(ctx, &function, arguments.len()),
                    false,
                    accesses,
                );
            }
        }
        other => {
            for child in other.evaluation_children() {
                collect_accesses(ctx, child, grants_write, false, accesses);
            }
        }
    }
}

fn collect_place_indices(
    ctx: &InferCtx<'_>,
    expression: &Expression,
    accesses: &mut PlaceAccesses,
) {
    match expression.unwrap_parens() {
        Expression::IndexedAccess {
            expression, index, ..
        } => {
            collect_place_indices(ctx, expression, accesses);
            collect_accesses(ctx, index, false, false, accesses);
        }
        Expression::DotAccess { expression, .. } | Expression::Unary { expression, .. } => {
            collect_place_indices(ctx, expression, accesses);
        }
        _ => {}
    }
}

fn argument_grants_write(ctx: &InferCtx<'_>, function: &Type, index: usize) -> bool {
    let Some(parameters) = function.get_function_params() else {
        return true;
    };
    let parameter = if index < parameters.len() {
        &parameters[index]
    } else {
        match parameters.last() {
            Some(last)
                if last.ty.as_compound().map(|(kind, _)| kind) == Some(CompoundKind::VarArgs) =>
            {
                last
            }
            _ => return true,
        }
    };

    parameter_grants_write(&parameter.ty.resolve_in(&ctx.env))
}

struct PlaceAccess {
    grants_write: bool,
    place: PlaceKey,
    name: EcoString,
    span: Span,
}

#[derive(Default)]
struct PlaceAccesses {
    references: Vec<PlaceAccess>,
    reads: Vec<PlaceAccess>,
}
