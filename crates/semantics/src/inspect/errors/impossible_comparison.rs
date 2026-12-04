use crate::inspect::comparison::{
    ComparisonConstraint, RangeLimit, claim_and_collect_chain, comparison_constraint,
    fitting_integer_literal_comparison, tighter_limit,
};
use crate::inspect::equivalence::{expressions_equivalent, is_repeatable, is_stable_boolean};
use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::{BinaryOperator, Expression};

pub(super) fn check(expression: &Expression, state: &mut FileVisitState) {
    let Expression::Binary {
        operator: BinaryOperator::And,
        span: root_span,
        ..
    } = expression
    else {
        return;
    };

    if state.is_claimed(ClaimKind::ImpossibleComparison, root_span) {
        return;
    }

    let mut conjuncts = Vec::new();
    claim_and_collect_chain(
        expression,
        BinaryOperator::And,
        root_span,
        ClaimKind::ImpossibleComparison,
        &mut conjuncts,
        state,
    );

    let mut satisfying_sets: Vec<SatisfyingSet> = Vec::new();
    let mut impossible = false;
    for conjunct in conjuncts {
        if !is_repeatable(conjunct) {
            impossible |= satisfying_sets.iter().any(|set| set.is_empty());
            satisfying_sets.clear();
            continue;
        }
        if let Some((operand, operator, literal)) =
            fitting_integer_literal_comparison(state.store, conjunct)
            && let Some(constraint) = comparison_constraint(operator, literal)
        {
            match satisfying_sets
                .iter_mut()
                .find(|set| expressions_equivalent(set.operand, operand))
            {
                Some(set) => set.add(constraint),
                None => {
                    let mut set = SatisfyingSet::new(operand);
                    set.add(constraint);
                    satisfying_sets.push(set);
                }
            }
        } else if !is_stable_boolean(state.store, conjunct) {
            impossible |= satisfying_sets.iter().any(|set| set.is_empty());
            satisfying_sets.clear();
        }
    }
    impossible |= satisfying_sets.iter().any(|set| set.is_empty());

    if impossible {
        state
            .sink
            .push(diagnostics::infer::impossible_comparison(root_span));
    }
}

struct SatisfyingSet<'a> {
    operand: &'a Expression,
    low: Option<RangeLimit>,
    high: Option<RangeLimit>,
    excluded: Vec<i128>,
}

impl<'a> SatisfyingSet<'a> {
    fn new(operand: &'a Expression) -> Self {
        SatisfyingSet {
            operand,
            low: None,
            high: None,
            excluded: Vec::new(),
        }
    }

    fn add(&mut self, constraint: ComparisonConstraint) {
        match constraint {
            ComparisonConstraint::Bounded { low, high } => {
                self.low = tighter_limit(self.low, low, |a, b| a > b);
                self.high = tighter_limit(self.high, high, |a, b| a < b);
            }
            ComparisonConstraint::Excluded(value) => self.excluded.push(value),
        }
    }

    fn is_empty(&self) -> bool {
        let (Some(low), Some(high)) = (self.low, self.high) else {
            return false;
        };
        if low.value > high.value {
            return true;
        }
        if low.value == high.value {
            return !(low.inclusive && high.inclusive) || self.excluded.contains(&low.value);
        }
        false
    }
}
