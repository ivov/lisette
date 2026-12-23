use crate::infer::core::access::{AccessOperation, Writability};
use crate::infer::core::context::{InferCtx, UseContext};
use crate::infer::core::position::Position;
use crate::infer::expressions::operators::InferredOperand;
use crate::infer::expressions::primitives::is_placeholder_identifier;
use crate::infer::expressions::primitives::references::contains_stored_reference_to;
use crate::infer::rules::never::Nesting;
use crate::task::EnvResolve;
use diagnostics::infer;
use diagnostics::infer::MutationHint;
use diagnostics::resolve;
use syntax::ast::{BinaryOperator, Expression, Span};
use syntax::types::Type;

impl InferCtx<'_> {
    pub(crate) fn infer_assignment(
        &mut self,
        target: Box<Expression>,
        value: Box<Expression>,
        compound_operator: Option<BinaryOperator>,
        span: Span,
    ) -> Expression {
        if target.get_var_name().as_deref() == Some("_") {
            return self.infer_underscore_assignment(target, value, compound_operator, span);
        }

        let target_ty = self.new_type_var();
        let is_simple_target = matches!(&*target, Expression::Identifier { .. });
        let operation = if compound_operator.is_some() {
            AccessOperation::Update
        } else {
            AccessOperation::Store
        };
        let new_target = if is_simple_target {
            self.with_use_context(UseContext::AssignmentTarget, |state| {
                state.infer_expression_at(
                    *target,
                    Position::Value(&target_ty),
                    Nesting::Operand,
                    operation,
                )
            })
        } else {
            self.infer_expression_at(
                *target,
                Position::Value(&target_ty),
                Nesting::Operand,
                operation,
            )
        };

        self.require_unadapted_value(&new_target);
        if self.access(&new_target).map_field {
            self.sink.push(infer::map_field_chain_assignment(span));
        }
        let assignment_error = self.access(&new_target).assignment_error;
        if let Some(kind) = assignment_error {
            self.sink
                .push(infer::non_addressable_assignment(kind, span));
        }

        if compound_operator.is_some()
            && let Writability::ImmutableBinding { name: var_name } =
                self.access(&new_target).write.clone()
        {
            let peeled = target_ty.resolve_in(&self.env);
            if peeled.is_ref() && peeled.is_writable() {
                self.report_disallowed_mutation(&var_name, span, false, None);
                if let Some(binding_id) = self.scopes.lookup_binding_id(&var_name) {
                    self.facts.mark_used(binding_id);
                }
                let inner = peeled
                    .inner()
                    .map(|ty| ty.resolve_in(&self.env))
                    .unwrap_or_else(|| self.new_type_var());
                let new_value =
                    self.with_value_context(|state| state.infer_expression(*value, &inner));
                return Expression::Assignment {
                    id: self.fresh_expression_id(),
                    target: new_target.into(),
                    value: new_value.into(),
                    compound_operator,
                    span,
                };
            }
        }

        let (new_value, value_ty) =
            self.infer_assignment_value(&new_target, &target_ty, value, compound_operator, span);

        if let Some((var_name, binding)) = self.access(&new_target).root.clone() {
            if let Some(binding_id) = binding {
                if compound_operator.is_some() {
                    self.facts.mark_used(binding_id);
                }
                if self.access(&new_target).through_reference {
                    self.facts.mark_written_through(binding_id);
                } else if self.scopes.binding_crosses_function_boundary(&var_name) {
                    self.facts.mark_alias_mutated(binding_id);
                } else {
                    self.facts.mark_mutated_directly(binding_id);
                }
            }

            if contains_stored_reference_to(&new_value, &var_name) {
                self.sink.push(infer::self_reference_in_assignment(span));
            }
        }

        if assignment_error.is_none() {
            let rhs_is_ref = value_ty.resolve_in(&self.env).is_ref();
            self.check_place_writable(&new_target, span, rhs_is_ref);
        }

        if value_ty.is_variable() {
            self.unify(&target_ty, &value_ty, &span);
        }

        Expression::Assignment {
            id: self.fresh_expression_id(),
            target: new_target.into(),
            value: new_value.into(),
            compound_operator,
            span,
        }
    }

    fn infer_underscore_assignment(
        &mut self,
        target: Box<Expression>,
        value: Box<Expression>,
        compound_operator: Option<BinaryOperator>,
        span: Span,
    ) -> Expression {
        let is_discard = compound_operator.is_none() && is_placeholder_identifier(&target);
        self.sink.push(resolve::underscore_assignment(
            target.get_span(),
            is_discard,
        ));
        let target_ty = self.new_type_var();
        let new_target = self.without_diagnostics(|state| {
            state.with_use_context(UseContext::AssignmentTarget, |state| {
                state.infer_expression(*target, &target_ty)
            })
        });
        let value_ty = self.new_type_var();
        let new_value = self.with_value_context(|state| state.infer_expression(*value, &value_ty));
        Expression::Assignment {
            id: self.fresh_expression_id(),
            target: new_target.into(),
            value: new_value.into(),
            compound_operator,
            span,
        }
    }

    fn infer_assignment_value(
        &mut self,
        new_target: &Expression,
        target_ty: &Type,
        value: Box<Expression>,
        compound_operator: Option<BinaryOperator>,
        span: Span,
    ) -> (Expression, Type) {
        let value_expected = target_ty.resolve_in(&self.env);
        if let Some(operator) = compound_operator {
            let inferred = self.infer_binary_with_left(
                operator,
                InferredOperand::new(new_target.clone(), target_ty.clone()),
                value,
                &value_expected,
                span,
            );

            let Expression::Binary { right, .. } = inferred.expression else {
                unreachable!("infer_binary_with_left always returns a binary")
            };
            (*right, inferred.ty)
        } else {
            let new_value = self.infer_expression(*value, &value_expected);
            let value_ty = new_value.get_type();
            (new_value, value_ty)
        }
    }

    pub(crate) fn report_disallowed_mutation(
        &mut self,
        var_name: &str,
        span: Span,
        rhs_is_ref: bool,
        writing_callee: Option<&str>,
    ) {
        let store = self.store;
        let binding_id = self.scopes.lookup_binding_id(var_name);
        if let Some(id) = binding_id
            && !self.reported_immutable.insert(id)
        {
            return;
        }
        if let Some(id) = binding_id
            && let Some(inference) = self
                .binding_mut_facts
                .get(&id)
                .and_then(|binding| binding.as_loop_element())
        {
            self.sink.push(infer::immutable_loop_binding(
                var_name,
                inference.collection.as_deref(),
                span,
            ));
            return;
        }
        let self_type_name = if var_name == "self" {
            let target = self.scopes.impl_receiver_type().map(Type::stringify);
            target.or_else(|| {
                self.lookup_type(store, "self")
                    .and_then(|t| t.body.display_name().map(|name| name.to_string()))
            })
        } else {
            None
        };

        let binding_kind = binding_id
            .and_then(|id| self.facts.binding(id))
            .map(|b| b.kind);
        let is_const = self.is_const_var(store, var_name);
        let pointer_type = (!rhs_is_ref && var_name != "self" && !is_const)
            .then(|| self.lookup_type(store, var_name))
            .flatten()
            .map(|ty| ty.body.resolve_in(&self.env))
            .filter(|ty| ty.is_ref() && ty.is_writable())
            .map(|ty| ty.to_string());
        let mut diagnostic = infer::disallowed_mutation(
            var_name,
            span,
            self_type_name.as_deref(),
            binding_kind,
            is_const,
            pointer_type
                .as_deref()
                .map(MutationHint::Pointer)
                .or(writing_callee.map(MutationHint::WritingCallee)),
        );

        if !is_const
            && pointer_type.is_none()
            && let Some(id) = binding_id
            && self
                .binding_mut_facts
                .get(&id)
                .and_then(|binding| binding.as_let())
                .is_some_and(|inference| inference.mutability.can_add_mut())
            && let Some(declaration) = self.facts.binding(id).map(|b| b.span)
        {
            diagnostic = diagnostic.fix(diagnostics::Fix::new(
                format!("Declare `{var_name}` mutable"),
                diagnostics::Edit::replacement(
                    Span::new(declaration.file_id, declaration.byte_offset, 0),
                    "mut ",
                ),
            ));
        }
        self.sink.push(diagnostic);
    }
}
