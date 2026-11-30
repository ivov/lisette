use crate::infer::core::context::{
    ArmAgreement, BranchArm, BranchSubsumption, Expectation, ExpectationRole,
};
use crate::task::EnvResolve;
use syntax::ast::BindingKind;
use syntax::ast::{Expression, IfLetAlternative, MatchArm, Pattern, Span};
use syntax::program::ValueUseKey;
use syntax::types::Type;

use crate::infer::core::context::InferCtx;
use crate::infer::rules::position::Position;

/// Outcome of unifying branch types: kept first, widened to a supertype, or failed.
enum BranchReconciliation {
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
    pub(super) fn reconcile_and_unify(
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
            .any(|branch| self.contains_pending_branch_var(branch.ty()))
        {
            self.record_branch_subsumption(result_ty, branches, ArmAgreement::NotCompared);
            return;
        }
        match self.reconcile_branch_types(branches, span) {
            BranchReconciliation::FirstBranch => {
                self.unify(result_ty, branches[0].ty(), span);
            }
            BranchReconciliation::Widened(ty) => {
                self.unify(result_ty, &ty, span);
            }
            BranchReconciliation::Failed => {
                self.record_branch_subsumption(result_ty, branches, ArmAgreement::Conflicting);
            }
        }
    }

    fn record_branch_subsumption(
        &mut self,
        result_ty: &Type,
        branches: &[BranchArm],
        arm_agreement: ArmAgreement,
    ) {
        self.file_checks
            .pending_mut()
            .branch_subsumptions
            .push(BranchSubsumption {
                result_ty: result_ty.clone(),
                arms: branches.to_vec(),
                arm_agreement,
            });
    }

    fn contains_pending_branch_var(&self, ty: &Type) -> bool {
        self.file_checks.branches().iter().any(|o| {
            let Type::Var { id, .. } = self.env.shallow_resolve(&o.result_ty) else {
                return false;
            };
            self.env.occurs(id, ty)
        })
    }

    pub(crate) fn resolve_branch_subsumptions(&mut self, obligations: Vec<BranchSubsumption>) {
        for obligation in obligations.into_iter().rev() {
            let result_ty = if matches!(obligation.arm_agreement, ArmAgreement::Conflicting)
                && self
                    .store
                    .resolves_to_unknown(&obligation.result_ty.resolve_in(&self.env))
            {
                self.new_type_var()
            } else {
                obligation.result_ty
            };
            for branch in &obligation.arms {
                let arm = branch.ty().resolve_in(&self.env);
                if arm.is_never() || arm.is_error() {
                    continue;
                }
                let ((unification, reported), witnesses) = self.selecting_witnesses(|this| {
                    this.tracking_diagnostics(|this| {
                        this.try_unify(&result_ty, branch.ty(), &branch.span())
                    })
                });
                self.attach_witnesses(branch.values(), &witnesses);
                if unification.is_err() && !reported {
                    let result = result_ty.resolve_in(&self.env);
                    self.sink.push(diagnostics::infer::branch_type_mismatch(
                        &arm,
                        branch.span(),
                        &result,
                    ));
                }
            }
        }
    }

    fn reconcile_branch_types(
        &mut self,
        branches: &[BranchArm],
        span: &Span,
    ) -> BranchReconciliation {
        if branches.len() < 2 {
            return BranchReconciliation::FirstBranch;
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

            return BranchReconciliation::Failed;
        }

        match widened_to {
            Some(ty) => BranchReconciliation::Widened(ty),
            None => BranchReconciliation::FirstBranch,
        }
    }

    pub(super) fn ensure_subject_matchable(&mut self, ty: &Type, span: &Span) {
        match ty {
            _ if ty.is_unknown() => {
                self.sink
                    .push(diagnostics::infer::cannot_match_on_unknown(*span));
            }
            Type::Nominal { .. } => {}
            Type::Function(_) => {
                self.sink
                    .push(diagnostics::infer::cannot_match_on_functions(*span));
            }
            Type::Var { .. } | Type::Uninferred | Type::Ignored => {
                self.sink
                    .push(diagnostics::infer::cannot_match_on_unconstrained_type(
                        *span,
                    ));
            }
            Type::Forall { body, .. } => {
                self.ensure_subject_matchable(body, span);
            }
            Type::Parameter(_) => {}
            Type::Tuple(_) => {}
            Type::Array { .. } => {}
            Type::Never | Type::Error => {}
            Type::ImportNamespace(_) => {}
            Type::ReceiverPlaceholder => {}
            Type::Simple(_) | Type::Compound { .. } => {}
        }
    }

    pub(super) fn infer_if(
        &mut self,
        condition: Box<Expression>,
        consequence: Box<Expression>,
        alternative: Option<Box<Expression>>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let consequence_ty = self.new_type_var();
        let alternative_ty = self.new_type_var();

        let is_expression = Position::of(expected_ty).is_value();
        let has_no_else = alternative.is_none();
        let bodies_are_values = is_expression && !has_no_else;

        // When expected_ty is already resolved to a concrete type (e.g. an
        // interface from a return type annotation), use a shared type variable
        // (like match does) so both branches can satisfy interface constraints.
        let expected_is_concrete =
            bodies_are_values && !expected_ty.resolve_in(&self.env).is_variable();

        if expected_is_concrete {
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

        // Branch bodies are tail-like contexts where Never calls are valid.
        let new_consequence = self.infer_root_expression(*consequence, consequence_position);
        let new_alternative = alternative
            .map(|alternative| self.infer_root_expression(*alternative, alternative_position));

        let every_branch_exits = new_consequence.diverges().is_some()
            && new_alternative
                .as_ref()
                .is_some_and(|alternative| alternative.diverges().is_some());

        if has_no_else {
            // An `if` without `else` always has type () (unit), like Rust.
            // The consequence body can produce any type, it's discarded.
            if is_expression {
                let unit_ty = Type::unit();
                self.unify(expected_ty, &unit_ty, &span);
            }
        } else if is_expression
            && !expected_is_concrete
            && let Some(new_alternative) = new_alternative.as_ref()
        {
            self.reconcile_and_unify(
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
            Type::Never
        } else if !is_expression {
            new_consequence.get_type()
        } else if !expected_is_concrete {
            expected_ty.resolve_in(&self.env)
        } else {
            consequence_ty
        };

        let new_condition = self.infer_condition(*condition);
        if let Some(span) = Self::find_propagate(&new_condition) {
            self.sink
                .push(diagnostics::infer::propagate_in_condition(span));
        }
        Expression::If {
            id: self.fresh_expression_id(),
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
        expected_ty: &Type,
    ) -> Expression {
        let (new_subject, new_arms, result_ty) =
            self.infer_match_arms(subject, arms, MatchArmsKind::Match, span, expected_ty);

        Expression::Match {
            id: self.fresh_expression_id(),
            subject: new_subject.into(),
            arms: new_arms,
            ty: result_ty,
            span,
        }
    }

    pub(super) fn infer_if_let(
        &mut self,
        expression: Expression,
        expected_ty: &Type,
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
                    span: alternative.get_span(),
                },
                guard: None,
                expression: Box::new(alternative),
            },
        ];

        let (new_scrutinee, mut new_arms, result_ty) =
            self.infer_match_arms(scrutinee, arms, kind, span, expected_ty);

        let wildcard_arm = new_arms.pop().expect("if-let has an else arm");
        let pattern_arm = new_arms.pop().expect("if-let has a pattern arm");

        let id = self.fresh_expression_id();
        if else_span.is_none() {
            self.facts
                .value_uses
                .implicit_units
                .push((id, wildcard_arm.expression.id()));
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
        expected_ty: &Type,
    ) -> (Expression, Vec<MatchArm>, Type) {
        let arm_kind = kind.binding_kind();
        let is_if_let_without_else = kind.is_if_let_without_else();
        let result_ty = self.new_type_var();
        let subject_ty = self.new_type_var();
        let new_subject = self.infer_expression(*subject, &subject_ty);

        let resolved_subject_ty = new_subject.get_type().resolve_in(&self.env);
        self.ensure_subject_matchable(&resolved_subject_ty, &new_subject.get_span());
        self.mark_scrutinee_grant(&new_subject, &resolved_subject_ty);

        let is_statement = !Position::of(expected_ty).is_value();

        // if-let without else always has type (), like if without else.
        // Arms don't need to agree since the result is always ().
        let arms_independent = is_statement || is_if_let_without_else;

        if !is_statement {
            if is_if_let_without_else {
                let unit = Type::unit();
                self.unify(expected_ty, &unit, &span);
                let _ = self.try_unify(&result_ty, &unit, &span);
            } else {
                self.unify(expected_ty, &result_ty, &span);
            }
        }

        let needs_reconciliation =
            !arms_independent && result_ty.resolve_in(&self.env).is_variable();

        let frame_match_arm =
            matches!(kind, MatchArmsKind::Match) && !arms_independent && !needs_reconciliation;

        let mut branches = Vec::new();
        let new_arms = arms
            .into_iter()
            .map(|a| {
                self.with_scope(|this| {
                    let pattern_ty = subject_ty.resolve_in(&this.env);
                    let new_pattern = this.infer_pattern(a.pattern, pattern_ty, arm_kind);

                    let new_guard = a.guard.map(|guard| Box::new(this.infer_condition(*guard)));

                    let arm_ty = needs_reconciliation.then(|| this.new_type_var());
                    let position = match &arm_ty {
                        _ if arms_independent => Position::Statement,
                        Some(arm_ty) => Position::Value(arm_ty),
                        None => Position::Value(&result_ty),
                    };
                    // Arm body is a tail-like context where Never calls are valid.
                    let new_expression = if frame_match_arm {
                        let expectation = Expectation {
                            role: ExpectationRole::MatchArm,
                            span: a.expression.get_span(),
                            expected_ty: result_ty.clone(),
                            value_context: None,
                        };
                        this.with_expectation(expectation, |this| {
                            this.infer_root_expression(*a.expression, position)
                        })
                    } else {
                        this.infer_root_expression(*a.expression, position)
                    };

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
        if needs_reconciliation && every_arm_exits {
            self.unify(&result_ty, &Type::Never, &span);
        } else if needs_reconciliation {
            self.reconcile_and_unify(&result_ty, &branches, &span);
        } else if is_statement && let Some(first_arm) = new_arms.first() {
            // In statement position, set the match's type from the first arm so the
            // expression still has a well-defined type for inspection, even though
            // arms are not required to agree.
            let first_ty = first_arm.expression.get_type();
            let _ = self.try_unify(&result_ty, &first_ty, &span);
        }

        (new_subject, new_arms, result_ty)
    }
}
