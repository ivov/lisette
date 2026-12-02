use crate::inspect::comparison::{RangeLimit, fitting_integer_literal_comparison, tighter_limit};
use crate::inspect::equivalence::{expressions_equivalent, is_side_effect_free, is_stable_boolean};
use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::{BinaryOperator, Expression, Span};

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
    claim_and_collect_conjuncts(expression, root_span, &mut conjuncts, state);

    let mut satisfying_sets: Vec<SatisfyingSet> = Vec::new();
    let mut impossible = false;
    for conjunct in conjuncts {
        if !is_side_effect_free(conjunct) {
            impossible |= satisfying_sets.iter().any(|set| set.is_empty());
            satisfying_sets.clear();
            continue;
        }
        if let Some((operand, constraint)) = comparison_constraint(conjunct) {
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
        } else if !is_stable_boolean(conjunct) {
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

fn claim_and_collect_conjuncts<'a>(
    expression: &'a Expression,
    root_span: &Span,
    conjuncts: &mut Vec<&'a Expression>,
    state: &mut FileVisitState,
) {
    match expression.unwrap_parens() {
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
            span,
            ..
        } => {
            if span != root_span {
                state.claim(ClaimKind::ImpossibleComparison, *span);
            }
            claim_and_collect_conjuncts(left, root_span, conjuncts, state);
            claim_and_collect_conjuncts(right, root_span, conjuncts, state);
        }
        other => conjuncts.push(other),
    }
}

enum Constraint {
    Bounded {
        low: Option<RangeLimit>,
        high: Option<RangeLimit>,
    },
    Excluded(i128),
}

fn comparison_constraint(expression: &Expression) -> Option<(&Expression, Constraint)> {
    use BinaryOperator::*;
    let (operand, operator, literal) = fitting_integer_literal_comparison(expression)?;

    let constraint = match operator {
        LessThan => Constraint::Bounded {
            low: None,
            high: Some(RangeLimit::new(literal, false)),
        },
        LessThanOrEqual => Constraint::Bounded {
            low: None,
            high: Some(RangeLimit::new(literal, true)),
        },
        GreaterThan => Constraint::Bounded {
            low: Some(RangeLimit::new(literal, false)),
            high: None,
        },
        GreaterThanOrEqual => Constraint::Bounded {
            low: Some(RangeLimit::new(literal, true)),
            high: None,
        },
        Equal => Constraint::Bounded {
            low: Some(RangeLimit::new(literal, true)),
            high: Some(RangeLimit::new(literal, true)),
        },
        NotEqual => Constraint::Excluded(literal),
        _ => return None,
    };

    Some((operand, constraint))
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

    fn add(&mut self, constraint: Constraint) {
        match constraint {
            Constraint::Bounded { low, high } => {
                self.low = tighter_limit(self.low, low, |a, b| a > b);
                self.high = tighter_limit(self.high, high, |a, b| a < b);
            }
            Constraint::Excluded(value) => self.excluded.push(value),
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
