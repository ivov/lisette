use crate::Planner;
use crate::finish::cleanup::terminal_else::unwrapped_early_exit;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::emit_facts::has_no_go_value;
use crate::lookup::facts::emit_facts::produces_no_go_value;
use crate::lookup::facts::queries::is_scalar_literal;
use crate::lookup::facts::value_layout::ValueLayout;
use crate::lookup::state::enclosing::LoopSlot;
use crate::lowering::abi::slot_conversion::SlotTarget;
use crate::lowering::calls::call_site::CallSite;
use crate::lowering::calls::native_methods::{SliceGrowth, is_clip_safe_path, slice_growth_call};
use crate::lowering::control_flow::branches::Branching;
use crate::lowering::expressions::operand_order::{LaterOperands, SpreadSequenceOptions};
use crate::lowering::patterns::binding_declarations::pattern_binds_name;
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::statements::assignments::PlaceOrdering;
use crate::lowering::statements::assignments::is_lvalue_chain;
use crate::lowering::statements::blocks::{BlockTail, TailTarget, block_items};
use crate::lowering::value_plans::context::{ExpressionContext, FunctionTarget};
use crate::lowering::value_plans::value_plan::PlacePlan;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::{
    AssignForm, Definition, ElseArm, GoUses, LoopHeader, LoweredBlock, LoweredStatement, Statement,
    assign, directed_first, discard, effect_statement, with_setup,
};
use crate::target::ir::evaluation::Effects;
use crate::target::ir::go_expression::{GoBinaryOperator, GoExpressionNode, GoUnaryOperator};
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::prelude::{ConstructorCall, ConstructorKind, Fallible};
use crate::target::ir::values::Stability;
use crate::target::ir::values::{CaptureBoundary, GoExpression};
use crate::target::types::go_type::GoType;
use syntax::ast::{Expression, IfLetAlternative};
use syntax::program::CallOperation;
use syntax::program::SlotOrigin;
use syntax::types::Type;

pub(in crate::lowering) fn unreachable_panic_if_needed(
    place: &PlacePlan,
    is_exhaustive: bool,
) -> Option<Statement> {
    (place.is_return() && !is_exhaustive).then(|| LoweredStatement::UnreachablePanic.into())
}

fn calls_a_function(operation: Option<&CallOperation>) -> bool {
    matches!(
        operation,
        Some(
            CallOperation::Function
                | CallOperation::BoundMethod { .. }
                | CallOperation::UfcsFunction
                | CallOperation::Native { .. }
                | CallOperation::ReceiverMethod { .. }
        )
    )
}

fn fallible_constructor<'e>(
    fallible: &Fallible,
    call: ConstructorCall<'e>,
) -> Option<(&'static str, Option<(&'e Expression, Type)>)> {
    match (call.kind, call.args) {
        (ConstructorKind::Success, [argument]) => Some((
            fallible.ok_constructor(),
            Some((argument, fallible.ok_ty().clone())),
        )),
        (ConstructorKind::Failure, [argument]) if let Some(err_ty) = fallible.err_ty() => {
            Some((fallible.err_constructor(), Some((argument, err_ty.clone()))))
        }
        (ConstructorKind::Failure, []) if fallible.err_ty().is_none() => {
            Some((fallible.err_constructor(), None))
        }
        (ConstructorKind::Success | ConstructorKind::Failure, _) => None,
    }
}

fn simple_assign(target: &GoExpression, value: ValuePlan) -> Vec<Statement> {
    let (setup, value) = value.into_parts();
    with_setup(
        setup,
        LoweredStatement::Assign(AssignForm::Simple {
            target: target.clone(),
            value,
        }),
    )
}

pub(in crate::lowering) fn rebind_trailing_temp(
    statements: &mut [Statement],
    name: &GoIdentifier,
    temp: &GoIdentifier,
) -> bool {
    statements.last_mut().is_some_and(|statement| {
        statement.kind.binds_local(temp) && statement.kind.rename_bound_name(name)
    })
}

pub(in crate::lowering) fn rebind_updated_temp(
    statements: &mut [Statement],
    name: &GoIdentifier,
    temp: &GoIdentifier,
) -> bool {
    let Some(start) = statements.iter().rposition(|s| s.kind.binds_local(temp)) else {
        return false;
    };
    let name_id = name.id().expect("a bound local has an ID");
    let temp_id = temp.id().expect("a bound local has an ID");
    let (head, writes) = statements.split_at_mut(start + 1);
    let copy = &mut head[start];
    let writes_field_of_temp = |statement: &Statement| {
        let LoweredStatement::Assign(AssignForm::Simple { target, value }) = &statement.kind else {
            return false;
        };
        matches!(
            target.node(),
            GoExpressionNode::Selector { base, .. }
                if matches!(base.as_ref(), GoExpressionNode::Identifier(read) if read == temp)
        ) && !value.node().mentions_local(name_id)
            && !value.node().mentions_local(temp_id)
    };

    if writes.is_empty() || !writes.iter().all(writes_field_of_temp) {
        return false;
    }
    if !copy.kind.rename_bound_name(name) {
        return false;
    }
    for write in writes {
        if let LoweredStatement::Assign(AssignForm::Simple { target, .. }) = &mut write.kind
            && let GoExpressionNode::Selector { base, .. } = target.node_mut()
        {
            **base = GoExpressionNode::Identifier(name.clone());
        }
    }
    true
}

pub(in crate::lowering) fn collapse_declared_temp(
    statements: &mut Vec<Statement>,
    name: &GoIdentifier,
    value_has_declared_type: bool,
) {
    let [declaration, rest @ ..] = statements.as_slice() else {
        return;
    };
    let LoweredStatement::VarDeclaration {
        name: declared,
        go_type,
        value: None,
    } = &declaration.kind
    else {
        return;
    };
    if declared != name {
        return;
    }
    if let Some(defined) = define_at_assignment(rest, go_type, name, value_has_declared_type) {
        *statements = defined;
        return;
    }

    let [filler] = rest else {
        return;
    };
    let LoweredStatement::If(plan) = &filler.kind else {
        return;
    };
    if !go_type.is_named("bool") || plan.initializer.is_some() {
        return;
    }
    let ElseArm::Else(else_body) = &plan.else_arm else {
        return;
    };
    let Some(then_value) = single_simple_assign_value(&plan.then_body, name) else {
        return;
    };
    let Some(else_value) = single_simple_assign_value(else_body, name) else {
        return;
    };
    let Some(joined) = join_boolean_branches(&plan.condition, &then_value, &else_value) else {
        return;
    };

    statements.pop();
    statements[0].kind = LoweredStatement::Define(Definition::single(name.clone(), joined));
}

fn define_at_assignment(
    rest: &[Statement],
    go_type: &GoType,
    name: &GoIdentifier,
    value_has_declared_type: bool,
) -> Option<Vec<Statement>> {
    let id = name.id()?;
    let mut defined = match rest {
        [
            Statement {
                line,
                kind: LoweredStatement::If(plan),
            },
        ] => {
            let (plan, body) = unwrapped_early_exit(plan)?;
            let mut defined = vec![Statement {
                line: line.clone(),
                kind: LoweredStatement::If(plan),
            }];
            defined.extend(body.statements);
            defined
        }
        [
            ..,
            Statement {
                kind: LoweredStatement::Assign(AssignForm::Simple { target, .. }),
                ..
            },
        ] if target.as_identifier() == Some(name) => rest.to_vec(),
        _ => return None,
    };

    let Some(Statement {
        line,
        kind: LoweredStatement::Assign(AssignForm::Simple { target, value }),
    }) = defined.pop()
    else {
        return None;
    };
    if target.as_identifier() != Some(name)
        || value.effects().runs_code()
        || !infers_declared_type(go_type, &value, value_has_declared_type)
        || value.node().mentions_local(id)
        || GoUses::of(&defined).contains_identifier(name)
    {
        return None;
    }
    defined.push(Statement {
        line,
        kind: LoweredStatement::Define(Definition::single(name.clone(), value)),
    });
    Some(defined)
}

fn infers_declared_type(
    go_type: &GoType,
    value: &GoExpression,
    value_has_declared_type: bool,
) -> bool {
    if let Some(kind) = value.constant_kind() {
        return kind.is_default_go_type(go_type);
    }
    match value.node() {
        GoExpressionNode::CompositeLiteral {
            go_type: Some(literal_type),
            ..
        } => literal_type.as_ref() == go_type,
        GoExpressionNode::CompositeLiteral { go_type: None, .. }
        | GoExpressionNode::FunctionLiteral { .. } => false,
        GoExpressionNode::Binary { operator, .. } => match operator {
            GoBinaryOperator::Equal
            | GoBinaryOperator::NotEqual
            | GoBinaryOperator::LessThan
            | GoBinaryOperator::LessThanOrEqual
            | GoBinaryOperator::GreaterThan
            | GoBinaryOperator::GreaterThanOrEqual
            | GoBinaryOperator::And
            | GoBinaryOperator::Or => go_type.is_named("bool"),
            GoBinaryOperator::ShiftLeft
            | GoBinaryOperator::ShiftRight
            | GoBinaryOperator::Addition
            | GoBinaryOperator::Subtraction
            | GoBinaryOperator::Multiplication
            | GoBinaryOperator::Division
            | GoBinaryOperator::Remainder
            | GoBinaryOperator::BitwiseAnd
            | GoBinaryOperator::BitwiseOr
            | GoBinaryOperator::BitwiseXor
            | GoBinaryOperator::BitwiseAndNot => value_has_declared_type,
        },
        GoExpressionNode::Unary {
            operator: GoUnaryOperator::Not,
            ..
        } => go_type.is_named("bool"),
        GoExpressionNode::Identifier(_)
        | GoExpressionNode::Qualified { .. }
        | GoExpressionNode::Literal(_)
        | GoExpressionNode::Type(_)
        | GoExpressionNode::Call { .. }
        | GoExpressionNode::Instantiation { .. }
        | GoExpressionNode::Selector { .. }
        | GoExpressionNode::Index { .. }
        | GoExpressionNode::Slice { .. }
        | GoExpressionNode::TypeAssertion { .. }
        | GoExpressionNode::Unary { .. }
        | GoExpressionNode::AddressOf(_)
        | GoExpressionNode::Dereference(_)
        | GoExpressionNode::Conversion { .. }
        | GoExpressionNode::Spread(_)
        | GoExpressionNode::Unreachable => value_has_declared_type && !go_type.is_channel(),
    }
}

fn single_simple_assign_value(body: &LoweredBlock, name: &GoIdentifier) -> Option<GoExpression> {
    let [
        Statement {
            kind: LoweredStatement::Assign(assign),
            ..
        },
    ] = body.statements.as_slice()
    else {
        return None;
    };

    let AssignForm::Simple { target, value } = assign else {
        return None;
    };
    (target.as_identifier() == Some(name) && !value.effects().runs_code()).then(|| value.clone())
}

fn join_boolean_branches(
    condition: &GoExpression,
    then_value: &GoExpression,
    else_value: &GoExpression,
) -> Option<GoExpression> {
    let and = |left: GoExpression, right: GoExpression| {
        GoExpression::binary(left, GoBinaryOperator::And, right)
    };
    let or = |left: GoExpression, right: GoExpression| {
        GoExpression::binary(left, GoBinaryOperator::Or, right)
    };
    let not = |operand: &GoExpression| GoExpression::unary(GoUnaryOperator::Not, operand.clone());
    Some(match (then_value.as_boolean(), else_value.as_boolean()) {
        (Some(true), Some(false)) => condition.clone(),
        (Some(false), Some(true)) => not(condition),
        (Some(true), Some(true)) | (Some(false), Some(false)) => return None,
        (_, Some(false)) => and(condition.clone(), then_value.clone()),
        (Some(true), _) => or(condition.clone(), else_value.clone()),
        (Some(false), _) => and(not(condition), else_value.clone()),
        (_, Some(true)) => or(not(condition), then_value.clone()),
        _ => return None,
    })
}

pub(in crate::lowering) fn requires_temp_var(expression: &Expression) -> bool {
    match expression {
        Expression::If { .. }
        | Expression::IfLet { .. }
        | Expression::Match { .. }
        | Expression::Select { .. } => Branching::of(expression).is_some(),
        Expression::Block { .. }
        | Expression::Loop { .. }
        | Expression::Propagate { .. }
        | Expression::TryBlock { .. } => true,
        Expression::Literal { .. }
        | Expression::Lambda { .. }
        | Expression::Let { .. }
        | Expression::Identifier { .. }
        | Expression::Call { .. }
        | Expression::Tuple { .. }
        | Expression::StructCall { .. }
        | Expression::DotAccess { .. }
        | Expression::Assignment { .. }
        | Expression::Return { .. }
        | Expression::RecoverBlock { .. }
        | Expression::Binary { .. }
        | Expression::Unary { .. }
        | Expression::Paren { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. }
        | Expression::For { .. }
        | Expression::Break { .. }
        | Expression::Continue { .. }
        | Expression::Reference { .. }
        | Expression::IndexedAccess { .. }
        | Expression::Task { .. }
        | Expression::Defer { .. }
        | Expression::Assert { .. }
        | Expression::Unit { .. }
        | Expression::Range { .. }
        | Expression::Cast { .. }
        | declaration_expression!() => false,
    }
}

pub(in crate::lowering) fn expression_contains_binding(
    expression: &Expression,
    name: &str,
) -> bool {
    use syntax::ast::SelectArm;
    match expression {
        Expression::IfLet {
            pattern,
            consequence,
            alternative,
            ..
        } => {
            pattern_binds_name(pattern, name)
                || expression_contains_binding(consequence, name)
                || alternative
                    .expression()
                    .is_some_and(|alternative| expression_contains_binding(alternative, name))
        }
        Expression::Match { arms, .. } => arms
            .iter()
            .any(|arm| pattern_binds_name(&arm.pattern, name)),
        Expression::Block { items, .. } => items.iter().any(|item| {
            let Expression::Let { binding, .. } = item else {
                return false;
            };
            pattern_binds_name(&binding.pattern, name)
        }),
        Expression::If {
            consequence,
            alternative,
            ..
        } => {
            expression_contains_binding(consequence, name)
                || alternative
                    .as_deref()
                    .is_some_and(|alternative| expression_contains_binding(alternative, name))
        }
        Expression::Select { arms, .. } => arms.iter().any(|arm| match arm {
            SelectArm::Receive { binding, .. } => pattern_binds_name(binding, name),
            SelectArm::MatchReceive { arms, .. } => {
                arms.iter().any(|a| pattern_binds_name(&a.pattern, name))
            }
            SelectArm::Send { .. } | SelectArm::WildCard { .. } => false,
        }),
        Expression::Loop { body, .. } => expression_contains_binding(body, name),
        Expression::Literal { .. }
        | Expression::Lambda { .. }
        | Expression::Let { .. }
        | Expression::Identifier { .. }
        | Expression::Call { .. }
        | Expression::Tuple { .. }
        | Expression::StructCall { .. }
        | Expression::DotAccess { .. }
        | Expression::Assignment { .. }
        | Expression::Return { .. }
        | Expression::Propagate { .. }
        | Expression::TryBlock { .. }
        | Expression::RecoverBlock { .. }
        | Expression::Binary { .. }
        | Expression::Unary { .. }
        | Expression::Paren { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. }
        | Expression::For { .. }
        | Expression::Break { .. }
        | Expression::Continue { .. }
        | Expression::Reference { .. }
        | Expression::IndexedAccess { .. }
        | Expression::Task { .. }
        | Expression::Defer { .. }
        | Expression::Assert { .. }
        | Expression::Unit { .. }
        | Expression::Range { .. }
        | Expression::Cast { .. }
        | declaration_expression!() => false,
    }
}

impl<'p> Planner<'p> {
    pub(in crate::lowering) fn lower_discard_value(
        &mut self,
        value: &Expression,
    ) -> Vec<Statement> {
        self.record_converted_value(value);

        if is_side_effect_free_discard(&self.facts, value) {
            self.conversions.record_dropped_code(value.get_span());
            return Vec::new();
        }

        if let Expression::Propagate { expression, .. } = value {
            return self.lower_propagate_statement(expression);
        }

        let value_ty = value.get_type();
        if value_ty.is_never() {
            return self.lower_never_value(value);
        }
        if produces_no_go_value(value) {
            return self.lower_valueless_discard(value);
        }

        if let Expression::Call { .. } = value {
            let mut statements: Vec<Statement> = Vec::new();
            if let Some(call) = self.try_plan_go_call_discarded(&mut statements, value) {
                statements.extend(effect_statement(call));
                return statements;
            }
        }

        let operand = self.plan_operand(value, ExpressionContext::value());
        let (mut statements, value_operand) = operand.into_parts();
        if statements.is_empty() && value_operand.constant_kind().is_some() {
            self.conversions.record_dropped_code(value.get_span());
            return statements;
        }
        if calls_a_function(self.facts.call_operation(value))
            && matches!(value, Expression::Call { .. })
            && value_operand.stands_as_a_statement()
        {
            statements.extend(effect_statement(value_operand));
        } else {
            let value_operand = self.queries().typed_constant(value_operand, &value_ty);
            statements.push(discard(value_operand));
        }
        statements
    }

    fn lower_valueless_discard(&mut self, value: &Expression) -> Vec<Statement> {
        if matches!(
            value,
            Expression::If { .. } | Expression::IfLet { .. } | Expression::Match { .. }
        ) {
            return self.lower_statement(value);
        }
        let operand = self.plan_operand(value, ExpressionContext::value());
        let (mut statements, value_operand) = operand.into_setup_and_value();
        let Some(value_operand) = value_operand else {
            return statements;
        };
        let effects = value_operand.effects();
        let reads_or_acts = !effects.can_erase() || effects.reads() != Stability::Fixed;
        if reads_or_acts {
            if matches!(value, Expression::Call { .. }) && value_operand.stands_as_a_statement() {
                statements.extend(effect_statement(value_operand));
            } else {
                statements.push(discard(value_operand));
            }
        }
        statements
    }

    pub(in crate::lowering) fn lower_assign(
        &mut self,
        expression: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        if expression.get_type().is_option_or_result() {
            return self.lower_option_result_assignment(target, target_ty, expression);
        }

        if let Expression::Loop { body, .. } = expression {
            let slot = LoopSlot {
                target: target.clone(),
                ty: target_ty.clone(),
            };
            let plan = self.with_loop(Some(slot), |this| {
                this.lower_loop_with_header(LoopHeader::Infinite, body)
            });
            return vec![LoweredStatement::Loop(plan).into()];
        }

        self.lower_braced_block_to_var(expression, target, target_ty)
    }

    fn lower_plain_assign(
        &mut self,
        target: &GoExpression,
        target_ty: &Type,
        expression: &Expression,
    ) -> Vec<Statement> {
        let value = self.plan_into_slot(
            expression,
            ExpressionContext::value(),
            SlotTarget::Layout(target_ty),
        );
        simple_assign(target, value)
    }

    pub(in crate::lowering) fn lower_option_result_assignment(
        &mut self,
        target: &GoExpression,
        target_ty: &Type,
        expression: &Expression,
    ) -> Vec<Statement> {
        let Some(fallible) = Fallible::from_type(target_ty) else {
            return self.lower_plain_assign(target, target_ty, expression);
        };

        let actual_expression = if let Expression::Block { items, .. } = expression
            && let [item] = items.as_slice()
        {
            item
        } else {
            expression
        };
        let line = self.facts.source_position(&actual_expression.get_span());

        let statements = if let Some(call) = fallible.constructor_call(actual_expression) {
            let Some((constructor_name, constructor_arg)) = fallible_constructor(&fallible, call)
            else {
                return directed_first(
                    line,
                    self.lower_plain_assign(target, target_ty, expression),
                );
            };
            let value =
                self.plan_fallible_constructor(&fallible, constructor_name, constructor_arg);
            simple_assign(target, value)
        } else if matches!(
            actual_expression,
            Expression::Call { .. } | Expression::Identifier { .. }
        ) {
            self.lower_plain_assign(target, target_ty, expression)
        } else {
            self.lower_block_to_var(expression, target, target_ty)
        };

        directed_first(line, statements)
    }

    fn plan_fallible_constructor(
        &mut self,
        fallible: &Fallible,
        constructor_name: &str,
        constructor_arg: Option<(&Expression, Type)>,
    ) -> ValuePlan {
        let Some((constructor_arg, payload_ty)) = constructor_arg else {
            let call = self
                .queries()
                .fallible_call(fallible, constructor_name, Vec::new());
            return ValuePlan::computed(Vec::new(), call);
        };
        let (arg_setup, argument) = self
            .plan_into_slot(
                constructor_arg,
                ExpressionContext::value(),
                SlotTarget::Layout(&payload_ty),
            )
            .into_parts();

        let call = self
            .queries()
            .fallible_call(fallible, constructor_name, vec![argument]);
        ValuePlan::plain_call(arg_setup, call)
    }

    pub(in crate::lowering) fn lower_block_to_var(
        &mut self,
        expression: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        if matches!(expression, Expression::Block { .. }) {
            self.with_binding_frame(|this| this.lower_items_to_var(expression, target, target_ty))
        } else {
            self.lower_items_to_var(expression, target, target_ty)
        }
    }

    fn lower_braced_block_to_var(
        &mut self,
        expression: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        if !matches!(expression, Expression::Block { items, .. } if items.len() > 1) {
            return self.lower_block_to_var(expression, target, target_ty);
        }
        let statements =
            self.with_scope(|this| this.lower_items_to_var(expression, target, target_ty));
        vec![LoweredStatement::Block(LoweredBlock { statements }).into()]
    }

    fn lower_items_to_var(
        &mut self,
        expression: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        let (rest, last) = block_items(expression);
        self.with_assign_target(target, |this| {
            this.lower_block_items(
                rest,
                &last,
                BlockTail::Value(TailTarget::Assign { target, target_ty }),
            )
        })
    }

    pub(in crate::lowering) fn lower_unit_into(
        &mut self,
        source: &Expression,
        effect: Option<&Expression>,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        let mut statements = Vec::new();
        if let Some(effect) = effect {
            let effects = self.lower_statement(effect);
            statements.extend(
                effects
                    .into_iter()
                    .filter(|effect| !renders_nothing(effect)),
            );
        }
        statements.push(assign(
            target.clone(),
            self.unit_value(Some(source), Some(target_ty)),
        ));
        statements
    }

    pub(in crate::lowering) fn lower_assign_unit_tail(
        &mut self,
        last: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        if let Expression::Unit { .. } = last {
            return vec![assign(
                target.clone(),
                self.unit_value(Some(last), Some(target_ty)),
            )];
        }
        if target_ty.is_unit()
            && let Some(statements) = self.try_lower_nested_into(last, target, target_ty)
        {
            return statements;
        }
        self.lower_unit_into(last, Some(last), target, target_ty)
    }

    fn try_lower_nested_into(
        &mut self,
        last: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Option<Vec<Statement>> {
        if matches!(last, Expression::Block { .. }) {
            return Some(self.lower_assign(last, target, target_ty));
        }
        let branching = Branching::of(last)?;
        let place = PlacePlan::Assign {
            local: target,
            target_ty,
        };
        Some(self.lower_branching_to_block(branching, &place).statements)
    }

    pub(in crate::lowering) fn lower_assign_value_tail(
        &mut self,
        last: &Expression,
        target: &GoExpression,
        target_ty: &Type,
    ) -> Vec<Statement> {
        if let Some(statements) = self
            .try_lower_slice_growth_to_var(target, last)
            .or_else(|| self.try_lower_nested_into(last, target, target_ty))
        {
            return statements;
        }
        if let Some(layout) = target
            .as_identifier()
            .and_then(|local| self.scope.local_layout(local))
            .cloned()
        {
            let value = self.plan_into_slot(
                last,
                ExpressionContext::value().with_function_slot(&layout, SlotOrigin::GoField),
                SlotTarget::Go { target: &layout },
            );
            check_function_form("join tail", last, &value, &layout);
            return simple_assign(target, value);
        }
        let (function_target, origin) = self.facts.function_slot(target_ty, None);
        let value = self.plan_into_slot(
            last,
            ExpressionContext::value().with_function_slot(&function_target, origin),
            SlotTarget::Layout(target_ty),
        );
        check_function_form("join tail", last, &value, &function_target);
        simple_assign(target, value)
    }

    fn try_lower_slice_growth_to_var(
        &mut self,
        target: &GoExpression,
        last: &Expression,
    ) -> Option<Vec<Statement>> {
        let site = CallSite::of(last)?;
        let (growth, receiver) = slice_growth_method(&self.facts, site.callee)?;

        let (value, mut statements) = if is_lvalue_chain(&self.facts, receiver) {
            self.lower_slice_growth_in_place(target, site, growth, receiver)
        } else {
            let (setup, value) = self
                .plan_value(last, ExpressionContext::value())
                .into_parts();
            (value, setup)
        };

        statements.extend(simple_assign(
            target,
            ValuePlan::computed(Vec::new(), value),
        ));
        Some(statements)
    }

    fn lower_slice_growth_in_place(
        &mut self,
        target: &GoExpression,
        site: CallSite<'_>,
        growth: SliceGrowth,
        receiver: &Expression,
    ) -> (GoExpression, Vec<Statement>) {
        let (arguments, ordering) = self.lower_growth_args(site.expression, site.args, site.spread);
        let mut capture: Vec<Statement> = Vec::new();
        let receiver_place =
            self.plan_place(&mut capture, receiver, PlaceOrdering::before(&ordering));
        let target_differs = receiver_place.node() != target.node();
        let receiver_read = ValuePlan::computed(Vec::new(), receiver_place.clone())
            .with_stability(self.queries().path_read_stability(&receiver_place));
        let arguments_effects = arguments
            .iter()
            .fold(Effects::default(), |effects, argument| {
                effects.union(argument.effects())
            });
        let mut later = LaterOperands::sequenced(
            ordering.setup(),
            arguments_effects.with_known_reads(arguments_effects.reads()),
        );
        let receiver = if target_differs
            && !arguments.is_empty()
            && (!is_clip_safe_path(&receiver_place) || later.prepend(&receiver_read))
        {
            GoExpression::identifier(self.hoist_temp(&mut capture, "recv", receiver_place))
        } else {
            receiver_place
        };

        capture.extend(ordering.into_statements());
        let value = if target_differs {
            self.detach_slice_growth(&mut capture, growth, receiver, &arguments, site.ty)
        } else {
            slice_growth_call(growth, receiver, &arguments)
        };

        (value, capture)
    }

    fn lower_growth_args(
        &mut self,
        call: &Expression,
        args: &[Expression],
        spread: Option<&Expression>,
    ) -> (Vec<GoExpression>, ValuePlan) {
        let operands: Vec<ValuePlan> = args
            .iter()
            .map(|argument| self.plan_composite_value(argument, ExpressionContext::value()))
            .collect();

        let spread_operand = spread.map(|spread| self.plan_copied_spread(spread));
        let plan = spread
            .and_then(|_| CallSite::of(call))
            .map(|site| self.queries().plan_call(site));
        let wrap_to_any = plan
            .as_ref()
            .is_some_and(|plan| plan.resolved.abi.spread_wraps_to_any(spread));
        let combine = plan.and_then(|plan| plan.resolved.abi.variadic_combine(0));
        let sequenced = self.sequence_with_spread_values(
            operands,
            spread_operand,
            SpreadSequenceOptions {
                wrap_to_any,
                combine,
                boundary: CaptureBoundary::SiblingSequence,
            },
        );

        let ordering = ValuePlan::without_value(sequenced.setup);
        (sequenced.values, ordering)
    }

    pub(in crate::lowering) fn plan_to_operand_temp(
        &mut self,
        expression: &Expression,
        ty: &Type,
        context: ExpressionContext<'_>,
    ) -> ValuePlan {
        if let Expression::Block { .. } = expression {
            if has_no_go_value(ty) {
                return ValuePlan::without_value(self.lower_block_as_body(expression).statements);
            }
            let slot = self
                .facts
                .value_use_slot(expression)
                .expect("a block in a value position has a slot type");
            let (result_var, declaration, layout) =
                self.declare_join_temp(expression, slot, context);
            let target = GoExpression::identifier(result_var.clone());
            let mut statements = vec![declaration];
            statements.extend(self.lower_braced_block_to_var(expression, &target, slot));
            return with_join_layout(ValuePlan::captured(statements, result_var), layout);
        }
        if let Expression::Loop { body, .. } = expression {
            return self.plan_loop_as_operand_temp(body, ty);
        }
        let (result_var, declaration, layout) = self.declare_join_temp(expression, ty, context);
        let mut statements = vec![declaration];
        let target = GoExpression::identifier(result_var.clone());
        statements.extend(self.lower_assign(expression, &target, ty));
        with_join_layout(ValuePlan::captured(statements, result_var), layout)
    }

    pub(in crate::lowering) fn declare_join_temp(
        &mut self,
        expression: &Expression,
        slot: &Type,
        context: ExpressionContext<'_>,
    ) -> (GoIdentifier, Statement, Option<ValueLayout>) {
        let (result_var, declaration, join_target) = match self
            .join_function_target(expression, slot, context)
        {
            Some(target) => {
                let (result_var, declaration) = self.operand_temp_declaration_of(target.clone());
                (result_var, declaration, Some(target))
            }
            None => {
                let (result_var, declaration) = self.operand_temp_declaration(slot);
                (result_var, declaration, None)
            }
        };
        let layout = join_target.or_else(|| {
            self.facts
                .resolve_to_function_type(slot)
                .map(|_| self.facts.function_slot(slot, None).0)
        });
        (result_var, declaration, layout)
    }

    pub(in crate::lowering) fn join_function_target(
        &self,
        expression: &Expression,
        ty: &Type,
        context: ExpressionContext<'_>,
    ) -> Option<ValueLayout> {
        self.facts.resolve_to_function_type(ty)?;
        let target = match context.function_target() {
            FunctionTarget::Function(layout) => ValueLayout::Function {
                function_type: ty.clone(),
                layout: layout.clone(),
            },
            FunctionTarget::Storage if !context.forces_tagged_go_function() => {
                self.queries().known_function_layout(expression)?
            }
            FunctionTarget::Storage | FunctionTarget::Any => return None,
        };
        let (storage, _) = self.facts.function_slot(ty, None);
        (!target
            .underlying()
            .same_representation(storage.underlying()))
        .then_some(target)
    }

    pub(in crate::lowering) fn build_break_value_plan(
        &mut self,
        break_value: &Expression,
    ) -> LoweredBlock {
        let loop_slot = self
            .scope
            .current_loop()
            .and_then(|loop_context| loop_context.result.clone());
        if let Some(slot) = loop_slot {
            let mut statements = self.lower_assign(break_value, &slot.target, &slot.ty);
            statements.push(LoweredStatement::Break(self.queries().current_loop_transfer()).into());
            return LoweredBlock { statements };
        }
        let mut statements = self.lower_discard_value(break_value);
        statements.push(LoweredStatement::Break(self.queries().current_loop_transfer()).into());
        LoweredBlock { statements }
    }
}

fn slice_growth_method<'e>(
    facts: &EmitFacts<'_>,
    function: &'e Expression,
) -> Option<(SliceGrowth, &'e Expression)> {
    let Expression::DotAccess { expression, .. } = function else {
        return None;
    };
    let growth = SliceGrowth::of(facts.checked(function).callee().native()?)?;
    Some((growth, expression))
}

#[expect(clippy::wildcard_enum_match_arm)]
fn is_side_effect_free_discard<'a>(facts: &EmitFacts<'a>, expression: &Expression) -> bool {
    match expression {
        Expression::Unit { .. } => true,
        _ if is_zero_call(facts, expression) => true,
        Expression::Literal { .. } => is_scalar_literal(expression),
        _ => false,
    }
}

pub(in crate::lowering) fn is_zero_call<'a>(
    facts: &EmitFacts<'a>,
    expression: &Expression,
) -> bool {
    matches!(facts.call_operation(expression), Some(CallOperation::Zero))
}

fn renders_nothing(statement: &Statement) -> bool {
    match &statement.kind {
        LoweredStatement::Block(block) => block.statements.iter().all(renders_nothing),
        LoweredStatement::If(_)
        | LoweredStatement::Loop(_)
        | LoweredStatement::Break(_)
        | LoweredStatement::Continue(_)
        | LoweredStatement::Const(_)
        | LoweredStatement::Return(_)
        | LoweredStatement::Assign(_)
        | LoweredStatement::Async { .. }
        | LoweredStatement::Select(_)
        | LoweredStatement::Switch(_)
        | LoweredStatement::Define(_)
        | LoweredStatement::VarDeclaration { .. }
        | LoweredStatement::Discard { .. }
        | LoweredStatement::ExpressionStatement { .. }
        | LoweredStatement::UnreachablePanic => false,
    }
}

impl<'p> PlannerQueries<'_, 'p> {
    pub(in crate::lowering) fn is_unit_call(&self, expression: &Expression) -> bool {
        expression.get_type().is_unit()
            && self
                .facts
                .call_operation(expression)
                .is_some_and(|operation| *operation != CallOperation::Zero)
    }
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn join_layout(&self, expression: &Expression) -> Option<ValueLayout> {
        let mut values = Vec::new();
        collect_branch_values(expression, &mut values)?;
        let mut layouts = values
            .into_iter()
            .map(|value| self.known_function_layout(value));
        let first = layouts.next()??;
        layouts
            .all(|layout| {
                layout.is_some_and(|layout| {
                    layout.underlying().same_representation(first.underlying())
                })
            })
            .then_some(first)
    }
}

pub(in crate::lowering) fn check_function_form(
    role: &str,
    expression: &Expression,
    value: &ValuePlan,
    expected: &ValueLayout,
) {
    if !cfg!(debug_assertions) {
        return;
    }
    let ValueLayout::Function {
        layout: expected, ..
    } = expected.underlying()
    else {
        return;
    };
    let Some(ValueLayout::Function {
        layout: carried, ..
    }) = value.layout().map(ValueLayout::underlying)
    else {
        panic!("internal error: the {role} `{expression:?}` carries no function layout");
    };
    assert!(
        carried.same_representation(expected),
        "internal error: the {role} `{expression:?}` has the form {carried:?}, but {expected:?} is expected"
    );
}

fn with_join_layout(plan: ValuePlan, layout: Option<ValueLayout>) -> ValuePlan {
    match layout {
        Some(layout) => plan.with_layout(layout),
        None => plan,
    }
}

fn collect_branch_values<'e>(
    expression: &'e Expression,
    values: &mut Vec<&'e Expression>,
) -> Option<()> {
    let expression = expression.unwrap_parens();
    if let Expression::If {
        consequence,
        alternative,
        ..
    } = expression
    {
        collect_branch_values(consequence, values)?;
        return collect_branch_values(alternative.as_deref()?, values);
    }
    if let Expression::IfLet {
        consequence,
        alternative,
        ..
    } = expression
    {
        let IfLetAlternative::Present { expression, .. } = alternative else {
            return None;
        };
        collect_branch_values(consequence, values)?;
        return collect_branch_values(expression, values);
    }
    if let Expression::Match { arms, .. } = expression {
        return arms
            .iter()
            .try_for_each(|arm| collect_branch_values(&arm.expression, values));
    }
    if let Expression::Block { items, .. } = expression {
        return collect_branch_values(items.last()?, values);
    }
    if matches!(
        expression,
        Expression::Select { .. } | Expression::Loop { .. }
    ) {
        return None;
    }
    values.push(expression);
    Some(())
}
