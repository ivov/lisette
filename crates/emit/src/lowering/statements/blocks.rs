use crate::Planner;
use crate::lookup::facts::component_uses::component_demand;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::emit_facts::produces_no_go_value;
use crate::lookup::facts::value_layout::ValueLayout;
use crate::lowering::control_flow::branches::if_let_match_arms;
use crate::lowering::control_flow::propagation::{ForwardedTail, plain_return};
use crate::lowering::definitions::top_level::ConstPlacement;
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::statements::asserts::test_log_call;
use crate::lowering::statements::let_binding::has_components;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::PlacePlan;
use crate::output::finish::verify::BodyResult;
use crate::target::ir::bodies::{
    LoweredBlock, LoweredStatement, Statement, declare, directed_first,
};
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::prelude::Fallible;
use crate::target::ir::values::GoExpression;
use std::{iter, slice};
use syntax::ast::{Expression, Pattern};
use syntax::types::Type;

impl Planner<'_> {
    pub(in crate::lowering) fn operand_temp_declaration(
        &mut self,
        ty: &Type,
    ) -> (GoIdentifier, Statement) {
        let result_var = self.fresh_local("tmp");
        let declaration = declare(result_var.clone(), self.queries().go_type(ty));
        self.scope.declare_go_name(&result_var);
        (result_var, declaration)
    }

    pub(in crate::lowering) fn operand_temp_declaration_of(
        &mut self,
        layout: ValueLayout,
    ) -> (GoIdentifier, Statement) {
        let result_var = self.fresh_local("tmp");
        let declaration = self.declare_with_layout(&result_var, layout);
        self.scope.declare_go_name(&result_var);
        (result_var, declaration)
    }

    pub(in crate::lowering) fn declare_with_layout(
        &mut self,
        name: &GoIdentifier,
        layout: ValueLayout,
    ) -> Statement {
        let declaration = declare(name.clone(), layout.go_type(&self.queries()));
        self.scope.record_local_layout(name, layout);
        declaration
    }

    pub(in crate::lowering) fn lower_block_items(
        &mut self,
        rest: &[Expression],
        last: &Expression,
        tail: BlockTail<'_>,
    ) -> Vec<Statement> {
        let mut statements: Vec<Statement> = Vec::with_capacity(rest.len() + 1);
        let forwarded = match tail {
            BlockTail::Value(TailTarget::Return) => rest.split_last().and_then(|(check, rest)| {
                Some((check, rest, self.queries().forwarded_tail(check, last)?))
            }),
            BlockTail::Statement | BlockTail::Value(_) => None,
        };
        let lowered = forwarded.map_or(rest, |(_, rest, _)| rest);
        for (index, item) in lowered.iter().enumerate() {
            let region = rest[index + 1..].iter().chain(iter::once(last));
            let lowered = self.lower_block_item(item, region.clone());
            let diverged = lowered
                .iter()
                .any(|statement| statement.kind.blocks_fallthrough());
            statements.extend(lowered);
            if diverged {
                for dropped in region {
                    self.conversions.record_dropped_code(dropped.get_span());
                }
                return statements;
            }
        }
        if let Some((check, _, forwarded)) = forwarded {
            statements.extend(self.lower_forwarded_tail(check, forwarded));
            return statements;
        }
        match tail {
            BlockTail::Statement => statements.extend(self.lower_block_item(last, iter::empty())),
            BlockTail::Value(target) => statements.extend(self.lower_block_tail(last, &target)),
        }
        statements
    }

    fn lower_forwarded_tail(
        &mut self,
        check: &Expression,
        tail: ForwardedTail<'_>,
    ) -> Vec<Statement> {
        let (mut body, value) = match tail {
            ForwardedTail::ErrorCall(call) => {
                self.plan_call_expression(call, None, ExpressionContext::value())
            }
            ForwardedTail::TaggedResult(result) => {
                self.plan_value(result, ExpressionContext::value())
            }
        }
        .into_parts();
        body.push(plain_return(value));
        directed_at(&self.facts, check, body)
    }

    fn lower_block_tail(&mut self, last: &Expression, target: &TailTarget<'_>) -> Vec<Statement> {
        let line = self.facts.source_position(&last.get_span());
        let statements = match (target, tail_kind(last)) {
            (TailTarget::Return, _) => self.lower_return(last),
            (_, TailKind::Diverges) => self.lower_never_value(last),
            (TailTarget::Assign { target, target_ty }, TailKind::Unit) => {
                self.lower_assign_unit_tail(last, target, target_ty)
            }
            (TailTarget::Assign { target, target_ty }, TailKind::Value) => {
                self.lower_assign_value_tail(last, target, target_ty)
            }
            (TailTarget::Try(fallible), TailKind::Unit) => {
                let mut statements = self.lower_unit_effect(last);
                statements.extend(self.lower_try_unit_return(fallible));
                statements
            }
            (TailTarget::Try(fallible), TailKind::Value) => {
                self.lower_try_value_tail(last, fallible)
            }
        };
        directed_first(line, statements)
    }

    pub(in crate::lowering) fn lower_unit_effect(&mut self, tail: &Expression) -> Vec<Statement> {
        if let Expression::Unit { .. } = tail {
            return Vec::new();
        }
        self.lower_statement(tail)
    }

    pub(in crate::lowering) fn lower_function_body(
        &mut self,
        body: &Expression,
        result: BodyResult,
    ) -> LoweredBlock {
        if result == BodyResult::Void {
            return self.lower_block_as_body(body);
        }

        if let Some(ty) = self.scope.current_return_ctx().ty()
            && ty.is_unit()
        {
            let mut block = self.lower_block_as_body(body);
            if !block.go_terminates() {
                block
                    .statements
                    .push(plain_return(self.unit_value(None, Some(ty))));
            }
            return block;
        }

        let items: &[Expression] = if let Expression::Block { items, .. } = body {
            items
        } else {
            slice::from_ref(body)
        };

        let Some((last, rest)) = items.split_last() else {
            return LoweredBlock {
                statements: Vec::new(),
            };
        };

        LoweredBlock {
            statements: self.lower_block_items(rest, last, BlockTail::Value(TailTarget::Return)),
        }
    }

    pub(in crate::lowering) fn lower_block_item<'r>(
        &mut self,
        item: &Expression,
        region: impl IntoIterator<Item = &'r Expression>,
    ) -> Vec<Statement> {
        self.with_rejection_span(item.get_span(), |this| {
            this.lower_block_item_within_span(item, region)
        })
    }

    fn lower_block_item_within_span<'r>(
        &mut self,
        item: &Expression,
        region: impl IntoIterator<Item = &'r Expression>,
    ) -> Vec<Statement> {
        let Expression::Let {
            binding,
            value,
            mode,
            ..
        } = item
        else {
            return self.lower_statement(item);
        };

        let demand = if let Pattern::Identifier {
            binding: Some(id), ..
        } = &binding.pattern
            && mode.else_block().is_none()
            && !binding.is_mutable()
            && has_components(&value.get_type())
        {
            component_demand(region, *id)
        } else {
            None
        };

        let plan = self.build_let_plan(binding, value, mode, demand);
        directed_at(&self.facts, item, plan.statements)
    }

    pub(in crate::lowering) fn lower_statement(
        &mut self,
        expression: &Expression,
    ) -> Vec<Statement> {
        self.with_rejection_span(expression.get_span(), |this| {
            this.lower_statement_within_span(expression)
        })
    }

    #[expect(clippy::wildcard_enum_match_arm)]
    fn lower_statement_within_span(&mut self, expression: &Expression) -> Vec<Statement> {
        match expression {
            Expression::Block { items, .. } if items.is_empty() => Vec::new(),
            Expression::Block { .. } => vec![
                LoweredStatement::Block(
                    self.with_scope(|this| this.lower_block_as_body(expression)),
                )
                .into(),
            ],
            Expression::For {
                binding,
                iterable,
                body,
                ..
            } => self.lower_for_statement(expression, binding, iterable, body),
            Expression::WhileLet {
                pattern,
                scrutinee,
                body,
                ..
            } => self.lower_while_let_statement(expression, pattern, scrutinee, body),
            Expression::Const {
                binding,
                identifier,
                expression: value,
                ty,
                ..
            } => {
                let Some(value) = value.value() else {
                    return vec![
                        LoweredStatement::Block(LoweredBlock { statements: vec![] }).into(),
                    ];
                };
                let statement = LoweredStatement::Const(self.lower_const(
                    identifier,
                    *binding,
                    value,
                    ty,
                    ConstPlacement::Local,
                ));
                directed_at(&self.facts, expression, vec![statement.into()])
            }
            Expression::Struct { .. }
            | Expression::Enum { .. }
            | Expression::TypeAlias { .. }
            | Expression::Interface { .. }
            | Expression::ImplBlock { .. } => {
                unreachable!("the parser rejects item definitions inside function bodies")
            }
            _ => match self.try_lower_directed_statement(expression) {
                Some(statements) => directed_at(&self.facts, expression, statements),
                None => self.lower_expression_statement(expression),
            },
        }
    }

    #[expect(clippy::wildcard_enum_match_arm)]
    fn try_lower_directed_statement(&mut self, expression: &Expression) -> Option<Vec<Statement>> {
        let statements = match expression {
            Expression::If {
                condition,
                consequence,
                alternative,
                ..
            } => self.lower_if(
                condition,
                consequence,
                alternative.as_deref(),
                &PlacePlan::Statement,
            ),
            Expression::Loop { body, .. } => {
                vec![LoweredStatement::Loop(self.lower_infinite_loop(body)).into()]
            }
            Expression::While {
                condition, body, ..
            } => vec![LoweredStatement::Loop(self.lower_while(condition, body)).into()],
            Expression::Continue { .. } => {
                vec![LoweredStatement::Continue(self.queries().current_loop_transfer()).into()]
            }
            Expression::Break { value: None, .. } => self.lower_bare_break(expression),
            Expression::Break {
                value: Some(value), ..
            } => self.build_break_value_plan(value).statements,
            Expression::Return {
                expression: value, ..
            } => self.lower_return(value),
            Expression::Let {
                binding,
                value,
                mode,
                ..
            } => self.build_let_plan(binding, value, mode, None).statements,
            Expression::Assignment {
                target,
                value,
                compound_operator,
                ..
            } => self.build_assignment_plan(target, value, compound_operator.as_ref()),
            Expression::IfLet {
                pattern,
                scrutinee,
                consequence,
                alternative,
                span,
                ..
            } => {
                let implicit_unit = self.facts.checked(expression).implicit_unit();
                let arms =
                    if_let_match_arms(pattern, consequence, alternative, *span, implicit_unit);
                self.lower_match_to_block(scrutinee, &arms, &PlacePlan::Statement)
                    .statements
            }
            Expression::Match { subject, arms, .. } => {
                self.lower_match_to_block(subject, arms, &PlacePlan::Statement)
                    .statements
            }
            Expression::Select { arms, span, .. } => {
                self.lower_select(arms, span, &PlacePlan::Statement)
            }
            Expression::Assert {
                expression: operand,
                ..
            } => vec![self.lower_assert_statement(expression, operand).into()],
            Expression::Call { .. } => {
                let call = test_log_call(&self.facts, expression)?;
                vec![self.lower_test_log_statement(call).into()]
            }
            _ => return None,
        };

        Some(statements)
    }

    fn lower_bare_break(&mut self, expression: &Expression) -> Vec<Statement> {
        let transfer = LoweredStatement::Break(self.queries().current_loop_transfer());
        let wide_result = self
            .scope
            .current_loop()
            .and_then(|loop_context| loop_context.result.clone())
            .filter(|slot| !slot.ty.is_unit());

        match wide_result {
            Some(slot) => {
                let mut statements = self.lower_unit_into(expression, None, &slot.target, &slot.ty);
                statements.push(transfer.into());
                statements
            }
            None => vec![transfer.into()],
        }
    }

    fn lower_expression_statement(&mut self, expression: &Expression) -> Vec<Statement> {
        let statements = if matches!(
            expression,
            Expression::Task { .. } | Expression::Defer { .. }
        ) {
            let value = self.plan_operand(expression, ExpressionContext::value());
            value.into_statements()
        } else if let Expression::Propagate {
            expression: inner, ..
        } = expression
        {
            self.lower_propagate_statement(inner)
        } else {
            self.lower_discard_value(expression)
        };

        directed_at(&self.facts, expression, statements)
    }

    pub(in crate::lowering) fn lower_block_as_body(
        &mut self,
        expression: &Expression,
    ) -> LoweredBlock {
        let items: &[Expression] = if let Expression::Block { items, .. } = expression {
            items
        } else {
            slice::from_ref(expression)
        };
        let statements = match items.split_last() {
            Some((last, rest)) => self.lower_block_items(rest, last, BlockTail::Statement),
            None => Vec::new(),
        };
        LoweredBlock { statements }
    }

    pub(in crate::lowering) fn lower_block_to_place(
        &mut self,
        expression: &Expression,
        place: &PlacePlan,
    ) -> LoweredBlock {
        match place {
            PlacePlan::Statement => self.lower_block_as_body(expression),
            PlacePlan::Return => self.lower_block_to_return(expression),
            PlacePlan::Assign { local, target_ty } => {
                self.lower_block_to_assign(expression, local, target_ty)
            }
        }
    }

    fn lower_block_to_assign(
        &mut self,
        expression: &Expression,
        local: &GoExpression,
        target_ty: &Type,
    ) -> LoweredBlock {
        if expression.get_type().is_option_or_result() {
            return LoweredBlock {
                statements: self.lower_option_result_assignment(local, target_ty, expression),
            };
        }
        LoweredBlock {
            statements: self.lower_block_to_var(expression, local, target_ty),
        }
    }
}

pub(in crate::lowering) enum BlockTail<'a> {
    Statement,
    Value(TailTarget<'a>),
}

pub(in crate::lowering) enum TailTarget<'a> {
    Return,
    Assign {
        target: &'a GoExpression,
        target_ty: &'a Type,
    },
    Try(&'a Fallible),
}

pub(in crate::lowering) enum TailKind {
    Value,
    Unit,
    Diverges,
}

impl PlannerQueries<'_, '_> {}

pub(in crate::lowering) fn directed_at(
    facts: &EmitFacts<'_>,
    expression: &Expression,
    statements: Vec<Statement>,
) -> Vec<Statement> {
    directed_first(facts.source_position(&expression.get_span()), statements)
}

pub(in crate::lowering) fn tail_kind(tail: &Expression) -> TailKind {
    let ty = tail.get_type();
    if ty.is_never() {
        TailKind::Diverges
    } else if produces_no_go_value(tail) {
        TailKind::Unit
    } else {
        TailKind::Value
    }
}
