use crate::infer::core::access::AccessOperation;
use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::infer::expressions::call_effects::CallKind;
use crate::task::EnvResolve;
use syntax::ast::{Expression, Span};
use syntax::types::{SimpleKind, Type};

use crate::infer::core::context::InferCtx;
use crate::infer::core::position::Position;
use crate::infer::rules::never::Nesting;

impl InferCtx<'_> {
    pub(super) fn infer_condition(&mut self, condition: Expression) -> Expression {
        let cond_ty = self.new_type_var();
        let inferred = self.infer_expression(condition, &cond_ty);
        if self
            .store
            .underlying_simple_kind(&cond_ty.resolve_in(&self.env))
            != Some(SimpleKind::Bool)
        {
            let bool_ty = Type::bool();
            let span = inferred.get_span();
            let expectation = Expectation {
                role: ExpectationRole::Condition,
                span,
                expected_ty: bool_ty.clone(),
                write_context: None,
            };

            self.with_expectation(expectation, |s| s.unify(&bool_ty, &cond_ty, &span));
        }
        self.require_unadapted_value(&inferred);
        inferred
    }

    pub(super) fn infer_return_statement(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        is_subexpression: bool,
    ) -> Expression {
        if is_subexpression {
            self.sink
                .push(diagnostics::infer::control_flow_in_expression(
                    "return", span,
                ));
        }
        self.check_return_in_block(span);
        self.check_jump_in_expression(&expression);
        self.infer_return(expression, span)
    }

    pub(super) fn check_jump_in_expression(&mut self, expression: &Expression) {
        let keyword = match expression {
            Expression::Return { .. } => "return",
            Expression::Break { .. } => "break",
            Expression::Continue { .. } => "continue",
            _ => return,
        };

        self.sink
            .push(diagnostics::infer::control_flow_in_expression(
                keyword,
                expression.get_span(),
            ));
    }

    fn infer_return(&mut self, expression: Box<Expression>, span: Span) -> Expression {
        let return_ty = self
            .scopes
            .lookup_fn_return_type()
            .cloned()
            .unwrap_or_else(|| {
                Type::error(self.sink.delay_error(
                    "a `return` outside a function is in a `const` initializer, which reports it",
                ))
            });

        let new_expression = self.with_value_context(|s| {
            s.infer_root_expression(*expression, Position::Value(&return_ty))
        });

        Expression::Return {
            id: self.fresh_expression_id(),
            expression: new_expression.into(),
            ty: Type::never(),
            span,
        }
    }

    pub(super) fn infer_defer(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        if self.is_value_context() {
            self.sink
                .push(diagnostics::infer::defer_in_expression_position(span));
        }

        if self.is_inside_loop() {
            self.sink.push(diagnostics::infer::defer_in_loop(span));
        }

        self.check_defer_in_fallible_block(span);

        if let Position::Value(expected_ty) = position {
            self.unify(expected_ty, &Type::unit(), &span);
        }

        let is_block = matches!(*expression, Expression::Block { .. });
        let defer_ty = self.new_type_var();
        let new_expression = if is_block {
            self.in_defer_block(|this| {
                this.infer_expression_at(
                    *expression,
                    Position::Value(&defer_ty),
                    Nesting::Value,
                    AccessOperation::Read,
                )
            })
        } else {
            self.infer_expression_at(
                *expression,
                Position::Value(&defer_ty),
                Nesting::Value,
                AccessOperation::Read,
            )
        };

        self.check_deferred_never(&new_expression);

        if let Some(propagate_span) = Self::find_propagate(&new_expression) {
            self.sink
                .push(diagnostics::infer::propagate_in_defer(propagate_span));
        }

        self.check_deferred_lock(&new_expression);
        self.check_zero_has_effect(&new_expression, "defer", span);

        Expression::Defer {
            id: self.fresh_expression_id(),
            expression: new_expression.into(),
            ty: Type::unit(),
            span,
        }
    }

    pub(super) fn infer_assert(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        let new_expression = self.infer_condition(*expression);
        if let Some(propagate_span) = Self::find_propagate(&new_expression) {
            self.sink
                .push(diagnostics::infer::propagate_in_assert(propagate_span));
        }
        if !self.scopes.has_test_context() {
            self.sink
                .push(diagnostics::infer::assert_without_test_context(span));
        }
        if let Position::Value(expected_ty) = position {
            self.unify(expected_ty, &Type::unit(), &span);
        }

        let id = self.fresh_expression_id();
        self.record_assert_equality(id, &new_expression);
        Expression::Assert {
            id,
            expression: new_expression.into(),
            ty: Type::unit(),
            span,
        }
    }

    pub(super) fn find_propagate(expression: &Expression) -> Option<Span> {
        if let Expression::Propagate { span, .. } = expression {
            return Some(*span);
        }
        expression
            .propagation_children()
            .into_iter()
            .find_map(Self::find_propagate)
    }

    fn check_zero_has_effect(&mut self, expression: &Expression, keyword: &str, span: Span) {
        if let Expression::Call {
            expression: callee, ..
        } = expression.unwrap_parens()
            && self.classify_call(callee) == CallKind::Zero
        {
            self.sink
                .push(diagnostics::infer::zero_has_no_effect(keyword, span));
        }
    }

    pub(super) fn infer_task(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        if self.is_value_context() {
            self.sink
                .push(diagnostics::infer::task_in_expression_position(span));
        }

        if let Position::Value(expected_ty) = position {
            self.unify(expected_ty, &Type::unit(), &span);
        }

        let task_ty = self.new_type_var();
        let store = self.store;
        let new_expression = self.without_enclosing_loop(|this| {
            this.with_scope(|this| {
                let task_unit = Type::unit();
                this.scopes.mark_lambda_scope();
                this.scopes.set_fn_return_type(task_unit, true);
                let new_expression = this.infer_expression_at(
                    *expression,
                    Position::Value(&task_ty),
                    Nesting::Value,
                    AccessOperation::Read,
                );
                this.declarer().check_map_key_obligations(store);
                new_expression
            })
        });

        self.check_zero_has_effect(&new_expression, "task", span);

        Expression::Task {
            id: self.fresh_expression_id(),
            expression: new_expression.into(),
            ty: Type::unit(),
            span,
        }
    }
}
