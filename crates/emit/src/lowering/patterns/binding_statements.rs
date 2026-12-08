use crate::Planner;
use crate::lookup::facts::inline_uses::is_inline_candidate;
use crate::lookup::state::bindings::{BindingValue, InlineExpression};
use crate::lookup::state::scope::ScopeState;
use crate::lowering::abi::dynamic_cast::CastProbe;
use crate::lowering::patterns::decision_tree::{
    AccessPath, Check, PatternBinding, PatternInfo, SubjectRoot, lift_root_assertion,
    render_condition,
};
use crate::lowering::patterns::tree_planner::MatchSubject;
use crate::target::ir::bodies::{Definition, LoweredStatement, Statement, assign, define_many};
use crate::target::ir::go_expression::GoBinaryOperator;
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::values::{GoExpression, Stability};
use syntax::ast::Expression;

pub(in crate::lowering) struct AssertedPattern {
    subject: MatchSubject,
    pub ok_test: Option<GoExpression>,
    pub checks: Vec<Check>,
    pub bindings: Vec<PatternBinding>,
}

impl AssertedPattern {
    pub(in crate::lowering) fn root(&self) -> SubjectRoot<'_> {
        self.subject.root()
    }

    pub(in crate::lowering) fn is_irrefutable(&self) -> bool {
        self.ok_test.is_none() && self.checks.is_empty()
    }

    pub(in crate::lowering) fn condition(&self, scope: &mut ScopeState) -> GoExpression {
        let condition = render_condition(scope, &self.checks, self.root());
        match &self.ok_test {
            None => condition,
            Some(ok) if self.checks.is_empty() => ok.clone(),
            Some(ok) => GoExpression::binary(ok.clone(), GoBinaryOperator::And, condition),
        }
    }
}

fn requires_asserted_subject(checks: &[Check], bindings: &[PatternBinding]) -> bool {
    !checks.is_empty() || bindings.iter().any(|b| b.target.is_named())
}

impl Planner<'_> {
    pub(in crate::lowering) fn apply_root_assertion(
        &mut self,
        statements: &mut Vec<Statement>,
        info: PatternInfo,
        subject: &GoExpression,
    ) -> AssertedPattern {
        let PatternInfo {
            mut checks,
            bindings,
            ..
        } = info;
        let narrowed = match lift_root_assertion(&mut checks) {
            Some(probes) if requires_asserted_subject(&checks, &bindings) => {
                let [probe] = probes.as_slice() else {
                    unreachable!("multi-type root assertions only reach match destructure paths")
                };
                let expression = probe.value(subject.clone());
                let var = self.hoist_temp(statements, "asserted", expression);
                MatchSubject::Narrowed {
                    subject: subject.clone(),
                    probe: probe.clone(),
                    value: GoExpression::identifier(var),
                }
            }
            _ => MatchSubject::Var(subject.clone()),
        };

        AssertedPattern {
            subject: narrowed,
            ok_test: None,
            checks,
            bindings,
        }
    }

    pub(in crate::lowering) fn apply_refutable_root_assertion(
        &mut self,
        statements: &mut Vec<Statement>,
        info: PatternInfo,
        subject: &GoExpression,
    ) -> AssertedPattern {
        let PatternInfo {
            mut checks,
            bindings,
            ..
        } = info;
        let Some(probes) = lift_root_assertion(&mut checks) else {
            return AssertedPattern {
                subject: MatchSubject::Var(subject.clone()),
                ok_test: None,
                checks,
                bindings,
            };
        };

        let needs_asserted = requires_asserted_subject(&checks, &bindings);
        let (narrowed, ok_test) = match probes.as_slice() {
            [probe] => {
                let asserted_lhs = if needs_asserted {
                    self.fresh_declared("asserted")
                } else {
                    GoIdentifier::blank()
                };
                let ok = self.fresh_declared("ok");
                statements.push(define_many(
                    vec![asserted_lhs.clone(), ok.clone()],
                    probe.pair(subject.clone()),
                ));
                let narrowed = needs_asserted.then(|| MatchSubject::Narrowed {
                    subject: subject.clone(),
                    probe: probe.clone(),
                    value: GoExpression::identifier(asserted_lhs),
                });
                (narrowed, Some(GoExpression::identifier(ok)))
            }
            multiple => (
                None,
                Some(self.assert_any_root_type(statements, subject, multiple)),
            ),
        };

        AssertedPattern {
            subject: narrowed.unwrap_or_else(|| MatchSubject::Var(subject.clone())),
            ok_test,
            checks,
            bindings,
        }
    }

    fn assert_any_root_type(
        &mut self,
        statements: &mut Vec<Statement>,
        subject: &GoExpression,
        probes: &[CastProbe],
    ) -> GoExpression {
        probes
            .iter()
            .map(|probe| {
                let ok = self.fresh_declared("ok");
                statements.push(define_many(
                    vec![GoIdentifier::blank(), ok.clone()],
                    probe.pair(subject.clone()),
                ));
                GoExpression::identifier(ok)
            })
            .reduce(|left, right| GoExpression::binary(left, GoBinaryOperator::Or, right))
            .expect("a multi-type assertion names at least one type")
    }

    pub(in crate::lowering) fn tree_binding_statements(
        &mut self,
        statements: &mut Vec<Statement>,
        bindings: &[PatternBinding],
        subject: SubjectRoot<'_>,
        consumers: &[&Expression],
    ) {
        let mut casts = Vec::new();
        for binding in bindings {
            let Some(go_name) = binding.target.go_name() else {
                self.bind_inline_unit(binding);
                continue;
            };

            let access_expression =
                self.render_binding_path(statements, &binding.path, subject, &mut casts);
            if binding.coercion.is_identity()
                && self.queries().path_local_stability(&access_expression) != Stability::Observable
                && is_inline_candidate(&binding.binding_ids, consumers)
            {
                let stability = self.queries().path_read_stability(&access_expression);
                self.scope.bind_inline_expression(
                    &binding.lisette_name,
                    &binding.binding_ids,
                    InlineExpression::new(access_expression, stability),
                );
                continue;
            }
            let (setup, access_expression) =
                binding.coercion.clone().lower(self, access_expression);
            statements.extend(setup);
            let name = self.claim_binding(&binding.lisette_name, &binding.binding_ids, go_name);

            statements
                .push(LoweredStatement::Define(Definition::single(name, access_expression)).into());
        }
    }

    fn render_binding_path(
        &mut self,
        statements: &mut Vec<Statement>,
        path: &AccessPath,
        subject: SubjectRoot<'_>,
        casts: &mut Vec<(AccessPath, GoExpression)>,
    ) -> GoExpression {
        let Some((cast_path, before, probe, after)) = path.split_last_helper_cast(subject) else {
            return path.render(subject);
        };
        let cached = casts
            .iter()
            .find(|(path, _)| *path == cast_path)
            .map(|(_, value)| value.clone());
        let value = match cached {
            Some(value) => value,
            None => {
                let operand = self.render_binding_path(statements, &before, subject, casts);
                let local = self.hoist_temp(statements, "asserted", probe.value(operand));
                let value = GoExpression::identifier(local);
                casts.push((cast_path, value.clone()));
                value
            }
        };
        after.render(SubjectRoot::Var(&value))
    }

    pub(in crate::lowering) fn bind_inline_unit(&mut self, binding: &PatternBinding) {
        let unit = self.unit_value(None, None);
        self.scope.bind_inline_expression(
            &binding.lisette_name,
            &binding.binding_ids,
            InlineExpression::new(unit, Stability::Fixed),
        );
    }

    pub(in crate::lowering) fn with_tree_bindings<R>(
        &mut self,
        statements: &mut Vec<Statement>,
        bindings: &[PatternBinding],
        subject: SubjectRoot<'_>,
        body: &Expression,
        f: impl FnOnce(&mut Planner, &mut Vec<Statement>) -> R,
    ) -> R {
        self.with_binding_frame(|planner| {
            planner.tree_binding_statements(statements, bindings, subject, &[body]);
            f(planner, statements)
        })
    }

    pub(in crate::lowering) fn tree_assignment_statements(
        &mut self,
        statements: &mut Vec<Statement>,
        bindings: &[PatternBinding],
        subject: SubjectRoot<'_>,
    ) {
        let mut casts = Vec::new();
        for binding in bindings {
            if !binding.target.is_named() {
                continue;
            }

            let name = binding
                .binding_ids
                .iter()
                .find_map(|id| self.scope.resolve_binding_id(*id))
                .and_then(BindingValue::as_go_identifier)
                .expect("a named alternative binding is registered")
                .clone();

            let access_expression =
                self.render_binding_path(statements, &binding.path, subject, &mut casts);
            let (setup, access_expression) =
                binding.coercion.clone().lower(self, access_expression);
            statements.extend(setup);
            statements.push(assign(GoExpression::identifier(name), access_expression));
        }
    }
}
