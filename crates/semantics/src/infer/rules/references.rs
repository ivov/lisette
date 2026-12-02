use syntax::EcoString;
use syntax::ast::{Expression, Span};
use syntax::program::prelude_constructor;
use syntax::types::{CompoundKind, Type};

use crate::infer::core::aliasing::{PlaceKey, place_key, render_place};
use crate::infer::core::context::InferCtx;
use crate::task::EnvResolve;

impl InferCtx<'_> {
    pub(crate) fn check_failure_propagation_in_subexpression(
        &mut self,
        inner: &Expression,
        span: Span,
    ) {
        if always_fails(inner) {
            self.sink
                .push(diagnostics::infer::failure_propagation_in_expression(span));
        }
    }

    pub(crate) fn check_reference_sibling_aliasing(&mut self, items: &[Expression]) {
        for item in items {
            self.walk_check_ref_aliasing(item);
        }
    }

    fn walk_check_ref_aliasing(&mut self, expression: &Expression) {
        match expression {
            Expression::Call {
                args,
                expression,
                spread,
                ..
            } => {
                let mut siblings: Vec<&Expression> = args.iter().collect();
                siblings.extend(spread.as_deref());
                self.check_sibling_reference_aliasing(&siblings);
                if let Some(spread) = spread.as_deref() {
                    self.walk_check_ref_aliasing(spread);
                }
                self.walk_check_ref_aliasing(expression);
                for arg in args {
                    self.walk_check_ref_aliasing(arg);
                }
            }
            Expression::Binary { .. }
            | Expression::Tuple { .. }
            | Expression::StructCall { .. }
            | Expression::IndexedAccess { .. }
            | Expression::Assignment { .. } => {
                let children = expression.children();
                self.check_sibling_reference_aliasing(&children);
                for child in children {
                    self.walk_check_ref_aliasing(child);
                }
            }
            _ => {
                expression.for_each_child(|child| {
                    self.walk_check_ref_aliasing(child);
                });
            }
        }
    }

    fn check_sibling_reference_aliasing(&mut self, siblings: &[&Expression]) {
        let accesses_per_sibling: Vec<_> = siblings
            .iter()
            .map(|sibling| {
                let mut accesses = PlaceAccesses::default();
                self.collect_accesses(sibling, false, false, &mut accesses);
                accesses
            })
            .collect();
        let mut previous: Vec<&PlaceAccess> = Vec::new();
        for sibling_accesses in &accesses_per_sibling {
            for read in &sibling_accesses.reads {
                if !sibling_accesses.references.iter().any(|reference| {
                    reference.grants_write && reference.place.overlaps(&read.place)
                }) && let Some(reference) = previous
                    .iter()
                    .find(|reference| reference.place.overlaps(&read.place))
                {
                    self.sink
                        .push(diagnostics::infer::reference_aliases_sibling(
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
        &self,
        expression: &Expression,
        grants_write: bool,
        inside_ref: bool,
        accesses: &mut PlaceAccesses,
    ) {
        let expression = expression.unwrap_parens();
        if let Some(place) = place_key(expression) {
            if !inside_ref {
                accesses.reads.push(PlaceAccess {
                    place,
                    name: render_place(expression).into(),
                    span: expression.get_span(),
                    grants_write: false,
                });
            }

            self.collect_place_indices(expression, accesses);
            return;
        }
        match expression {
            Expression::Reference {
                expression, span, ..
            } => {
                if let Some(place) = place_key(expression) {
                    accesses.references.push(PlaceAccess {
                        place,
                        name: render_place(expression).into(),
                        span: *span,
                        grants_write,
                    });
                }
                self.collect_accesses(expression, grants_write, true, accesses);
            }
            Expression::Call {
                expression: callee,
                args: arguments,
                spread,
                ..
            } => {
                self.collect_accesses(callee, false, false, accesses);
                let resolved = callee.get_type().resolve_in(&self.env);
                let function = self
                    .store
                    .resolve_to_function_type(&resolved)
                    .unwrap_or(resolved);
                for (index, argument) in arguments.iter().enumerate() {
                    self.collect_accesses(
                        argument,
                        self.argument_grants_write(&function, index),
                        false,
                        accesses,
                    );
                }
                if let Some(spread) = spread {
                    self.collect_accesses(
                        spread,
                        self.argument_grants_write(&function, arguments.len()),
                        false,
                        accesses,
                    );
                }
            }
            other => {
                for child in other.evaluation_children() {
                    self.collect_accesses(child, grants_write, false, accesses);
                }
            }
        }
    }

    fn collect_place_indices(&self, expression: &Expression, accesses: &mut PlaceAccesses) {
        match expression.unwrap_parens() {
            Expression::IndexedAccess {
                expression, index, ..
            } => {
                self.collect_place_indices(expression, accesses);
                self.collect_accesses(index, false, false, accesses);
            }
            Expression::DotAccess { expression, .. } | Expression::Unary { expression, .. } => {
                self.collect_place_indices(expression, accesses);
            }
            _ => {}
        }
    }

    fn argument_grants_write(&self, function: &Type, index: usize) -> bool {
        let Some(parameters) = function.get_function_params() else {
            return true;
        };
        let parameter = if index < parameters.len() {
            &parameters[index]
        } else {
            match parameters.last() {
                Some(last) if matches!(last.ty.as_compound(), Some((CompoundKind::VarArgs, _))) => {
                    last
                }
                _ => return true,
            }
        };
        self.store
            .parameter_grants_write(&parameter.ty.resolve_in(&self.env))
    }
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

pub(crate) fn always_fails(expression: &Expression) -> bool {
    let constructor = match expression {
        Expression::Call { expression, .. } => expression.as_ref(),
        expression => expression,
    };
    matches!(
        prelude_constructor(constructor),
        Some(("prelude.Option", "None") | ("prelude.Result", "Err"))
    )
}
