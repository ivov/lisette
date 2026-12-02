use crate::infer::core::obligations::is_instance_method_access;
use crate::model::store::Store;
use crate::settle::value_uses::Finalizer;
use std::borrow::Cow;
use syntax::ast::{Expression, FormatStringPart, Literal, SelectArm};
use syntax::program::ValueUseKey;
use syntax::types::Type;

/// The slot of a `break` value, and the delegation of the loop that receives it.
#[derive(Clone)]
pub(super) struct LoopSlot {
    slot: Type,
    delegation: Option<usize>,
}

/// Constructs whose value comes from the children that produce it.
pub(super) fn delegates(expression: &Expression) -> bool {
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

/// Items that produce no value, which the statement-tail check rejects as the value of a block.
pub(super) fn is_statement(expression: &Expression) -> bool {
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

impl Finalizer<'_> {
    /// The value-use positions of `expression`, from the syntax of each construct.
    pub(super) fn positions(&mut self, expression: &Expression, slot: &Type) {
        match expression {
            Expression::Literal { literal, .. } => match literal {
                Literal::Slice(elements) => {
                    for element in elements {
                        self.value_use(element, None);
                    }
                }
                Literal::FormatString(parts) => {
                    for part in parts {
                        if let FormatStringPart::Expression(part) = part {
                            self.value_use(part, None);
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
                    self.function_body(expression, body);
                }
            }
            Expression::Lambda { body, .. } => self.function_body(expression, body),
            Expression::Block { items, .. }
            | Expression::TryBlock { items, .. }
            | Expression::RecoverBlock { items, .. } => {
                let delegates = matches!(expression, Expression::Block { .. });
                if !delegates {
                    let block_ty = self.store.unaliased(&expression.get_type()).into_type();
                    let needs_context = |ty: &Type| ty.is_variable() || ty.is_placeholder();
                    if needs_context(&block_ty) || needs_context(&block_ty.ok_type()) {
                        self.fail(expression.get_span(), "this block has no checked ok type");
                    }
                }
                let failure_slot = matches!(expression, Expression::TryBlock { .. })
                    .then(|| expression.get_type());
                self.in_failure_slot(failure_slot, |finalizer| {
                    if let Some((last, rest)) = items.split_last() {
                        for item in rest {
                            finalizer.discarded_use(item);
                        }
                        if is_statement(last) {
                            // The statement-tail check rejects a statement where the block must produce a value.
                            finalizer.discarded_use(last);
                        } else {
                            finalizer.value_use(last, delegates.then(|| slot.clone()));
                        }
                    }
                });
            }
            Expression::Let { value, mode, .. } => {
                self.value_use(value, None);
                if let Some(block) = mode.else_block() {
                    self.value_use(block, None);
                }
            }
            Expression::Call {
                expression: callee,
                args,
                spread,
                ..
            } => {
                // An instance method access publishes its own callee at its position.
                if !is_instance_method_access(callee.unwrap_value_wrappers()) {
                    self.callee(callee);
                }
                self.value_use(callee, None);
                for argument in args {
                    self.value_use(argument, None);
                }
                if let Some(spread) = spread {
                    self.value_use(spread, None);
                }
            }
            Expression::If {
                condition,
                consequence,
                alternative,
                ..
            } => {
                self.unadapted_use(condition);
                self.branches(consequence, alternative.as_deref(), slot);
            }
            Expression::IfLet {
                scrutinee,
                consequence,
                alternative,
                ..
            } => {
                self.unadapted_use(scrutinee);
                self.branches(consequence, alternative.expression(), slot);
            }
            Expression::Match { subject, arms, .. } => {
                self.unadapted_use(subject);
                self.match_arms(arms, slot);
            }
            Expression::Tuple { elements, .. } => {
                for element in elements {
                    self.value_use(element, Some(element.get_type()));
                }
            }
            Expression::StructCall {
                field_assignments,
                spread,
                ..
            } => {
                for field in field_assignments {
                    self.value_use(&field.value, None);
                }
                if let Some(spread) = spread.as_expression() {
                    self.value_use(spread, None);
                }
            }
            Expression::Propagate {
                expression: operand,
                span,
                ..
            } => {
                self.value_use(operand, None);
                let operand_ty = self.store.unaliased(&operand.get_type()).into_type();
                if let Some(failure_slot) = self.failure_slots.last()
                    && self.store.unaliased(failure_slot).into_type().demoted()
                        == operand_ty.demoted()
                {
                    self.bodies.insert_forwarded_failure(operand);
                }
                if operand_ty.is_result() {
                    self.special_use(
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
                self.value_use(operand, None);
                self.special_use(
                    ValueUseKey::cast_operand(expression.id()),
                    *span,
                    "this cast has no checked operand",
                    true,
                );
            }
            Expression::Paren {
                expression: inner, ..
            } => self.value_use(inner, Some(slot.clone())),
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
                            self.unadapted_use(operation);
                            self.value_use(body, Some(slot.clone()));
                        }
                        SelectArm::MatchReceive {
                            receive_expression,
                            arms,
                        } => {
                            self.unadapted_use(receive_expression);
                            self.match_arms(arms, slot);
                        }
                        SelectArm::WildCard { body, .. } => {
                            self.value_use(body, Some(slot.clone()));
                        }
                    }
                }
            }
            Expression::ImplBlock { methods, .. } => {
                for method in methods {
                    self.value_use(method, None);
                }
            }
            Expression::Const { expression, .. } => {
                if let Some(value) = expression.value() {
                    self.value_use(value, None);
                }
            }
            Expression::Assignment { target, value, .. } => {
                self.unadapted_use(target);
                self.value_use(value, None);
            }
            Expression::Binary { left, right, .. } => {
                self.value_use(left, None);
                self.value_use(right, None);
            }
            Expression::IndexedAccess {
                expression: container,
                index,
                ..
            } => {
                self.value_use(container, None);
                match index.as_ref() {
                    // A range with no bounds carries no value into the slice operation.
                    Expression::Range {
                        start: None,
                        end: None,
                        ..
                    } => self.discarded_use(index),
                    _ => self.value_use(index, None),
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
                self.unadapted_use(head);
                self.in_loop(None, |finalizer| finalizer.discarded_use(body));
            }
            Expression::Loop { body, .. } => {
                let loop_slot = LoopSlot {
                    slot: slot.clone(),
                    delegation: self.delegations.len().checked_sub(1),
                };
                self.in_loop(Some(loop_slot), |finalizer| finalizer.discarded_use(body));
            }
            Expression::DotAccess {
                expression: receiver,
                ..
            } => {
                if is_instance_method_access(expression) {
                    self.callee(expression);
                } else {
                    self.function_value(expression);
                }
                match self.receivers.get(&ValueUseKey::value(receiver)).copied() {
                    Some(change) => self.receiver_use(receiver, change),
                    None => self.unadapted_use(receiver),
                }
            }
            Expression::Return { expression, .. } => self.value_use(expression, None),
            Expression::Unary { expression, .. }
            | Expression::Reference { expression, .. }
            | Expression::Task { expression, .. }
            | Expression::Defer { expression, .. }
            | Expression::Assert { expression, .. } => self.value_use(expression, None),
            Expression::Break { value, .. } => {
                if let Some(value) = value {
                    let loop_slot = self.loop_slots.last().cloned().flatten();
                    let delegation = loop_slot.as_ref().and_then(|slot| slot.delegation);
                    self.delegations.push(false);
                    self.value_use(value, loop_slot.map(|slot| slot.slot));
                    let converts = self.delegations.pop().unwrap_or(false);
                    if converts && let Some(index) = delegation {
                        self.delegations[index] = true;
                    }
                }
            }
            Expression::Range { start, end, .. } => {
                for bound in [start, end].into_iter().flatten() {
                    self.value_use(bound, None);
                }
            }
            Expression::Identifier { .. } => self.function_value(expression),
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
