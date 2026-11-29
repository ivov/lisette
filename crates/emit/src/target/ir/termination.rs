use crate::target::ir::bodies::{
    ElseArm, FlowSummary, IfPlan, LoopTransfer, LoweredBlock, LoweredStatement, Statement,
    SwitchStatementPlan,
};
use crate::target::ir::go_expression::GoExpressionNode;
use crate::target::ir::values::GoExpression;

pub(crate) fn list_terminates(statements: &[Statement]) -> bool {
    statements
        .last()
        .is_some_and(|statement| statement_terminates(&statement.kind))
}

fn statement_terminates(statement: &LoweredStatement) -> bool {
    match statement {
        LoweredStatement::Return(_) | LoweredStatement::UnreachablePanic => true,
        LoweredStatement::ExpressionStatement { expression, .. } => is_panic_call(expression),
        LoweredStatement::Block(body) => list_terminates(&body.statements),
        LoweredStatement::If(plan) => if_terminates(plan),
        LoweredStatement::Loop(plan) => {
            !plan.header.has_condition()
                && !breaks_out(
                    &plan.body.statements,
                    plan.kind.label(),
                    UnlabeledBreak::Exits,
                )
        }
        LoweredStatement::Switch(plan) => switch_terminates(plan),
        LoweredStatement::Select(plan) => plan.arms.iter().all(|arm| {
            let body = arm.body();
            list_terminates(&body.statements)
                && !breaks_out(&body.statements, None, UnlabeledBreak::Exits)
        }),
        LoweredStatement::Break(_)
        | LoweredStatement::Continue(_)
        | LoweredStatement::Const(_)
        | LoweredStatement::Assign(_)
        | LoweredStatement::Async { .. }
        | LoweredStatement::Define(_)
        | LoweredStatement::VarDeclaration { .. }
        | LoweredStatement::Discard { .. } => false,
    }
}

fn if_terminates(plan: &IfPlan) -> bool {
    list_terminates(&plan.then_body.statements)
        && match &plan.else_arm {
            ElseArm::None => false,
            ElseArm::ElseIf(next) => if_terminates(next),
            ElseArm::Else(body) => list_terminates(&body.statements),
        }
}

fn switch_terminates(plan: &SwitchStatementPlan) -> bool {
    let Some(default) = &plan.default else {
        return false;
    };
    plan.cases
        .iter()
        .map(|case| &case.body)
        .chain([default])
        .all(|body| {
            list_terminates(&body.statements)
                && !breaks_out(&body.statements, None, UnlabeledBreak::Exits)
        })
}

fn is_panic_call(expression: &GoExpression) -> bool {
    matches!(expression.node(), GoExpressionNode::Call { callee, .. }
        if matches!(callee.as_ref(), GoExpressionNode::Identifier(name)
            if name.is_external() && name.spelling() == "panic"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UnlabeledBreak {
    Exits,
    Captured,
}

fn breaks_out(statements: &[Statement], label: Option<&str>, unlabeled: UnlabeledBreak) -> bool {
    statements
        .iter()
        .any(|statement| statement_breaks_out(&statement.kind, label, unlabeled))
}

fn statement_breaks_out(
    statement: &LoweredStatement,
    label: Option<&str>,
    unlabeled: UnlabeledBreak,
) -> bool {
    let nested =
        |body: &LoweredBlock| breaks_out(&body.statements, label, UnlabeledBreak::Captured);
    match statement {
        LoweredStatement::Break(LoopTransfer::Unlabeled) => unlabeled == UnlabeledBreak::Exits,
        LoweredStatement::Break(LoopTransfer::Labeled(target)) => label == Some(target.as_str()),
        LoweredStatement::Block(body) => breaks_out(&body.statements, label, unlabeled),
        LoweredStatement::If(plan) => if_breaks_out(plan, label, unlabeled),
        LoweredStatement::Loop(plan) => nested(&plan.body),
        LoweredStatement::Switch(plan) => {
            plan.cases.iter().any(|case| nested(&case.body))
                || plan.default.as_ref().is_some_and(nested)
        }
        LoweredStatement::Select(plan) => plan.arms.iter().any(|arm| nested(arm.body())),
        LoweredStatement::Break(_)
        | LoweredStatement::Continue(_)
        | LoweredStatement::Const(_)
        | LoweredStatement::Return(_)
        | LoweredStatement::Assign(_)
        | LoweredStatement::Async { .. }
        | LoweredStatement::Define(_)
        | LoweredStatement::VarDeclaration { .. }
        | LoweredStatement::Discard { .. }
        | LoweredStatement::ExpressionStatement { .. }
        | LoweredStatement::UnreachablePanic => false,
    }
}

fn if_breaks_out(plan: &IfPlan, label: Option<&str>, unlabeled: UnlabeledBreak) -> bool {
    breaks_out(&plan.then_body.statements, label, unlabeled)
        || match &plan.else_arm {
            ElseArm::None => false,
            ElseArm::ElseIf(next) => if_breaks_out(next, label, unlabeled),
            ElseArm::Else(body) => breaks_out(&body.statements, label, unlabeled),
        }
}

impl LoweredBlock {
    pub(crate) fn ensure_go_termination(&mut self) {
        terminate_go_path(&mut self.statements);
    }

    pub(crate) fn go_terminates(&self) -> bool {
        list_terminates(&self.statements)
    }
}

impl LoweredStatement {
    fn terminate_go_tail(&mut self) {
        match self {
            Self::If(plan) => plan.terminate_go_tail(),
            Self::Loop(_)
            | Self::Block(_)
            | Self::Break(_)
            | Self::Continue(_)
            | Self::Const(_)
            | Self::Return(_)
            | Self::Assign(_)
            | Self::Async { .. }
            | Self::Select(_)
            | Self::Switch(_)
            | Self::Define(_)
            | Self::VarDeclaration { .. }
            | Self::Discard { .. }
            | Self::ExpressionStatement { .. }
            | Self::UnreachablePanic => {}
        }
    }
}

impl IfPlan {
    fn terminate_go_tail(&mut self) {
        terminate_go_path(&mut self.then_body.statements);
        match &mut self.else_arm {
            ElseArm::None => {}
            ElseArm::ElseIf(inner) => inner.terminate_go_tail(),
            ElseArm::Else(body) => terminate_go_path(&mut body.statements),
        }
    }
}

fn terminate_go_path(statements: &mut Vec<Statement>) {
    if list_terminates(statements) || FlowSummary::statements(statements).falls_through {
        return;
    }
    if let Some(last) = statements.last_mut()
        && !last.kind.flow().falls_through
    {
        last.kind.terminate_go_tail();
        if list_terminates(statements) {
            return;
        }
    }
    statements.push(LoweredStatement::UnreachablePanic.into());
}
