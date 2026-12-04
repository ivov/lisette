use crate::inspect::comparison::{
    ComparisonConstraint, RangeLimit, claim_and_collect_chain, comparison_constraint,
    fitting_integer_literal_comparison, negated_comparison, tighter_limit,
};
use crate::inspect::equivalence::{expressions_equivalent, is_repeatable, is_stable_boolean};
use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::{BinaryOperator, Expression};

pub(super) fn check(expression: &Expression, state: &mut FileVisitState) {
    let Expression::Binary {
        operator: BinaryOperator::Or,
        span: root_span,
        ..
    } = expression
    else {
        return;
    };

    if state.is_claimed(ClaimKind::AlwaysTrueDisjunction, root_span) {
        return;
    }

    let mut disjuncts = Vec::new();
    claim_and_collect_chain(
        expression,
        BinaryOperator::Or,
        root_span,
        ClaimKind::AlwaysTrueDisjunction,
        &mut disjuncts,
        state,
    );

    let mut false_sets: Vec<FalseSet> = Vec::new();
    let mut always_true = false;
    for disjunct in disjuncts {
        if !is_repeatable(disjunct) {
            always_true |= false_sets.iter().any(|set| set.is_empty());
            false_sets.clear();
            continue;
        }
        if let Some((operand, operator, literal)) =
            fitting_integer_literal_comparison(state.store, disjunct)
            && let Some(range) = state
                .store
                .unaliased(&operand.get_type())
                .as_simple()
                .and_then(|kind| kind.integer_range())
            && let Some(constraint) = negated_comparison(operator)
                .and_then(|negated| comparison_constraint(negated, literal))
        {
            match false_sets
                .iter_mut()
                .find(|set| expressions_equivalent(set.operand, operand))
            {
                Some(set) => set.add(constraint),
                None => {
                    let mut set = FalseSet::new(operand, range);
                    set.add(constraint);
                    false_sets.push(set);
                }
            }
        } else if !is_stable_boolean(state.store, disjunct) {
            always_true |= false_sets.iter().any(|set| set.is_empty());
            false_sets.clear();
        }
    }
    always_true |= false_sets.iter().any(|set| set.is_empty());

    if always_true {
        state
            .sink
            .push(diagnostics::infer::always_true_disjunction(root_span));
    }
}

struct FalseSet<'a> {
    operand: &'a Expression,
    low: RangeLimit,
    high: RangeLimit,
    excluded: Vec<i128>,
}

impl<'a> FalseSet<'a> {
    fn new(operand: &'a Expression, (min, max): (i128, i128)) -> Self {
        FalseSet {
            operand,
            low: RangeLimit::new(min, true),
            high: RangeLimit::new(max, true),
            excluded: Vec::new(),
        }
    }

    fn add(&mut self, constraint: ComparisonConstraint) {
        match constraint {
            ComparisonConstraint::Bounded { low, high } => {
                self.low = tighter_limit(Some(self.low), low, |a, b| a > b).unwrap_or(self.low);
                self.high = tighter_limit(Some(self.high), high, |a, b| a < b).unwrap_or(self.high);
            }
            ComparisonConstraint::Excluded(value) => self.excluded.push(value),
        }
    }

    fn is_empty(&self) -> bool {
        let low = if self.low.inclusive {
            self.low.value
        } else {
            self.low.value + 1
        };
        let high = if self.high.inclusive {
            self.high.value
        } else {
            self.high.value - 1
        };
        if low > high {
            return true;
        }
        high - low < self.excluded.len() as i128
            && (low..=high).all(|value| self.excluded.contains(&value))
    }
}
