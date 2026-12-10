use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::infer::core::context::file_obligations::{
    BranchArm, BranchObligation, BranchObligationReason,
};
use crate::task::EnvResolve;
use diagnostics::infer;
use syntax::ast::{BindingKind, Expression, IfLetAlternative, MatchArm, Pattern, Span};
use syntax::program::ValueUseKey;
use syntax::types::{Type, TypeKind};

use crate::infer::core::context::InferCtx;
use crate::infer::core::position::Position;
use crate::model::facts::ParenthesizedConditionFact;

enum JoinedBranchType {
    FirstBranch,
    Widened(Type),
    Failed,
}

#[derive(Clone, Copy)]
enum MatchArmsKind {
    Match,
    IfLet,
    IfLetWithoutElse,
}

impl MatchArmsKind {
    fn binding_kind(&self) -> BindingKind {
        match self {
            MatchArmsKind::Match => BindingKind::MatchArm,
            MatchArmsKind::IfLet | MatchArmsKind::IfLetWithoutElse => BindingKind::IfLet,
        }
    }

    fn is_if_let_without_else(&self) -> bool {
        matches!(self, MatchArmsKind::IfLetWithoutElse)
    }
}

impl InferCtx<'_> {
    pub(super) fn unify_joined_branches(
        &mut self,
        result_ty: &Type,
        branches: &[BranchArm],
        span: &Span,
    ) {
        if branches.is_empty() {
            return;
        }
        if branches
            .iter()
            .any(|branch| self.contains_branch_result_var(branch.ty()))
        {
            self.record_branch_obligation(
                result_ty,
                branches,
                BranchObligationReason::PendingResultType,
            );
            return;
        }
        match self.join_branch_types(branches, span) {
            JoinedBranchType::FirstBranch => {
                self.unify(result_ty, branches[0].ty(), span);
            }
            JoinedBranchType::Widened(ty) => {
                self.unify(result_ty, &ty, span);
            }
            JoinedBranchType::Failed => {
                self.record_branch_obligation(
                    result_ty,
                    branches,
                    BranchObligationReason::NoCommonType,
                );
            }
        }
    }

    fn record_branch_obligation(
        &mut self,
        result_ty: &Type,
        branches: &[BranchArm],
        reason: BranchObligationReason,
    ) {
        self.file_obligations
            .obligations_mut()
            .branch_obligations
            .push(BranchObligation {
                result_ty: result_ty.clone(),
                arms: branches.to_vec(),
                reason,
            });
    }

    fn contains_branch_result_var(&self, ty: &Type) -> bool {
        self.file_obligations.branches().iter().any(|o| {
            let TypeKind::Var { id, .. } = self.env.shallow_resolve(&o.result_ty).into_kind()
            else {
                return false;
            };
            self.env.occurs(id, ty)
        })
    }

    pub(crate) fn check_branch_obligations(&mut self, obligations: Vec<BranchObligation>) {
        for obligation in obligations.into_iter().rev() {
            let result_ty = if matches!(obligation.reason, BranchObligationReason::NoCommonType)
                && obligation.result_ty.resolve_in(&self.env).is_unknown()
            {
                self.new_type_var()
            } else {
                obligation.result_ty
            };
            for branch in &obligation.arms {
                self.check_branch_arm(branch, &result_ty);
            }
        }
    }

    fn infer_arm_expression(
        &mut self,
        expression: Expression,
        position: Position<'_>,
        expectation: Option<Expectation>,
    ) -> Expression {
        match expectation {
            Some(expectation) => self.with_expectation(expectation, |this| {
                this.infer_root_expression(expression, position)
            }),
            None => self.infer_root_expression(expression, position),
        }
    }

    fn check_branch_arm(&mut self, branch: &BranchArm, result_ty: &Type) {
        let arm = branch.ty().resolve_in(&self.env);
        if arm.is_never() || arm.is_error() {
            return;
        }
        let ((unification, reported), witnesses) = self.selecting_witnesses(|this| {
            this.tracking_diagnostics(|this| this.try_unify(result_ty, branch.ty(), &branch.span()))
        });
        self.attach_witnesses(branch.values(), &witnesses);
        if unification.is_err() && !reported {
            let result = result_ty.resolve_in(&self.env);
            self.sink
                .push(infer::branch_type_mismatch(&arm, branch.span(), &result));
        }
    }

    fn join_branch_types(&mut self, branches: &[BranchArm], span: &Span) -> JoinedBranchType {
        if branches.len() < 2 {
            return JoinedBranchType::FirstBranch;
        }

        let mut common = branches[0].ty().clone();
        let mut widened_to: Option<Type> = None;

        for branch in &branches[1..] {
            let next = branch.ty();
            if self
                .unify_speculatively(|this| this.try_unify(&common, next, span))
                .is_ok()
            {
                continue;
            }

            if self
                .unify_speculatively(|this| this.try_unify(next, &common, span))
                .is_ok()
            {
                common = next.clone();
                widened_to = Some(common.clone());
                continue;
            }

            return JoinedBranchType::Failed;
        }

        match widened_to {
            Some(ty) => JoinedBranchType::Widened(ty),
            None => JoinedBranchType::FirstBranch,
        }
    }

    pub(super) fn check_subject_matchable(&mut self, ty: &Type, span: &Span) {
        match ty.kind() {
            _ if ty.is_unknown() => {
                self.sink.push(infer::cannot_match_on_unknown(*span));
            }
            TypeKind::Nominal { .. } => {}
            TypeKind::Function(_) => {
                self.sink.push(infer::cannot_match_on_functions(*span));
            }
            TypeKind::Var { .. } | TypeKind::Uninferred => {
                let reported = self
                    .sink
                    .report(infer::cannot_match_on_unconstrained_type(*span));
                self.unify(ty, &Type::error(reported), span);
            }
            TypeKind::Parameter(_) => {}
            TypeKind::Tuple(_) => {}
            TypeKind::Array { .. } => {}
            TypeKind::Never | TypeKind::Error(_) => {}
            TypeKind::ImportNamespace(_) => {}
            TypeKind::ReceiverPlaceholder => {}
            TypeKind::Simple(_) | TypeKind::Compound { .. } => {}
        }
    }

    pub(super) fn record_parenthesized_condition(
        &mut self,
        condition: &Expression,
        keyword: &'static str,
    ) {
        if let Expression::Paren {
            span, expression, ..
        } = condition
        {
            self.facts
                .add_parenthesized_condition(ParenthesizedConditionFact {
                    span: *span,
                    inner: expression.get_span(),
                    keyword,
                });
        }
    }

    pub(super) fn infer_if(
        &mut self,
        condition: Box<Expression>,
        consequence: Box<Expression>,
        alternative: Option<Box<Expression>>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        self.record_parenthesized_condition(&condition, "if");
        let consequence_ty = self.new_type_var();
        let alternative_ty = self.new_type_var();

        let has_no_else = alternative.is_none();
        let bodies_are_values = position.is_value() && !has_no_else;

        let concrete_ty = match position {
            Position::Value(expected_ty)
                if bodies_are_values && !expected_ty.resolve_in(&self.env).is_variable() =>
            {
                Some(expected_ty)
            }
            _ => None,
        };
        let expected_is_concrete = concrete_ty.is_some();

        if let Some(expected_ty) = concrete_ty {
            self.unify(&consequence_ty, expected_ty, &span);
            self.unify(&alternative_ty, expected_ty, &span);
        }

        let (consequence_position, alternative_position) = if bodies_are_values {
            (
                Position::Value(&consequence_ty),
                Position::Value(&alternative_ty),
            )
        } else {
            (Position::Statement, Position::Statement)
        };

        let new_consequence = self.infer_root_expression(*consequence, consequence_position);
        let new_alternative = alternative
            .map(|alternative| self.infer_root_expression(*alternative, alternative_position));

        let every_branch_exits = new_consequence.diverges().is_some()
            && new_alternative
                .as_ref()
                .is_some_and(|alternative| alternative.diverges().is_some());

        if has_no_else {
            if let Position::Value(expected_ty) = position {
                self.unify(expected_ty, &Type::unit(), &span);
            }
        } else if let Position::Value(expected_ty) = position
            && !expected_is_concrete
            && let Some(new_alternative) = new_alternative.as_ref()
        {
            self.unify_joined_branches(
                expected_ty,
                &[
                    BranchArm::new(
                        &consequence_ty,
                        new_consequence.get_span(),
                        vec![ValueUseKey::value(&new_consequence)],
                    ),
                    BranchArm::new(
                        &alternative_ty,
                        new_alternative.get_span(),
                        vec![ValueUseKey::value(new_alternative)],
                    ),
                ],
                &span,
            );
        }

        let result_ty = if has_no_else {
            Type::unit()
        } else if every_branch_exits {
            Type::never()
        } else {
            match position {
                Position::Statement => new_consequence.get_type(),
                Position::Value(expected_ty) if !expected_is_concrete => {
                    expected_ty.resolve_in(&self.env)
                }
                Position::Value(_) => consequence_ty,
            }
        };

        let new_condition = self.infer_condition(*condition);
        if let Some(span) = Self::find_propagate(&new_condition) {
            self.sink.push(infer::propagate_in_condition(span));
        }
        let id = self.fresh_expression_id();
        if let Some(alternative) = &new_alternative {
            self.facts.add_value_suppliers(
                id,
                vec![
                    ValueUseKey::value(&new_consequence),
                    ValueUseKey::value(alternative),
                ],
            );
        }
        Expression::If {
            id,
            condition: new_condition.into(),
            consequence: new_consequence.into(),
            alternative: new_alternative.map(Box::new),
            ty: result_ty,
            span,
        }
    }

    pub(super) fn infer_match(
        &mut self,
        subject: Box<Expression>,
        arms: Vec<MatchArm>,
        span: Span,
        position: Position<'_>,
    ) -> Expression {
        self.record_parenthesized_condition(&subject, "match");
        let (new_subject, new_arms, result_ty) =
            self.infer_match_arms(subject, arms, MatchArmsKind::Match, span, position);

        let id = self.fresh_expression_id();
        self.facts.add_value_suppliers(
            id,
            new_arms
                .iter()
                .map(|arm| ValueUseKey::value(&arm.expression))
                .collect(),
        );
        Expression::Match {
            id,
            subject: new_subject.into(),
            arms: new_arms,
            ty: result_ty,
            span,
        }
    }

    pub(super) fn infer_if_let(
        &mut self,
        expression: Expression,
        position: Position<'_>,
    ) -> Expression {
        let Expression::IfLet {
            pattern,
            scrutinee,
            consequence,
            alternative,
            span,
            ..
        } = expression
        else {
            unreachable!("infer_if_let called with non-IfLet expression");
        };
        self.record_parenthesized_condition(&scrutinee, "if let");
        let (alternative, else_span) = match alternative {
            IfLetAlternative::Absent => (
                Expression::Unit {
                    id: self.fresh_expression_id(),
                    ty: Type::uninferred(),
                    span,
                },
                None,
            ),
            IfLetAlternative::Present {
                expression,
                else_span,
            } => (*expression, Some(else_span)),
        };

        let kind = if else_span.is_none() {
            MatchArmsKind::IfLetWithoutElse
        } else {
            MatchArmsKind::IfLet
        };
        let arms = vec![
            MatchArm {
                pattern,
                guard: None,
                expression: consequence,
            },
            MatchArm {
                pattern: Pattern::WildCard {
                    ty: Type::uninferred(),
                    span: alternative.get_span(),
                },
                guard: None,
                expression: Box::new(alternative),
            },
        ];

        let (new_scrutinee, mut new_arms, result_ty) =
            self.infer_match_arms(scrutinee, arms, kind, span, position);

        let wildcard_arm = new_arms.pop().expect("if-let has an else arm");
        let pattern_arm = new_arms.pop().expect("if-let has a pattern arm");

        let id = self.fresh_expression_id();
        if else_span.is_some() {
            self.facts.add_value_suppliers(
                id,
                vec![
                    ValueUseKey::value(&pattern_arm.expression),
                    ValueUseKey::value(&wildcard_arm.expression),
                ],
            );
        }
        if else_span.is_none() {
            self.facts
                .add_implicit_unit(id, wildcard_arm.expression.id());
        }
        Expression::IfLet {
            id,
            pattern: pattern_arm.pattern,
            scrutinee: new_scrutinee.into(),
            consequence: pattern_arm.expression,
            alternative: match else_span {
                None => IfLetAlternative::Absent,
                Some(else_span) => IfLetAlternative::Present {
                    expression: wildcard_arm.expression,
                    else_span,
                },
            },
            ty: result_ty,
            span,
        }
    }

    fn infer_match_arms(
        &mut self,
        subject: Box<Expression>,
        arms: Vec<MatchArm>,
        kind: MatchArmsKind,
        span: Span,
        position: Position<'_>,
    ) -> (Expression, Vec<MatchArm>, Type) {
        let arm_kind = kind.binding_kind();
        let is_if_let_without_else = kind.is_if_let_without_else();
        let result_ty = self.new_type_var();
        let subject_ty = self.new_type_var();
        let new_subject = self.infer_expression(*subject, &subject_ty);
        self.require_unadapted_value(&new_subject);

        let resolved_subject_ty = new_subject.get_type().resolve_in(&self.env);
        self.check_subject_matchable(&resolved_subject_ty, &new_subject.get_span());
        self.mark_scrutinee_mutated_for_writable_components(&new_subject, &resolved_subject_ty);

        let is_statement = !position.is_value();

        let arms_independent = is_statement || is_if_let_without_else;

        if let Position::Value(expected_ty) = position {
            if is_if_let_without_else {
                let unit = Type::unit();
                self.unify(expected_ty, &unit, &span);
                let _ = self.try_unify(&result_ty, &unit, &span);
            } else {
                self.unify(expected_ty, &result_ty, &span);
            }
        }

        let joins_arm_types = !arms_independent && result_ty.resolve_in(&self.env).is_variable();

        let frame_match_arm =
            matches!(kind, MatchArmsKind::Match) && !arms_independent && !joins_arm_types;

        let mut branches = Vec::new();
        let new_arms = arms
            .into_iter()
            .map(|a| {
                self.with_scope(arm_scope(&a), |this| {
                    let pattern_ty = subject_ty.resolve_in(&this.env);
                    let new_pattern = this.infer_pattern(a.pattern, pattern_ty, arm_kind);

                    let new_guard = a.guard.map(|guard| Box::new(this.infer_condition(*guard)));

                    let arm_ty = joins_arm_types.then(|| this.new_type_var());
                    let position = match &arm_ty {
                        _ if arms_independent => Position::Statement,
                        Some(arm_ty) => Position::Value(arm_ty),
                        None => Position::Value(&result_ty),
                    };
                    let expectation = frame_match_arm.then(|| Expectation {
                        role: ExpectationRole::MatchArm,
                        span: a.expression.get_span(),
                        expected_ty: result_ty.clone(),
                        write_context: None,
                    });

                    let new_expression =
                        this.infer_arm_expression(*a.expression, position, expectation);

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
            .collect::<Vec<_>>();

        let every_arm_exits = !new_arms.is_empty()
            && new_arms
                .iter()
                .all(|arm| arm.expression.diverges().is_some());
        if joins_arm_types && every_arm_exits {
            self.unify(&result_ty, &Type::never(), &span);
        } else if joins_arm_types {
            self.unify_joined_branches(&result_ty, &branches, &span);
        } else if is_statement && let Some(first_arm) = new_arms.first() {
            let first_ty = first_arm.expression.get_type();
            let _ = self.try_unify(&result_ty, &first_ty, &span);
        }

        (new_subject, new_arms, result_ty)
    }
}

pub(super) fn arm_scope(arm: &MatchArm) -> Span {
    let body = arm.expression.get_span();
    arm.guard
        .as_deref()
        .map_or(body, |guard| guard.get_span().merge(body))
}
