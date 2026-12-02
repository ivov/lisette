use crate::inspect::comparison::{RangeLimit, fitting_integer_literal_comparison, tighter_limit};
use crate::inspect::equivalence::is_side_effect_free;
use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::expressions_equivalent;

pub(crate) fn check_redundant_comparison(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = expression
    else {
        return;
    };

    use BinaryOperator::*;
    if !matches!(operator, And | Or) {
        return;
    }

    let Some((left_operand, left_interval)) = comparison_interval(left) else {
        return;
    };
    let Some((right_operand, right_interval)) = comparison_interval(right) else {
        return;
    };

    if !is_side_effect_free(left_operand) || !expressions_equivalent(left_operand, right_operand) {
        return;
    }

    let left_is_subset = is_subset(left_interval, right_interval);
    let right_is_subset = is_subset(right_interval, left_interval);
    if left_is_subset == right_is_subset {
        return;
    }

    let redundant_span = match operator {
        Or if left_is_subset => left.get_span(),
        Or => right.get_span(),
        And if left_is_subset => right.get_span(),
        And => left.get_span(),
        _ => return,
    };

    state
        .sink
        .push(diagnostics::lint::redundant_comparison(&redundant_span));
}

#[derive(Clone, Copy)]
struct Interval {
    low: Option<RangeLimit>,
    high: Option<RangeLimit>,
}

fn comparison_interval(expression: &Expression) -> Option<(&Expression, Interval)> {
    use BinaryOperator::*;
    let (operand, operator, limit) = fitting_integer_literal_comparison(expression)?;

    let interval = match operator {
        LessThan => Interval {
            low: None,
            high: Some(RangeLimit::new(limit, false)),
        },
        LessThanOrEqual => Interval {
            low: None,
            high: Some(RangeLimit::new(limit, true)),
        },
        GreaterThan => Interval {
            low: Some(RangeLimit::new(limit, false)),
            high: None,
        },
        GreaterThanOrEqual => Interval {
            low: Some(RangeLimit::new(limit, true)),
            high: None,
        },
        Equal => Interval {
            low: Some(RangeLimit::new(limit, true)),
            high: Some(RangeLimit::new(limit, true)),
        },
        _ => return None,
    };

    Some((operand, interval))
}

fn is_subset(inner: Interval, outer: Interval) -> bool {
    tighter_limit(inner.low, outer.low, |x, y| x > y) == inner.low
        && tighter_limit(inner.high, outer.high, |x, y| x < y) == inner.high
}
