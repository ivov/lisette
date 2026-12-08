use std::ptr;
use syntax::ast::{BindingId, Expression, Literal, SelectArm};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InlineDecision {
    Inline,
    Unused,
    Keep,
}

pub(crate) fn is_inline_candidate(binding_ids: &[BindingId], consumers: &[&Expression]) -> bool {
    if binding_ids.is_empty() {
        return false;
    }
    let mut walker = Walker::new(binding_ids);
    for consumer in consumers {
        walker.walk(consumer, AccessRole::Read);
    }
    walker.decision == InlineDecision::Inline
}

struct Walker<'a> {
    binding_ids: &'a [BindingId],
    crossed_barrier: bool,
    decision: InlineDecision,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum AccessRole {
    #[default]
    Read,
    Write,
    Address,
    Capture,
}

impl<'a> Walker<'a> {
    fn new(binding_ids: &'a [BindingId]) -> Self {
        Self {
            binding_ids,
            crossed_barrier: false,
            decision: InlineDecision::Unused,
        }
    }

    fn record_use(&mut self, role: AccessRole) {
        self.decision = match (self.decision, role, self.crossed_barrier) {
            (InlineDecision::Unused, AccessRole::Read, false) => InlineDecision::Inline,
            _ => InlineDecision::Keep,
        };
    }

    fn walk(&mut self, expression: &Expression, role: AccessRole) {
        if let Expression::Identifier { resolution, .. } = expression {
            if resolution
                .binding_id()
                .is_some_and(|id| self.binding_ids.contains(&id))
            {
                self.record_use(role);
            }
            return;
        }
        let barrier = barrier(expression);
        if barrier == Barrier::Stop {
            return;
        }
        if barrier == Barrier::Before {
            self.crossed_barrier = true;
        }
        expression.for_each_child(|child| {
            self.walk(child, child_role(expression, child, role));
        });
        if barrier == Barrier::After {
            self.crossed_barrier = true;
        }
    }
}

#[derive(PartialEq, Eq)]
enum Barrier {
    None,
    Before,
    After,
    Stop,
}

#[expect(clippy::wildcard_enum_match_arm)]
fn barrier(expression: &Expression) -> Barrier {
    match expression {
        Expression::Select { .. } => Barrier::Before,
        Expression::Interface { .. } => Barrier::Stop,
        Expression::Literal {
            literal: Literal::FormatString(_),
            ..
        }
        | Expression::Call { .. }
        | Expression::Propagate { .. }
        | Expression::Assignment { .. }
        | Expression::Task { .. }
        | Expression::Defer { .. }
        | Expression::TryBlock { .. }
        | Expression::RecoverBlock { .. } => Barrier::After,
        _ => Barrier::None,
    }
}

#[expect(clippy::wildcard_enum_match_arm)]
fn child_role(parent: &Expression, child: &Expression, role: AccessRole) -> AccessRole {
    match parent {
        Expression::Assignment { target, .. } if ptr::eq(child, target.as_ref()) => {
            AccessRole::Write
        }
        Expression::Reference { .. } => AccessRole::Address,
        Expression::Loop { .. }
        | Expression::Lambda { .. }
        | Expression::Function { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. }
        | Expression::Task { .. }
        | Expression::Defer { .. } => AccessRole::Capture,
        Expression::For { iterable, .. } if !ptr::eq(child, iterable.as_ref()) => {
            AccessRole::Capture
        }
        Expression::Select { arms, .. }
            if !arms
                .iter()
                .filter_map(select_arm_operation)
                .any(|operation| ptr::eq(child, operation)) =>
        {
            AccessRole::Capture
        }
        _ => role,
    }
}

fn select_arm_operation(arm: &SelectArm) -> Option<&Expression> {
    match arm {
        SelectArm::Receive {
            receive_expression, ..
        }
        | SelectArm::MatchReceive {
            receive_expression, ..
        } => Some(receive_expression),
        SelectArm::Send {
            send_expression, ..
        } => Some(send_expression),
        SelectArm::WildCard { .. } => None,
    }
}
