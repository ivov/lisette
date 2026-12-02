use ecow::EcoString;
use syntax::ast::{Annotation, Expression, Generic, ParentInterface, Span};
use syntax::program::Definition;
use syntax::types::Type;

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::patterns::clear_bindings;

impl InferCtx<'_> {
    pub(super) fn infer_impl_block(
        &mut self,
        annotation: Annotation,
        methods: Vec<Expression>,
        receiver_name: EcoString,
        generics: Vec<Generic>,
        span: Span,
    ) -> Expression {
        let store = self.store;
        let (generics, impl_ty, new_methods) = self.with_scope(|this| {
            this.put_type_parameters_in_scope(&generics);
            let generics = this
                .declarer()
                .with_converted_generic_bounds(store, generics, &span);

            this.declarer()
                .recover_undeclared_impl_type_parameters(&annotation);
            let impl_ty = this
                .declarer()
                .convert_receiver_to_type(store, &annotation, &span);

            if let Type::Nominal { id, .. } = &impl_ty
                && this
                    .declarer()
                    .receiver_parameters_are_impl_generics(&impl_ty, &generics)
            {
                let receiver_qualified = id.clone();
                this.declarer().put_receiver_type_bounds_in_scope(
                    store,
                    &receiver_qualified,
                    &generics,
                );
            }

            let receiver_ty = if let Type::Nominal { id, .. } = &impl_ty
                && let Some(ctor_ty) = store
                    .get_definition(id)
                    .and_then(Definition::constructor_type)
            {
                ctor_ty
            } else if generics.is_empty() {
                impl_ty.clone()
            } else {
                Type::Forall {
                    vars: generics.iter().map(|g| g.name.clone()).collect(),
                    body: Box::new(impl_ty.clone()),
                }
            };
            this.scopes
                .current_mut()
                .insert_value(receiver_name.to_string(), receiver_ty);

            this.scopes.set_impl_receiver_type(impl_ty.clone());

            let new_methods = methods
                .into_iter()
                .map(|method| {
                    let method_ty = this.new_type_var();
                    this.infer_expression(method, &method_ty)
                })
                .collect();
            (generics, impl_ty, new_methods)
        });

        let id = self.fresh_expression_id();
        let receiver_generics = self.store.receiver_generic_bounds(&impl_ty);
        self.facts.add_receiver_generics(id, receiver_generics);
        Expression::ImplBlock {
            id,
            annotation,
            ty: impl_ty,
            receiver_name,
            methods: new_methods,
            generics,
            span,
        }
    }

    pub(super) fn infer_interface(&mut self, expression: Expression) -> Expression {
        let store = self.store;
        let Expression::Interface {
            doc,
            attributes,
            name,
            name_span,
            generics,
            method_signatures,
            parents,
            visibility,
            span,
            ..
        } = expression
        else {
            unreachable!()
        };

        let (generics, new_method_signatures, new_parents) = self.with_scope(|this| {
            this.put_type_parameters_in_scope(&generics);
            let generics = this
                .declarer()
                .with_converted_generic_bounds(store, generics, &span);

            let mut new_method_signatures: Vec<Expression> = this.with_temporary_bindings(|this| {
                method_signatures
                    .into_iter()
                    .map(|method_signature| {
                        let signature_ty = this.new_type_var();
                        this.infer_expression(method_signature, &signature_ty)
                    })
                    .collect()
            });
            for signature in &mut new_method_signatures {
                if let Expression::Function { params, .. } = signature {
                    params
                        .iter_mut()
                        .for_each(|param| clear_bindings(&mut param.pattern));
                }
            }

            let new_parents = parents
                .into_iter()
                .map(|parent| {
                    let parent_ty = this.without_diagnostics(|this| {
                        this.declarer()
                            .convert_to_type(store, &parent.annotation, &parent.span)
                    });
                    this.check_interface_parent(&parent_ty, parent.span);
                    ParentInterface {
                        annotation: parent.annotation,
                        span: parent.span,
                        ty: parent_ty,
                    }
                })
                .collect();
            (generics, new_method_signatures, new_parents)
        });

        Expression::Interface {
            id: self.fresh_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            method_signatures: new_method_signatures,
            parents: new_parents,
            span,
            visibility,
        }
    }

    fn check_interface_parent(&mut self, parent_ty: &Type, span: Span) {
        if parent_ty.is_error() {
            return;
        }
        let (core, _) = self.store.peel_refs_and_aliases(parent_ty);
        if self.store.is_interface(&core) {
            return;
        }
        self.sink.push(diagnostics::embed::non_interface_parent(
            &parent_ty.to_string(),
            span,
        ));
    }
}
