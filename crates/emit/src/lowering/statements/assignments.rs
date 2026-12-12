use crate::Planner;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::queries::native_kind;
use crate::lookup::facts::queries::{is_clone_container, is_order_sensitive};
use crate::lookup::facts::value_layout::ValueLayout;
use crate::lookup::state::bindings::BindingValue;
use crate::lowering::abi::slot_conversion::{SlotConversion, SlotTarget};
use crate::lowering::calls::split_native_receiver;
use crate::lowering::expressions::access::dot_access_site::DotAccessSite;
use crate::lowering::expressions::access::place::Place;
use crate::lowering::expressions::operand_order::LaterOperands;
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::with_setup;
use crate::target::ir::bodies::{AssignForm, CompoundKind, LoweredStatement, Statement, define};
use crate::target::ir::go_expression::GoExpressionNode;
use crate::target::ir::values::GoExpression;
use crate::target::names::go_name::MemberSpelling;
use syntax::EcoString;
use syntax::ast::Literal;
use syntax::ast::{BinaryOperator, Expression, IdentifierResolution, UnaryOperator};
use syntax::program::{
    CallOperation, Definition, SlotOrigin, go_boundary_converts_container,
    go_boundary_copies_storage,
};
use syntax::resolution::NativeTypeKind;
use syntax::types::Type;

#[derive(Clone, Copy)]
pub(in crate::lowering) struct PlaceOrdering<'a> {
    right_hand_side: Option<&'a ValuePlan>,
    read_twice: bool,
}

impl<'a> PlaceOrdering<'a> {
    pub(in crate::lowering) fn before(right_hand_side: &'a ValuePlan) -> Self {
        Self {
            right_hand_side: Some(right_hand_side),
            read_twice: false,
        }
    }

    pub(in crate::lowering) fn alone() -> Self {
        Self {
            right_hand_side: None,
            read_twice: false,
        }
    }

    fn read_twice(self) -> Self {
        Self {
            read_twice: true,
            ..self
        }
    }

    fn later(self) -> LaterOperands {
        self.right_hand_side
            .map_or_else(LaterOperands::default, |value| {
                LaterOperands::sequenced(value.setup(), value.effects())
            })
    }

    fn pins(self, plan: &ValuePlan) -> bool {
        self.later().prepend(plan) || (self.read_twice && plan.effects().must_evaluate_once())
    }
}

impl Planner<'_> {
    pub(in crate::lowering) fn build_assignment_plan(
        &mut self,
        target: &Expression,
        value: &Expression,
        compound_operator: Option<&BinaryOperator>,
    ) -> Vec<Statement> {
        if value.get_type().is_never() {
            let mut statements = self.lower_target_operands(target);
            statements.extend(self.lower_never_value(value));
            return statements;
        }

        if let Some((operator, rhs)) = detect_compound_assignment(target, value, compound_operator)
        {
            return self.build_compound_assignment_plan(target, operator, rhs);
        }

        if self.queries().target_binds_to_discard(target) {
            return self.lower_discard_value(value);
        }

        self.build_simple_assignment(target, value)
    }

    fn build_simple_assignment(
        &mut self,
        target: &Expression,
        value: &Expression,
    ) -> Vec<Statement> {
        let go_field_slot = self
            .queries()
            .go_place_layout(target)
            .or_else(|| self.queries().go_physical_expression_layout(target));

        let target_ty = target.get_type();
        let (value, prepared) = match &go_field_slot {
            Some(layout) => match self.go_storage_value(value, &target_ty, layout) {
                GoStorageValue::Planned(plan) => (value, Some(*plan)),
                GoStorageValue::Value(value) => (value, None),
            },
            None => (value, None),
        };
        let origin = if go_field_slot.is_some() {
            SlotOrigin::Lisette
        } else {
            self.facts
                .function_type_origin(&target_ty, SlotOrigin::Lisette)
        };
        let function_target = match &go_field_slot {
            Some(layout) => layout.clone(),
            None => self.facts.value_layout(&target_ty, origin),
        };
        let value_context = ExpressionContext::value()
            .with_function_slot(&function_target, origin)
            .with_assigned_place(target);
        let (right_hand_side, conversion) = match prepared {
            Some(plan) => (plan, SlotConversion::identity()),
            None => {
                let slot = SlotTarget::go_or_layout(go_field_slot.as_ref(), &target_ty);
                self.plan_into_slot_deferred(value, value_context, slot)
            }
        };
        let (target_capture, target_place) =
            self.capture_assignment_target(target, PlaceOrdering::before(&right_hand_side));
        let (value_setup, value_go) = right_hand_side.into_parts();
        let mut setup = target_capture;
        setup.extend(value_setup);
        let value = conversion.apply(self, &mut setup, value_go);

        with_setup(
            setup,
            LoweredStatement::Assign(AssignForm::Simple {
                target: target_place,
                value,
            }),
        )
    }

    pub(in crate::lowering) fn go_storage_value<'e>(
        &mut self,
        value: &'e Expression,
        slot_ty: &Type,
        slot: &ValueLayout,
    ) -> GoStorageValue<'e> {
        let lookup = self.facts.type_query_lookup();
        let value = 'storage: {
            if !go_boundary_copies_storage(slot_ty, SlotOrigin::GoField, lookup)
                || slot.same_representation(&self.facts.value_layout(slot_ty, SlotOrigin::Lisette))
            {
                break 'storage value;
            }
            let unwrapped = value.unwrap_parens();
            if is_lvalue_chain(&self.facts, unwrapped)
                && self
                    .queries()
                    .go_place_layout(unwrapped)
                    .is_some_and(|source| source.same_representation(slot))
            {
                let mut setup = Vec::new();
                let place = self.plan_place(&mut setup, unwrapped, PlaceOrdering::alone());
                return GoStorageValue::Planned(Box::new(ValuePlan::computed(setup, place)));
            }
            if let Some(receiver) = self.queries().clone_receiver(unwrapped)
                && is_lvalue_chain(&self.facts, receiver)
                && self.queries().go_place_layout(receiver).is_none()
                && clone_layers_convert(&receiver.get_type(), lookup)
            {
                break 'storage receiver;
            }
            value
        };
        match self.try_plan_option_literal_into_layout(value, slot) {
            Some(literal) => GoStorageValue::Planned(Box::new(literal)),
            None => GoStorageValue::Value(value),
        }
    }

    fn lower_target_operands(&mut self, target: &Expression) -> Vec<Statement> {
        match Place::of(&self.facts, target) {
            Place::Name { .. } => Vec::new(),
            Place::Field(DotAccessSite {
                receiver: inner, ..
            })
            | Place::Deref { pointee: inner } => self.lower_target_operands(inner),
            Place::Index { base, index } => {
                let mut statements = self.lower_target_operands(base);
                statements.extend(self.lower_target_operands(index));
                statements
            }
            Place::Value if matches!(target, Expression::Literal { .. }) => Vec::new(),
            Place::ReferenceCall | Place::Value => self.lower_discard_value(target),
        }
    }

    fn build_compound_assignment_plan(
        &mut self,
        target: &Expression,
        source_operator: &BinaryOperator,
        rhs: &Expression,
    ) -> Vec<Statement> {
        let is_inc_dec = is_literal_one(rhs)
            && matches!(
                source_operator,
                BinaryOperator::Addition | BinaryOperator::Subtraction
            );
        if is_inc_dec {
            let kind = if *source_operator == BinaryOperator::Addition {
                CompoundKind::Increment
            } else {
                CompoundKind::Decrement
            };
            let (target_capture, target_place) =
                self.capture_assignment_target(target, PlaceOrdering::alone());
            return with_setup(
                target_capture,
                LoweredStatement::Assign(AssignForm::Compound {
                    target: target_place,
                    kind,
                }),
            );
        }

        let right_hand_side = self.plan_operand(rhs, ExpressionContext::value());
        let mut ordering = PlaceOrdering::before(&right_hand_side);
        let needs_left_pin = ordering
            .later()
            .can_change(self.queries().place_read_stability(target));
        if needs_left_pin {
            ordering = ordering.read_twice();
        }
        let (mut target_capture, target_place) = self.capture_assignment_target(target, ordering);
        let pinned_left = needs_left_pin.then(|| {
            let temp = self.fresh_declared("left");
            target_capture.push(define(temp.clone(), target_place.clone()));
            GoExpression::identifier(temp)
        });
        let (rhs_setup, rhs) = right_hand_side.into_parts();
        target_capture.extend(rhs_setup);
        let operator = source_operator.into();
        let assignment = match pinned_left {
            Some(left) => AssignForm::Simple {
                target: target_place,
                value: GoExpression::binary(left, operator, rhs),
            },
            None => AssignForm::Compound {
                target: target_place,
                kind: CompoundKind::OperatorAssign { operator, rhs },
            },
        };

        with_setup(target_capture, LoweredStatement::Assign(assignment))
    }

    fn capture_assignment_target(
        &mut self,
        target: &Expression,
        ordering: PlaceOrdering,
    ) -> (Vec<Statement>, GoExpression) {
        let mut target_capture: Vec<Statement> = Vec::new();
        let target = self.plan_place(&mut target_capture, target, ordering);
        (target_capture, target)
    }

    pub(in crate::lowering) fn plan_place(
        &mut self,
        setup: &mut Vec<Statement>,
        expression: &Expression,
        ordering: PlaceOrdering,
    ) -> GoExpression {
        match Place::of(&self.facts, expression) {
            Place::Name { value, resolution } => self.plan_identifier_place(value, resolution),
            Place::Field(site) => self.plan_dot_place(setup, site, ordering),
            Place::Index { base, index } => self.plan_indexed_place(setup, base, index, ordering),
            Place::Deref { pointee } => self.plan_deref_lvalue(setup, pointee, ordering),
            Place::ReferenceCall => self.place_operand(setup, expression, "ref", ordering),
            Place::Value => unreachable!(
                "assignment target has no Go place at {:?}: {:?}",
                expression.get_span(),
                expression
            ),
        }
    }

    fn plan_identifier_place(
        &self,
        value: &EcoString,
        resolution: &IdentifierResolution,
    ) -> GoExpression {
        match self
            .scope
            .resolve_identifier_with_resolution(value, resolution)
            .and_then(BindingValue::as_go_identifier)
        {
            Some(identifier) => GoExpression::identifier(identifier.clone()),
            None => {
                assert!(
                    resolution.binding_id().is_none(),
                    "assignment target has no local identity: {value}"
                );
                GoExpression::external_name(value.to_string())
            }
        }
    }

    fn plan_dot_place(
        &mut self,
        setup: &mut Vec<Statement>,
        site: DotAccessSite<'_>,
        ordering: PlaceOrdering,
    ) -> GoExpression {
        let DotAccessSite {
            receiver: base,
            member,
            resolution,
            ..
        } = site;
        let expression_ty = base.get_type();
        if let Some(package) = expression_ty.as_import_namespace() {
            let field = self.facts.dot_member_go_name(
                base,
                &expression_ty,
                member,
                resolution,
                MemberSpelling::Plain,
            );

            return GoExpression::qualified(self.queries().package_use_for_package(package), field);
        }
        let elided_deref = base
            .deref_inner()
            .filter(|inner| !inner.get_type().points_to_ref());
        let base_value = if let Some(inner) = elided_deref {
            self.place_operand(setup, inner, "ref", ordering)
        } else if reads_through_reference(base) || !Place::of(&self.facts, base).is_place() {
            self.place_operand(setup, base, "ref", ordering)
        } else {
            self.plan_place(setup, base, ordering)
        };

        if let Some(access) = self.queries().try_plan_tuple_member_dot(&base_value, site) {
            return access;
        }
        let field = self.facts.dot_member_go_name(
            base,
            &expression_ty,
            member,
            resolution,
            MemberSpelling::Plain,
        );

        self.facts
            .promoted_field_access(base_value, &expression_ty, resolution, field)
    }

    fn plan_indexed_place(
        &mut self,
        setup: &mut Vec<Statement>,
        base: &Expression,
        index: &Expression,
        ordering: PlaceOrdering,
    ) -> GoExpression {
        let base_expression = if let Some(inner) = base.deref_inner() {
            GoExpression::dereference(self.place_operand(setup, inner, "ref", ordering))
        } else if Place::of(&self.facts, base).is_place() {
            self.plan_place(setup, base, ordering)
        } else {
            self.place_operand(setup, base, "base", ordering)
        };

        let index_plan = self.plan_composite_value(index, ExpressionContext::value());
        let pin_index = ordering.pins(&index_plan);
        let base_plan = ValuePlan::computed(Vec::new(), base_expression)
            .with_stability(self.queries().place_read_stability(base));
        let mut later = ordering.later();
        later.prepend(&index_plan);
        let pin_base = ordering.pins(&base_plan)
            || later.prepend(&base_plan)
            || (is_order_sensitive(base)
                && (base_plan.effects().runs_code() || index_plan.effects().runs_code()));
        let base_expression = base_plan.into_parts().1;
        let base_expression = if pin_base {
            self.pin_place_base(setup, base, base_expression)
        } else {
            base_expression
        };
        let (index_setup, index_expression) = index_plan.into_parts();
        setup.extend(index_setup);
        let index_expression = if pin_index {
            GoExpression::identifier(self.hoist_temp(setup, "idx", index_expression))
        } else {
            index_expression
        };
        GoExpression::index(base_expression, index_expression)
    }

    fn pin_place_base(
        &mut self,
        setup: &mut Vec<Statement>,
        base: &Expression,
        expression: GoExpression,
    ) -> GoExpression {
        let pinned = if native_kind(&base.get_type()) != Some(NativeTypeKind::Array) {
            expression
        } else if let GoExpressionNode::Dereference(pointer) = expression.node() {
            expression.peeled(pointer)
        } else {
            GoExpression::address_of(expression)
        };

        GoExpression::identifier(self.hoist_temp(setup, "base", pinned))
    }

    fn place_operand(
        &mut self,
        setup: &mut Vec<Statement>,
        expression: &Expression,
        prefix: &'static str,
        ordering: PlaceOrdering,
    ) -> GoExpression {
        let plan = self.plan_composite_value(expression, ExpressionContext::value());
        let pin = ordering.pins(&plan);
        let (value_setup, value) = plan.into_parts();
        setup.extend(value_setup);
        if pin {
            GoExpression::identifier(self.hoist_temp(setup, prefix, value))
        } else {
            value
        }
    }

    fn plan_deref_lvalue(
        &mut self,
        setup: &mut Vec<Statement>,
        pointee: &Expression,
        ordering: PlaceOrdering,
    ) -> GoExpression {
        let pointee_plan = self.plan_operand(pointee, ExpressionContext::value());
        let needs_capture =
            matches!(pointee, Expression::Call { .. }) || ordering.pins(&pointee_plan);
        let (pointee_setup, pointee_value) = pointee_plan.into_parts();
        setup.extend(pointee_setup);
        if needs_capture {
            let temp = self.hoist_temp(setup, "ref", pointee_value);
            return GoExpression::dereference(GoExpression::identifier(temp));
        }
        GoExpression::dereference(pointee_value)
    }
}

fn detect_compound_assignment<'a>(
    target: &Expression,
    value: &'a Expression,
    compound_operator: Option<&'a BinaryOperator>,
) -> Option<(&'a BinaryOperator, &'a Expression)> {
    if let Some(operator) = compound_operator {
        return Some((operator, value));
    }
    let Expression::Binary {
        left,
        operator,
        right,
        ..
    } = value
    else {
        return None;
    };

    if !is_compound_eligible(operator) || !lvalues_match(target, left) {
        return None;
    }
    Some((operator, right.as_ref()))
}

fn is_literal_one(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Literal {
            literal: Literal::Integer { value: 1, .. },
            ..
        }
    )
}

pub(in crate::lowering) fn lvalues_match(a: &Expression, b: &Expression) -> bool {
    match (a, b) {
        (
            Expression::Identifier {
                resolution: IdentifierResolution::Binding(id_a),
                ..
            },
            Expression::Identifier {
                resolution: IdentifierResolution::Binding(id_b),
                ..
            },
        ) => id_a == id_b,
        (
            Expression::DotAccess {
                expression: base_a,
                member: member_a,
                ..
            },
            Expression::DotAccess {
                expression: base_b,
                member: member_b,
                ..
            },
        ) => member_a == member_b && lvalues_match(base_a, base_b),
        (
            Expression::Unary {
                operator: UnaryOperator::Deref,
                expression: inner_a,
                ..
            },
            Expression::Unary {
                operator: UnaryOperator::Deref,
                expression: inner_b,
                ..
            },
        ) => lvalues_match(inner_a, inner_b),
        _ => false,
    }
}

fn is_compound_eligible(operator: &BinaryOperator) -> bool {
    matches!(
        operator,
        BinaryOperator::Addition
            | BinaryOperator::Subtraction
            | BinaryOperator::Multiplication
            | BinaryOperator::Division
            | BinaryOperator::Remainder
    )
}

fn reads_through_reference(base: &Expression) -> bool {
    matches!(base, Expression::Identifier { .. }) && base.get_type().is_ref()
}

pub(in crate::lowering) fn is_lvalue_chain(facts: &EmitFacts<'_>, expression: &Expression) -> bool {
    match Place::of(facts, expression) {
        Place::Name { .. } | Place::Deref { .. } | Place::ReferenceCall => true,
        Place::Field(site) => !site.reads_newtype() && is_lvalue_chain(facts, site.receiver),
        Place::Index { base, .. } => is_lvalue_chain(facts, base),
        Place::Value => false,
    }
}

pub(in crate::lowering) enum GoStorageValue<'e> {
    Planned(Box<ValuePlan>),
    Value(&'e Expression),
}

fn clone_layers_convert<'a>(
    ty: &Type,
    lookup: impl Copy + Fn(&str) -> Option<&'a Definition>,
) -> bool {
    let ty = ty.without_spelling();
    let Some((_, arguments)) = ty.as_compound().filter(|_| is_clone_container(&ty)) else {
        return false;
    };
    go_boundary_converts_container(&ty, SlotOrigin::GoField, lookup)
        && arguments.iter().all(|argument| {
            !is_clone_container(&argument.without_spelling())
                || clone_layers_convert(argument, lookup)
        })
}

impl PlannerQueries<'_, '_> {
    fn clone_receiver<'e>(&self, value: &'e Expression) -> Option<&'e Expression> {
        let Expression::Call {
            expression: callee,
            args,
            spread: None,
            ..
        } = value
        else {
            return None;
        };
        let Some(CallOperation::Native { kind, method }) = self.facts.call_operation(value) else {
            return None;
        };
        if method != "clone" || !kind.is_container() {
            return None;
        }
        match split_native_receiver(callee, args)? {
            (receiver, []) => Some(receiver),
            _ => None,
        }
    }

    fn go_place_layout(&self, target: &Expression) -> Option<ValueLayout> {
        match Place::of(self.facts, target) {
            Place::Field(site) => self.facts.field_slot_layout(
                &site.receiver.get_type(),
                self.facts.checked(target).field_selection(),
                site.slot(),
                site.ty,
            ),
            Place::Index { base, .. } => self.go_place_layout(base)?.indexed_element().cloned(),
            Place::Name { .. } | Place::Deref { .. } | Place::ReferenceCall | Place::Value => None,
        }
    }

    fn target_binds_to_discard(&self, target: &Expression) -> bool {
        let Expression::Identifier {
            value, resolution, ..
        } = target
        else {
            return false;
        };

        match self
            .scope
            .resolve_identifier_with_resolution(value, resolution)
        {
            Some(binding) => binding.is_discard(),
            None => value == "_",
        }
    }
}
