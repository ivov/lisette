use crate::infer::core::context::file_obligations::{BranchArm, SelectExhaustivenessObligation};
use crate::task::EnvResolve;
use syntax::ast::{BindingKind, Expression, MatchArm, Pattern, SelectArm, Span};
use syntax::program::{ChannelOperation, ValueUseKey, channel_operation};
use syntax::types::{CompoundKind, Type, unqualified_name};

use crate::infer::core::context::InferCtx;
use crate::infer::core::position::Position;

fn select_arm_span(arm: &SelectArm) -> Span {
    match arm {
        SelectArm::Receive { body, .. }
        | SelectArm::Send { body, .. }
        | SelectArm::WildCard { body, .. } => body.get_span(),
        SelectArm::MatchReceive {
            receive_expression, ..
        } => receive_expression.get_span(),
    }
}

fn select_arm_values(arm: &SelectArm) -> Vec<ValueUseKey> {
    match arm {
        SelectArm::Receive { body, .. }
        | SelectArm::Send { body, .. }
        | SelectArm::WildCard { body, .. } => vec![ValueUseKey::value(body)],
        SelectArm::MatchReceive { arms, .. } => arms
            .iter()
            .map(|arm| ValueUseKey::value(&arm.expression))
            .collect(),
    }
}

fn select_arm_type(arm: &SelectArm) -> Option<Type> {
    match arm {
        SelectArm::Receive { body, .. }
        | SelectArm::Send { body, .. }
        | SelectArm::WildCard { body, .. } => Some(body.get_type()),
        SelectArm::MatchReceive { arms, .. } => arms.first().map(|arm| arm.expression.get_type()),
    }
}

impl InferCtx<'_> {
    pub(crate) fn check_select_exhaustiveness(
        &mut self,
        checks: Vec<SelectExhaustivenessObligation>,
    ) {
        for check in checks {
            let resolved = check.result_ty.resolve_in(&self.env);
            if !resolved.is_unit() && !resolved.is_variable() {
                self.sink
                    .push(diagnostics::infer::non_exhaustive_select_expression(
                        check.span,
                    ));
            }
        }
    }

    pub(super) fn infer_select(
        &mut self,
        arms: Vec<SelectArm>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        if arms.is_empty() {
            self.sink.push(diagnostics::infer::empty_select(span));
            let ty = match position {
                Position::Value(expected_ty) => {
                    self.unify(expected_ty, &Type::unit(), &span);
                    expected_ty.resolve_in(&self.env)
                }
                Position::Statement => Type::unit(),
            };
            return Expression::Select {
                id: self.fresh_expression_id(),
                arms: vec![],
                ty,
                span,
            };
        }

        self.check_multiple_select_receives(&arms);
        self.check_duplicate_select_defaults(&arms);

        let result_ty = self.new_type_var();
        if let Position::Value(expected_ty) = position {
            self.unify(expected_ty, &result_ty, &span);
        }

        let is_value = position.is_value();
        let joins_arm_types = is_value && result_ty.resolve_in(&self.env).is_variable();

        let mut branches: Vec<BranchArm> = Vec::new();

        let new_arms: Vec<SelectArm> = arms
            .into_iter()
            .map(|arm| {
                self.with_scope(|this| {
                    let arm_ty = joins_arm_types.then(|| this.new_type_var());
                    let position = match &arm_ty {
                        _ if !is_value => Position::Statement,
                        Some(arm_ty) => Position::Value(arm_ty),
                        None => Position::Value(&result_ty),
                    };

                    let new_arm = match arm {
                        SelectArm::Receive {
                            binding,
                            receive_expression,
                            body,
                            ..
                        } => this.infer_select_receive(binding, receive_expression, body, position),

                        SelectArm::Send {
                            send_expression,
                            body,
                        } => this.infer_select_send(send_expression, body, position),

                        SelectArm::MatchReceive {
                            receive_expression,
                            arms: match_arms,
                        } => this.infer_select_match_receive(
                            receive_expression,
                            match_arms,
                            position,
                        ),

                        SelectArm::WildCard { span, body } => {
                            this.infer_select_wildcard(span, body, position)
                        }
                    };

                    if let Some(arm_ty) = &arm_ty {
                        branches.push(BranchArm::new(
                            arm_ty,
                            select_arm_span(&new_arm),
                            select_arm_values(&new_arm),
                        ));
                    }

                    new_arm
                })
            })
            .collect();

        if joins_arm_types {
            self.unify_joined_branches(&result_ty, &branches, &span);
        } else if !is_value && let Some(first_ty) = new_arms.first().and_then(select_arm_type) {
            let _ = self.try_unify(&result_ty, &first_ty, &span);
        }

        let shorthand_receive_count = new_arms
            .iter()
            .filter(|arm| matches!(arm, SelectArm::Receive { .. }))
            .count();
        let has_default = new_arms
            .iter()
            .any(|arm| matches!(arm, SelectArm::WildCard { .. }));
        if is_value && shorthand_receive_count == 1 && !has_default {
            self.file_obligations
                .obligations_mut()
                .select_exhaustiveness
                .push(SelectExhaustivenessObligation {
                    result_ty: result_ty.clone(),
                    span,
                });
        }

        let id = self.fresh_expression_id();
        self.facts
            .add_value_suppliers(id, new_arms.iter().flat_map(select_arm_values).collect());
        Expression::Select {
            id,
            arms: new_arms,
            ty: result_ty,
            span,
        }
    }

    fn infer_select_receive(
        &mut self,
        binding: Box<Pattern>,
        receive_expression: Box<Expression>,
        body: Box<Expression>,
        position: Position<'_>,
    ) -> SelectArm {
        let receive_ty = self.new_type_var();
        let new_receive_expression = self.infer_expression(*receive_expression, &receive_ty);

        self.require_unadapted_value(&new_receive_expression);
        self.check_complex_select_expression(&new_receive_expression);

        let element_ty = if self.is_channel_receive_call(&new_receive_expression) {
            receive_ty.clone()
        } else {
            Type::error(
                self.sink
                    .report(diagnostics::infer::expected_channel_receive(
                        &receive_ty,
                        new_receive_expression.get_span(),
                    )),
            )
        };

        let inner_binding: &Pattern = match binding.as_ref() {
            Pattern::AsBinding { pattern, span, .. } => {
                let is_some = matches!(pattern.as_ref(), Pattern::EnumVariant { identifier, .. }
                    if unqualified_name(identifier) == "Some");
                if is_some {
                    self.sink
                        .push(diagnostics::infer::select_some_as_binding_not_supported(
                            *span,
                        ));
                } else {
                    self.sink
                        .push(diagnostics::infer::as_binding_in_irrefutable_context(*span));
                }
                pattern.as_ref()
            }
            p => p,
        };

        if matches!(inner_binding, Pattern::Identifier { .. }) {
            self.sink
                .push(diagnostics::infer::bare_identifier_in_select_receive(
                    binding.get_span(),
                ));
        }

        if let Pattern::EnumVariant { identifier, .. } = inner_binding {
            let variant_name = unqualified_name(identifier);
            if variant_name == "None" {
                self.sink
                    .push(diagnostics::infer::none_pattern_in_select_receive(
                        binding.get_span(),
                    ));
            }
        }

        let new_binding = self.infer_pattern(
            *binding,
            element_ty.clone(),
            BindingKind::Let { mutable: false },
        );

        let new_body = self.infer_root_expression(*body, position);

        SelectArm::Receive {
            binding: Box::new(new_binding),
            receive_expression: Box::new(new_receive_expression),
            body: Box::new(new_body),
        }
    }

    fn infer_select_send(
        &mut self,
        send_expression: Box<Expression>,
        body: Box<Expression>,
        position: Position<'_>,
    ) -> SelectArm {
        let send_ty = self.new_type_var();
        let new_send_expression = self.infer_expression(*send_expression, &send_ty);

        self.require_unadapted_value(&new_send_expression);
        self.check_complex_select_expression(&new_send_expression);

        if !self.is_channel_send_call(&new_send_expression)
            && !self.is_channel_receive_call(&new_send_expression)
        {
            self.sink.push(diagnostics::infer::expected_channel_send(
                new_send_expression.get_span(),
            ));
        }

        let new_body = self.infer_root_expression(*body, position);

        SelectArm::Send {
            send_expression: Box::new(new_send_expression),
            body: Box::new(new_body),
        }
    }

    fn infer_select_match_receive(
        &mut self,
        receive_expression: Box<Expression>,
        match_arms: Vec<MatchArm>,
        position: Position<'_>,
    ) -> SelectArm {
        let receive_ty = self.new_type_var();
        let new_receive_expression = self.infer_expression(*receive_expression, &receive_ty);

        self.require_unadapted_value(&new_receive_expression);
        self.check_complex_select_expression(&new_receive_expression);

        if !self.is_channel_receive_call(&new_receive_expression) {
            self.sink.push(diagnostics::infer::expected_channel_receive(
                &receive_ty,
                new_receive_expression.get_span(),
            ));
        }

        self.check_select_match_arms(&match_arms, new_receive_expression.get_span());

        let pattern_ty = receive_ty.resolve_in(&self.env);

        let joined_result_ty = match position {
            Position::Value(result_ty) if result_ty.resolve_in(&self.env).is_variable() => {
                Some(result_ty)
            }
            _ => None,
        };

        let mut branches: Vec<BranchArm> = Vec::new();

        let new_match_arms: Vec<MatchArm> = match_arms
            .into_iter()
            .map(|match_arm| {
                self.with_scope(|this| {
                    let new_pattern = this.infer_pattern(
                        match_arm.pattern,
                        pattern_ty.clone(),
                        BindingKind::MatchArm,
                    );

                    let bool_ty = Type::bool();
                    let new_guard = match_arm.guard.map(|guard| {
                        let guard_expression = this.infer_expression(*guard, &bool_ty);
                        this.require_unadapted_value(&guard_expression);
                        Box::new(guard_expression)
                    });

                    let arm_ty = joined_result_ty.map(|_| this.new_type_var());
                    let arm_position = match &arm_ty {
                        Some(arm_ty) => Position::Value(arm_ty),
                        None => position,
                    };

                    let new_expression =
                        this.infer_root_expression(*match_arm.expression, arm_position);

                    if let Some(arm_ty) = &arm_ty {
                        branches.push(BranchArm::new(
                            arm_ty,
                            new_expression.get_span(),
                            vec![ValueUseKey::value(&new_expression)],
                        ));
                    }

                    MatchArm {
                        pattern: new_pattern,
                        guard: new_guard,
                        expression: Box::new(new_expression),
                    }
                })
            })
            .collect();

        if let Some(result_ty) = joined_result_ty {
            let span = new_receive_expression.get_span();
            self.unify_joined_branches(result_ty, &branches, &span);
        }

        SelectArm::MatchReceive {
            receive_expression: Box::new(new_receive_expression),
            arms: new_match_arms,
        }
    }

    fn infer_select_wildcard(
        &mut self,
        span: Span,
        body: Box<Expression>,
        position: Position<'_>,
    ) -> SelectArm {
        let new_body = self.infer_root_expression(*body, position);
        SelectArm::WildCard {
            span,
            body: Box::new(new_body),
        }
    }

    fn is_channel_receive_call(&self, expression: &Expression) -> bool {
        matches!(
            self.valid_channel_operation(expression),
            Some(ChannelOperation::Receive { .. })
        )
    }

    fn is_channel_send_call(&self, expression: &Expression) -> bool {
        matches!(
            self.valid_channel_operation(expression),
            Some(ChannelOperation::Send { .. })
        )
    }

    fn valid_channel_operation<'a>(
        &self,
        expression: &'a Expression,
    ) -> Option<ChannelOperation<'a>> {
        let operation = channel_operation(expression)?;
        self.is_channel_type(&operation.channel().get_type())
            .then_some(operation)
    }

    fn is_channel_type(&self, ty: &Type) -> bool {
        let resolved = ty.resolve_in(&self.env).strip_refs();
        matches!(
            resolved.as_compound().map(|(kind, _)| kind),
            Some(CompoundKind::Channel | CompoundKind::Sender | CompoundKind::Receiver)
        )
    }

    fn check_complex_select_expression(&mut self, expression: &Expression) {
        let Some(operation) = channel_operation(expression) else {
            return;
        };
        for operand in [Some(operation.channel()), operation.value()]
            .into_iter()
            .flatten()
        {
            if operand.is_temp_producing() {
                self.sink
                    .push(diagnostics::infer::complex_select_expression(
                        operand.get_span(),
                    ));
            }
        }
    }
}
