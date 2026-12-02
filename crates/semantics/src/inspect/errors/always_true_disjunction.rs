use crate::inspect::comparison::{RangeLimit, fitting_integer_literal_comparison, tighter_limit};
use crate::inspect::equivalence::{expressions_equivalent, is_side_effect_free, is_stable_boolean};
use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::{BinaryOperator, Expression, Span};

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
    claim_and_collect_disjuncts(expression, root_span, &mut disjuncts, state);

    let mut false_sets: Vec<FalseSet> = Vec::new();
    let mut always_true = false;
    for disjunct in disjuncts {
        if !is_side_effect_free(disjunct) {
            always_true |= false_sets.iter().any(|set| set.is_empty());
            false_sets.clear();
            continue;
        }
        if let Some((operand, range, constraint)) = falsifying_constraint(disjunct) {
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
        } else if !is_stable_boolean(disjunct) {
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

fn claim_and_collect_disjuncts<'a>(
    expression: &'a Expression,
    root_span: &Span,
    disjuncts: &mut Vec<&'a Expression>,
    state: &mut FileVisitState,
) {
    match expression.unwrap_parens() {
        Expression::Binary {
            operator: BinaryOperator::Or,
            left,
            right,
            span,
            ..
        } => {
            if span != root_span {
                state.claim(ClaimKind::AlwaysTrueDisjunction, *span);
            }
            claim_and_collect_disjuncts(left, root_span, disjuncts, state);
            claim_and_collect_disjuncts(right, root_span, disjuncts, state);
        }
        other => disjuncts.push(other),
    }
}

enum FalseConstraint {
    Bounded {
        low: Option<RangeLimit>,
        high: Option<RangeLimit>,
    },
    Excluded(i128),
}

fn falsifying_constraint(
    expression: &Expression,
) -> Option<(&Expression, (i128, i128), FalseConstraint)> {
    use BinaryOperator::*;
    let (operand, operator, literal) = fitting_integer_literal_comparison(expression)?;
    let range = operand
        .get_type()
        .as_simple()
        .and_then(|kind| kind.integer_range())?;

    let constraint = match operator {
        LessThan => FalseConstraint::Bounded {
            low: Some(RangeLimit::new(literal, true)),
            high: None,
        },
        LessThanOrEqual => FalseConstraint::Bounded {
            low: Some(RangeLimit::new(literal, false)),
            high: None,
        },
        GreaterThan => FalseConstraint::Bounded {
            low: None,
            high: Some(RangeLimit::new(literal, true)),
        },
        GreaterThanOrEqual => FalseConstraint::Bounded {
            low: None,
            high: Some(RangeLimit::new(literal, false)),
        },
        Equal => FalseConstraint::Excluded(literal),
        NotEqual => FalseConstraint::Bounded {
            low: Some(RangeLimit::new(literal, true)),
            high: Some(RangeLimit::new(literal, true)),
        },
        _ => return None,
    };

    Some((operand, range, constraint))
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

    fn add(&mut self, constraint: FalseConstraint) {
        match constraint {
            FalseConstraint::Bounded { low, high } => {
                self.low = tighter_limit(Some(self.low), low, |a, b| a > b).unwrap_or(self.low);
                self.high = tighter_limit(Some(self.high), high, |a, b| a < b).unwrap_or(self.high);
            }
            FalseConstraint::Excluded(value) => self.excluded.push(value),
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
