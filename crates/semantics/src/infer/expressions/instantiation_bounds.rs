use syntax::ast::{Annotation, Expression, Generic, Span};
use syntax::types::Type;

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::call_effects::CallKind;

impl InferCtx<'_> {
    pub(crate) fn record_instantiation_obligations(&mut self, items: &[Expression]) {
        for item in items {
            self.visit_instantiations(item);
        }
    }

    fn visit_instantiations(&mut self, expression: &Expression) {
        match expression {
            Expression::Function {
                generics,
                return_type,
                ..
            } => {
                self.with_scope(|this| {
                    this.put_type_parameters_and_bounds_in_scope(generics);
                    this.scopes.set_fn_return_type(return_type.clone());
                    this.visit_children(expression);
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
                            self.sink
                                .delay_error("a lambda without a function type has no diagnostic"),
                        ),
                    },
                };
                self.with_scope(|this| {
                    this.scopes.mark_lambda_scope();
                    this.scopes.set_fn_return_type(return_type);
                    this.visit_children(expression);
                });
                return;
            }
            Expression::Task { .. } => {
                self.with_scope(|this| {
                    this.scopes.mark_lambda_scope();
                    this.scopes.set_fn_return_type(Type::unit());
                    this.visit_children(expression);
                });
                return;
            }
            Expression::ImplBlock { generics, ty, .. } => {
                let store = self.store;
                self.with_scope(|this| {
                    this.put_type_parameters_and_bounds_in_scope(generics);
                    if let Type::Nominal { id, .. } = ty
                        && this
                            .declarer()
                            .receiver_parameters_are_impl_generics(ty, generics)
                    {
                        this.declarer()
                            .put_receiver_type_bounds_in_scope(store, id, generics);
                    }
                    this.visit_children(expression);
                });
                return;
            }
            Expression::Call {
                expression: callee,
                ty,
                span,
                ..
            } => {
                self.record_tuple_struct_obligations(callee, ty, *span);
            }
            Expression::StructCall { name, ty, span, .. } => {
                self.record_struct_call_obligations(name, ty, *span);
            }
            Expression::Identifier {
                value, ty, span, ..
            } => {
                let store = self.store;
                if let Some(enum_id) = self.enum_of_variant(store, value) {
                    let constructed = match ty {
                        Type::Function(function) => function.return_type.as_ref(),
                        other => other,
                    };
                    if matches!(constructed, Type::Nominal { .. }) {
                        self.record_construction_obligations(&enum_id, constructed, *span);
                    }
                }
                self.record_contextless_function_value_obligations(value, ty, *span);
            }
            Expression::DotAccess {
                member, ty, span, ..
            } => {
                self.record_contextless_function_value_obligations(member, ty, *span);
            }
            _ => {}
        }
        self.visit_children(expression);
    }

    fn visit_children(&mut self, expression: &Expression) {
        expression.for_each_child(|child| {
            self.visit_instantiations(child);
        });
    }

    fn put_type_parameters_and_bounds_in_scope(&mut self, generics: &[Generic]) {
        self.put_type_parameters_in_scope(generics);
        for generic in generics {
            for bound in generic.resolved_bounds().into_iter().flatten() {
                self.scopes
                    .insert_parameter_bound(&generic.name, bound.clone());
            }
        }
    }

    fn record_tuple_struct_obligations(
        &mut self,
        callee: &Expression,
        return_type: &Type,
        span: Span,
    ) {
        if self.classify_call(callee) == CallKind::TupleStructConstructor
            && let Type::Nominal { id, .. } = self.store.unaliased(return_type).into_type()
        {
            let written_name = callee
                .unwrap_parens()
                .as_dotted_path()
                .unwrap_or_else(|| id.to_string());
            self.record_construction_obligations(&written_name, return_type, span);
        }
    }

    fn record_struct_call_obligations(&mut self, name: &str, ty: &Type, span: Span) {
        let store = self.store;
        let Type::Nominal { id, .. } = store.unaliased(ty).into_type() else {
            return;
        };
        let written_name = if store.variants_of(&id).is_some() {
            id.to_string()
        } else {
            name.to_string()
        };
        self.record_construction_obligations(&written_name, ty, span);
    }

    fn record_contextless_function_value_obligations(
        &mut self,
        written_name: &str,
        ty: &Type,
        span: Span,
    ) {
        if self.function_values_without_context.contains(&span) {
            self.record_function_value_obligations(written_name, ty, span);
        }
    }
}
