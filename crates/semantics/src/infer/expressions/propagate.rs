use crate::declare::prelude_type;
use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::task::EnvResolve;
use crate::task::scopes::{RecoverBlockContext, TryBlockContext, TryCarrier, TryUsage};
use syntax::ast::{Expression, Span};
use syntax::program::{ValueUseKey, prelude_constructor};
use syntax::types::{ErrorReported, Type, Unaliased};

use crate::infer::core::context::InferCtx;
use crate::infer::core::position::Position;
use crate::infer::core::unify::UnifyError;

struct TryBlockTypes {
    ok: Type,
    error: Type,
}

impl InferCtx<'_> {
    pub(super) fn infer_propagate(
        &mut self,
        expression: Box<Expression>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let in_recover_block = self.scopes.lookup_recover_block_context().is_some()
            && self.scopes.lookup_try_block_context().is_none();
        let recover_error = in_recover_block.then(|| {
            self.sink
                .report(diagnostics::infer::recover_cannot_use_question_mark(span))
        });

        let id = self.fresh_expression_id();
        let tried_ty = self.new_type_var();
        let new_expression = self.infer_expression(*expression, &tried_ty);
        let ty = match recover_error {
            Some(reported) => self.unify_with_error(expected_ty, span, reported),
            None => self.propagated_type(&new_expression, span, expected_ty),
        };
        let operand_ty = self.unaliased_resolved(&new_expression.get_type());
        let failure_target = if let Some(context) = self.scopes.lookup_try_block_context() {
            Some(if operand_ty.is_result() {
                prelude_type(
                    "Result",
                    vec![context.ok_ty.clone(), context.err_ty.clone()],
                )
            } else {
                Type::option_of(context.ok_ty.clone())
            })
        } else {
            self.scopes.lookup_fn_return_type().cloned()
        };
        if let Some(target) = failure_target {
            self.facts.add_failure_target(
                ValueUseKey::value(&new_expression),
                new_expression.get_type(),
                target,
            );
        }
        Expression::Propagate {
            id,
            expression: new_expression.into(),
            ty,
            span,
        }
    }

    fn propagated_type(
        &mut self,
        new_expression: &Expression,
        span: Span,
        expected_ty: &Type,
    ) -> Type {
        let resolved_tried_ty = self.unaliased_resolved(&new_expression.get_type());

        if resolved_tried_ty.is_partial() {
            self.sink
                .push(diagnostics::infer::propagate_on_partial(span));
        }

        if let Some(ctx) = self.scopes.lookup_try_block_context_mut() {
            let is_result = resolved_tried_ty.is_result();
            let is_option = resolved_tried_ty.is_option();
            let observed = if is_result {
                Some(TryCarrier::Result)
            } else if is_option {
                Some(TryCarrier::Option)
            } else {
                None
            };

            let has_mismatch = ctx.usage.update_carrier_and_detect_mismatch(observed);
            let try_types = TryBlockTypes {
                ok: ctx.ok_ty.clone(),
                error: ctx.err_ty.clone(),
            };

            if !is_result
                && !is_option
                && !resolved_tried_ty.is_partial()
                && !resolved_tried_ty.ty().is_error()
            {
                self.sink
                    .push(diagnostics::infer::try_requires_result_or_option(span));
            }
            if has_mismatch {
                self.sink
                    .push(diagnostics::infer::mixed_carriers_in_try_block(span));
            }

            return self.infer_propagate_in_try_block(
                new_expression,
                &resolved_tried_ty,
                &try_types,
                span,
                expected_ty,
            );
        }

        self.infer_propagate_in_function(new_expression, &resolved_tried_ty, span, expected_ty)
    }

    fn unify_with_error(
        &mut self,
        expected_ty: &Type,
        span: Span,
        reported: ErrorReported,
    ) -> Type {
        self.unify(expected_ty, &Type::Error(reported), &span);
        Type::Error(reported)
    }

    fn infer_propagate_in_try_block(
        &mut self,
        operand: &Expression,
        tried_ty: &Unaliased,
        try_types: &TryBlockTypes,
        span: Span,
        expected_ty: &Type,
    ) -> Type {
        if let Type::Error(reported) = tried_ty.ty() {
            self.unify_with_error(expected_ty, span, *reported)
        } else if tried_ty.is_result() || tried_ty.is_option() {
            let ok_ty = tried_ty.ty().ok_type();
            if tried_ty.is_result() {
                self.check_propagated_error(
                    operand,
                    &try_types.error,
                    &tried_ty.ty().err_type(),
                    &span,
                );
            }
            if ok_ty.resolve_in(&self.env).is_variable() {
                self.unify(&try_types.ok, &ok_ty, &span);
            }
            self.unify(expected_ty, &ok_ty, &span);
            ok_ty
        } else {
            let reported = self
                .sink
                .delay_error("a `?` in a `try` block on a type that is not `Result` or `Option` has no diagnostic");
            self.unify_with_error(expected_ty, span, reported)
        }
    }

    fn infer_propagate_in_function(
        &mut self,
        new_expression: &Expression,
        tried_ty: &Unaliased,
        span: Span,
        expected_ty: &Type,
    ) -> Type {
        let fn_return_ty = self
            .scopes
            .lookup_fn_return_type()
            .cloned()
            .unwrap_or_else(|| {
                Type::Error(
                    self.sink
                        .report(diagnostics::infer::try_outside_function(span)),
                )
            });

        if let Type::Error(reported) = tried_ty.ty() {
            self.unify_with_error(expected_ty, span, *reported)
        } else if tried_ty.is_result() {
            let ok_ty = tried_ty.ty().ok_type();
            let resolved_fn_return = self.unaliased_resolved(&fn_return_ty);

            if resolved_fn_return.is_result() {
                self.check_propagated_error(
                    new_expression,
                    &resolved_fn_return.ty().err_type(),
                    &tried_ty.ty().err_type(),
                    &span,
                );
            } else {
                self.sink.push(diagnostics::infer::try_return_type_mismatch(
                    "Result<T, E>",
                    resolved_fn_return.ty(),
                    span,
                ));
            }

            self.unify(expected_ty, &ok_ty, &span);
            ok_ty
        } else if tried_ty.is_option() {
            let some_ty = tried_ty.ty().ok_type();
            let resolved_fn_return = self.unaliased_resolved(&fn_return_ty);

            if resolved_fn_return.is_option() {
                let new_some = self.new_type_var();
                let expected_return = Type::option_of(new_some);
                self.unify(&expected_return, resolved_fn_return.ty(), &span);
            } else {
                self.sink.push(diagnostics::infer::try_return_type_mismatch(
                    "Option<T>",
                    resolved_fn_return.ty(),
                    span,
                ));
            }

            self.unify(expected_ty, &some_ty, &span);
            some_ty
        } else if tried_ty.is_partial() {
            let reported = self
                .sink
                .delay_error("a `?` on a `Partial` has no diagnostic");
            self.unify_with_error(expected_ty, span, reported)
        } else {
            let reported = self
                .sink
                .report(diagnostics::infer::try_requires_result_or_option(span));
            self.unify_with_error(expected_ty, span, reported)
        }
    }

    fn check_propagated_error(
        &mut self,
        operand: &Expression,
        declared_err: &Type,
        operand_err: &Type,
        span: &Span,
    ) {
        let (unified, witnesses) =
            self.selecting_witnesses(|this| this.try_unify(declared_err, operand_err, span));
        self.record_value_use_with_source(
            ValueUseKey::propagated_error(operand),
            operand_err.clone(),
            declared_err.clone(),
            witnesses,
            *span,
        );
        match unified {
            Ok(()) | Err(UnifyError::AlreadyReported) => {}
            Err(_) => {
                let declared = declared_err.resolve_in(&self.env);
                let operand = operand_err.resolve_in(&self.env);
                let (types, _) = Type::remove_vars(&[&declared, &operand]);
                let (declared_name, operand_name) = Type::stringify_pair(&types[0], &types[1]);
                self.sink.push(diagnostics::infer::cannot_propagate_error(
                    &declared_name,
                    &operand_name,
                    *span,
                ));
            }
        }
    }

    pub(super) fn infer_try_block(
        &mut self,
        mut items: Vec<Expression>,
        try_keyword_span: Span,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        if items.is_empty() {
            self.sink
                .push(diagnostics::infer::try_block_empty(try_keyword_span));
            let unit_ty = Type::unit();
            let err_ty = self.new_type_var();
            let block_ty = prelude_type("Result", vec![unit_ty, err_ty]);
            self.unify(expected_ty, &block_ty, &span);
            return Expression::TryBlock {
                id: self.fresh_expression_id(),
                items: vec![],
                ty: block_ty,
                try_keyword_span,
                span,
            };
        }

        let ok_ty = self.new_type_var();
        let err_ty = self.new_type_var();

        let expected_resolved = self.unaliased_resolved(expected_ty);
        if expected_resolved.is_result() || expected_resolved.is_option() {
            self.unify(&ok_ty, &expected_resolved.ty().ok_type(), &try_keyword_span);
        }
        if expected_resolved.is_result() {
            self.unify(
                &err_ty,
                &expected_resolved.ty().err_type(),
                &try_keyword_span,
            );
        }

        let (new_items, usage) = self.with_scope(|this| {
            let entry_loop_depth = this.loop_depth();
            this.scopes.set_try_block_context(TryBlockContext {
                ok_ty: ok_ty.clone(),
                err_ty: err_ty.clone(),
                usage: TryUsage::default(),
                entry_loop_depth,
            });
            this.put_block_local_items_in_scope(&mut items);
            let new_items = this.infer_fallible_block_items(items, ok_ty.clone(), "try");
            let usage = this
                .scopes
                .current_try_block_context()
                .expect("try block scope must carry its context")
                .usage;
            (new_items, usage)
        });

        if !usage.was_used() {
            self.sink
                .push(diagnostics::infer::try_block_no_question_mark(
                    try_keyword_span,
                ));
        }

        let last_item = new_items.last().expect("block must have at least one item");

        if let Expression::Propagate {
            expression,
            span: propagate_span,
            ..
        } = last_item
            && always_fails(expression)
        {
            self.facts.add_always_failing_try_block(*propagate_span);
        }

        self.unify_ok_with_unit_after_statement(last_item, &ok_ty, &span);

        let block_ty = match usage {
            TryUsage::Carrier(TryCarrier::Result) => prelude_type("Result", vec![ok_ty, err_ty]),
            TryUsage::Carrier(TryCarrier::Option) => Type::option_of(ok_ty),
            TryUsage::Unused | TryUsage::Unknown => {
                let new_err_ty = self.new_type_var();
                prelude_type("Result", vec![ok_ty, new_err_ty])
            }
        };

        self.unify(expected_ty, &block_ty, &try_keyword_span);
        Expression::TryBlock {
            id: self.fresh_expression_id(),
            items: new_items,
            ty: block_ty,
            try_keyword_span,
            span,
        }
    }

    pub(super) fn infer_recover_block(
        &mut self,
        mut items: Vec<Expression>,
        recover_keyword_span: Span,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let inner_ty = self.new_type_var();

        if items.is_empty() {
            self.sink.push(diagnostics::infer::recover_block_empty(
                recover_keyword_span,
            ));
            let unit_ty = Type::unit();
            let panic_value_ty = prelude_type("PanicValue", vec![]);
            let block_ty = prelude_type("Result", vec![unit_ty, panic_value_ty]);
            self.unify(expected_ty, &block_ty, &span);
            return Expression::RecoverBlock {
                id: self.fresh_expression_id(),
                items: vec![],
                ty: block_ty,
                recover_keyword_span,
                span,
            };
        }

        let expected_resolved = self.unaliased_resolved(expected_ty);
        if expected_resolved.is_result() {
            self.unify(
                &inner_ty,
                &expected_resolved.ty().ok_type(),
                &recover_keyword_span,
            );
        }

        let new_items = self.with_scope(|this| {
            let entry_loop_depth = this.loop_depth();
            this.scopes
                .set_recover_block_context(RecoverBlockContext { entry_loop_depth });
            this.put_block_local_items_in_scope(&mut items);
            this.infer_fallible_block_items(items, inner_ty.clone(), "recover")
        });

        let last_item = new_items.last().expect("block must have at least one item");
        self.unify_ok_with_unit_after_statement(last_item, &inner_ty, &span);

        let panic_value_ty = prelude_type("PanicValue", vec![]);
        let block_ty = prelude_type("Result", vec![inner_ty, panic_value_ty]);

        self.unify(expected_ty, &block_ty, &recover_keyword_span);

        Expression::RecoverBlock {
            id: self.fresh_expression_id(),
            items: new_items,
            ty: block_ty,
            recover_keyword_span,
            span,
        }
    }

    fn unify_ok_with_unit_after_statement(
        &mut self,
        last_item: &Expression,
        ok_ty: &Type,
        span: &Span,
    ) {
        if last_item.get_type().is_ignored() {
            let unit_ty = Type::unit();
            let _ = self.try_unify(ok_ty, &unit_ty, span);
        }
    }

    fn infer_fallible_block_items(
        &mut self,
        items: Vec<Expression>,
        ok_ty: Type,
        keyword: &'static str,
    ) -> Vec<Expression> {
        let expectation = Expectation {
            role: ExpectationRole::FallibleBlockTail { keyword },
            span: items
                .last()
                .expect("block must have at least one item")
                .get_span(),
            expected_ty: ok_ty.clone(),
            write_context: None,
        };

        self.with_expectation(expectation, |this| {
            this.infer_block_items(items, Position::Value(&ok_ty))
        })
    }

    pub(super) fn check_failure_propagation_in_subexpression(
        &mut self,
        inner: &Expression,
        span: Span,
    ) {
        if always_fails(inner) {
            self.sink
                .push(diagnostics::infer::failure_propagation_in_expression(span));
        }
    }
}

fn always_fails(expression: &Expression) -> bool {
    let constructor = match expression.unwrap_parens() {
        Expression::Call { expression, .. } => expression.unwrap_parens(),
        expression => expression,
    };
    matches!(
        prelude_constructor(constructor),
        Some(("prelude.Option", "None") | ("prelude.Result", "Err"))
    )
}
