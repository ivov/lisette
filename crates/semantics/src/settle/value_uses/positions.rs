use crate::infer::core::obligations::is_instance_method_access;
use crate::model::store::Store;
use crate::settle::value_uses::ValueUseChecker;
use std::borrow::Cow;
use syntax::ast::{Expression, FormatStringPart, Literal, SelectArm};
use syntax::program::ValueUseKey;
use syntax::types::Type;

#[derive(Clone)]
pub(super) struct LoopSlot {
    slot: Type,
    delegation: Option<usize>,
}

pub(super) fn passes_slot_inward(expression: &Expression) -> bool {
    match expression {
        Expression::Paren { .. }
        | Expression::Match { .. }
        | Expression::Select { .. }
        | Expression::Loop { .. } => true,
        Expression::Block { items, .. } => !items.is_empty(),
        Expression::If { alternative, .. } => alternative.is_some(),
        Expression::IfLet { alternative, .. } => alternative.expression().is_some(),
        _ => false,
    }
}

fn is_statement(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Let { .. }
            | Expression::Assignment { .. }
            | Expression::Task { .. }
            | Expression::Defer { .. }
            | Expression::Assert { .. }
    )
}

pub(super) fn fallible_block_source<'a>(
    store: &Store,
    expression: &'a Expression,
    slot: &Type,
) -> Cow<'a, Type> {
    let ty = match expression.type_ref() {
        Some(ty) => Cow::Borrowed(ty),
        None => Cow::Owned(expression.get_type()),
    };
    if !matches!(
        expression,
        Expression::TryBlock { .. } | Expression::RecoverBlock { .. }
    ) || !ty.ok_type().is_never()
    {
        return ty;
    }
    let slot = store.unaliased(slot).into_type();
    if (slot.is_option() && ty.is_option()) || (slot.is_result() && ty.is_result()) {
        Cow::Owned(slot)
    } else {
        ty
    }
}

impl ValueUseChecker<'_> {
    fn check_block_items(&mut self, items: &[Expression], slot: Option<Type>) {
        let Some((last, rest)) = items.split_last() else {
            return;
        };
        for item in rest {
            self.check_discarded_use(item);
        }
        if is_statement(last) {
            self.check_discarded_use(last);
        } else {
            self.check_value_use(last, slot);
        }
    }

    pub(super) fn check_child_uses(&mut self, expression: &Expression, slot: &Type) {
        let is_error = expression.type_ref().is_some_and(Type::is_error);
        self.error_depth += usize::from(is_error);
        self.check_each_child_use(expression, slot);
        self.error_depth -= usize::from(is_error);
    }

    #[expect(clippy::too_many_lines)]
    fn check_each_child_use(&mut self, expression: &Expression, slot: &Type) {
        match expression {
            Expression::Literal { literal, .. } => match literal {
                Literal::Slice(elements) => {
                    for element in elements {
                        self.check_value_use(element, None);
                    }
                }
                Literal::FormatString(parts) => {
                    for part in parts {
                        if let FormatStringPart::Expression(part) = part {
                            self.check_value_use(part, None);
                        }
                    }
                }
                Literal::Integer { .. }
                | Literal::Float { .. }
                | Literal::Imaginary(_)
                | Literal::Boolean(_)
                | Literal::String { .. }
                | Literal::Char(_) => {}
            },
            Expression::Function { body, .. } => {
                if let Some(body) = body.definition() {
                    self.check_function_body(expression, body);
                }
            }
            Expression::Lambda { body, .. } => self.check_function_body(expression, body),
            Expression::Block { items, .. }
            | Expression::TryBlock { items, .. }
            | Expression::RecoverBlock { items, .. } => {
                let passes_slot_inward = matches!(expression, Expression::Block { .. });
                if !passes_slot_inward {
                    let block_ty = self.store.unaliased(&expression.get_type()).into_type();
                    let needs_context = |ty: &Type| ty.is_variable() || ty.is_placeholder();
                    if needs_context(&block_ty) || needs_context(&block_ty.ok_type()) {
                        self.fail(expression.get_span(), "this block has no checked ok type");
                    }
                }
                let failure_slot = matches!(expression, Expression::TryBlock { .. })
                    .then(|| expression.get_type());
                self.in_failure_slot(failure_slot, |checker| {
                    checker.check_block_items(items, passes_slot_inward.then(|| slot.clone()));
                });
            }
            Expression::Let { value, mode, .. } => {
                self.check_value_use(value, None);
                if let Some(block) = mode.else_block() {
                    self.check_value_use(block, None);
                }
            }
            Expression::Call {
                expression: callee,
                args,
                spread,
                ..
            } => {
                if !is_instance_method_access(callee.unwrap_value_wrappers()) {
                    self.check_callee(callee);
                }
                self.check_value_use(callee, None);
                for argument in args {
                    self.check_value_use(argument, None);
                }
                if let Some(spread) = spread {
                    self.check_value_use(spread, None);
                }
            }
            Expression::If {
                condition,
                consequence,
                alternative,
                ..
            } => {
                self.check_unadapted_use(condition);
                self.check_branch_uses(consequence, alternative.as_deref(), slot);
            }
            Expression::IfLet {
                scrutinee,
                consequence,
                alternative,
                ..
            } => {
                self.check_unadapted_use(scrutinee);
                self.check_branch_uses(consequence, alternative.expression(), slot);
            }
            Expression::Match { subject, arms, .. } => {
                self.check_unadapted_use(subject);
                self.check_match_arm_uses(arms, slot);
            }
            Expression::Tuple { elements, .. } => {
                for element in elements {
                    self.check_value_use(element, Some(element.get_type()));
                }
            }
            Expression::StructCall {
                field_assignments,
                spread,
                ..
            } => {
                for field in field_assignments {
                    self.check_value_use(&field.value, None);
                }
                if let Some(spread) = spread.as_expression() {
                    self.check_value_use(spread, None);
                }
            }
            Expression::Propagate {
                expression: operand,
                span,
                ..
            } => {
                self.check_value_use(operand, None);
                let operand_ty = self.store.unaliased(&operand.get_type()).into_type();
                if let Some(failure_slot) = self.failure_slots.last()
                    && self.store.unaliased(failure_slot).into_type().demoted()
                        == operand_ty.demoted()
                {
                    self.bodies.insert_forwarded_failure(operand);
                }
                if operand_ty.is_result() {
                    self.check_explicit_source_use(
                        ValueUseKey::propagated_error(operand),
                        *span,
                        "this `?` has no checked error slot",
                        false,
                    );
                }
            }
            Expression::Cast {
                expression: operand,
                span,
                ..
            } => {
                self.check_value_use(operand, None);
                self.check_explicit_source_use(
                    ValueUseKey::cast_operand(expression.id()),
                    *span,
                    "this cast has no checked operand",
                    true,
                );
            }
            Expression::Paren {
                expression: inner, ..
            } => self.check_value_use(inner, Some(slot.clone())),
            Expression::Select { arms, .. } => {
                for arm in arms {
                    match arm {
                        SelectArm::Receive {
                            receive_expression: operation,
                            body,
                            ..
                        }
                        | SelectArm::Send {
                            send_expression: operation,
                            body,
                        } => {
                            self.check_unadapted_use(operation);
                            self.check_value_use(body, Some(slot.clone()));
                        }
                        SelectArm::MatchReceive {
                            receive_expression,
                            arms,
                        } => {
                            self.check_unadapted_use(receive_expression);
                            self.check_match_arm_uses(arms, slot);
                        }
                        SelectArm::WildCard { body, .. } => {
                            self.check_value_use(body, Some(slot.clone()));
                        }
                    }
                }
            }
            Expression::ImplBlock { methods, .. } => {
                for method in methods {
                    self.check_value_use(method, None);
                }
            }
            Expression::Const { expression, .. } => {
                if let Some(value) = expression.value() {
                    self.check_value_use(value, None);
                }
            }
            Expression::Assignment { target, value, .. } => {
                self.check_unadapted_use(target);
                self.check_value_use(value, None);
            }
            Expression::Binary { left, right, .. } => {
                self.check_value_use(left, None);
                self.check_value_use(right, None);
            }
            Expression::IndexedAccess {
                expression: container,
                index,
                ..
            } => {
                self.check_value_use(container, None);
                match index.as_ref() {
                    Expression::Range {
                        start: None,
                        end: None,
                        ..
                    } => self.check_discarded_use(index),
                    _ => self.check_value_use(index, None),
                }
            }
            Expression::While {
                condition: head,
                body,
                ..
            }
            | Expression::WhileLet {
                scrutinee: head,
                body,
                ..
            }
            | Expression::For {
                iterable: head,
                body,
                ..
            } => {
                self.check_unadapted_use(head);
                self.in_loop(None, |checker| checker.check_discarded_use(body));
            }
            Expression::Loop { body, .. } => {
                let loop_slot = LoopSlot {
                    slot: slot.clone(),
                    delegation: self.delegation_converts.len().checked_sub(1),
                };
                self.in_loop(Some(loop_slot), |checker| checker.check_discarded_use(body));
            }
            Expression::DotAccess {
                expression: receiver,
                ..
            } => {
                if is_instance_method_access(expression) {
                    self.check_callee(expression);
                } else {
                    self.check_function_value(expression);
                }
                match self
                    .receiver_coercions
                    .get(&ValueUseKey::value(receiver))
                    .copied()
                {
                    Some(change) => self.check_receiver_use(receiver, change),
                    None => self.check_unadapted_use(receiver),
                }
            }
            Expression::Return { expression, .. } => self.check_value_use(expression, None),
            Expression::Unary { expression, .. }
            | Expression::Reference { expression, .. }
            | Expression::Task { expression, .. }
            | Expression::Defer { expression, .. }
            | Expression::Assert { expression, .. } => self.check_value_use(expression, None),
            Expression::Break { value, .. } => {
                if let Some(value) = value {
                    let loop_slot = self.loop_slots.last().cloned().flatten();
                    let delegation = loop_slot.as_ref().and_then(|slot| slot.delegation);
                    self.delegation_converts.push(false);
                    self.check_value_use(value, loop_slot.map(|slot| slot.slot));
                    let converts = self.delegation_converts.pop().unwrap_or(false);
                    if converts && let Some(index) = delegation {
                        self.delegation_converts[index] = true;
                    }
                }
            }
            Expression::Range { start, end, .. } => {
                for bound in [start, end].into_iter().flatten() {
                    self.check_value_use(bound, None);
                }
            }
            Expression::Identifier { .. } => self.check_function_value(expression),
            Expression::Interface { .. }
            | Expression::Unit { .. }
            | Expression::Continue { .. }
            | Expression::Enum { .. }
            | Expression::Struct { .. }
            | Expression::TypeAlias { .. }
            | Expression::VariableDeclaration { .. }
            | Expression::PackageImport { .. } => {}
        }
    }
}
