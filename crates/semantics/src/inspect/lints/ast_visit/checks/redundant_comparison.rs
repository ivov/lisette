use crate::inspect::comparison::{
    ComparisonConstraint, RangeLimit, comparison_constraint, fitting_integer_literal_comparison,
    tighter_limit,
};
use crate::inspect::equivalence::is_repeatable;
use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use syntax::ast::{BinaryOperator, Expression};

use super::helpers::expressions_equivalent;

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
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

    let Some((left_operand, left_interval)) = comparison_interval(state.store, left) else {
        return;
    };
    let Some((right_operand, right_interval)) = comparison_interval(state.store, right) else {
        return;
    };

    if !is_repeatable(left_operand) || !expressions_equivalent(left_operand, right_operand) {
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

type Interval = (Option<RangeLimit>, Option<RangeLimit>);

fn comparison_interval<'a>(
    store: &Store,
    expression: &'a Expression,
) -> Option<(&'a Expression, Interval)> {
    let (operand, operator, literal) = fitting_integer_literal_comparison(store, expression)?;
    let ComparisonConstraint::Bounded { low, high } = comparison_constraint(operator, literal)?
    else {
        return None;
    };
    Some((operand, (low, high)))
}

fn is_subset((inner_low, inner_high): Interval, (outer_low, outer_high): Interval) -> bool {
    tighter_limit(inner_low, outer_low, |x, y| x > y) == inner_low
        && tighter_limit(inner_high, outer_high, |x, y| x < y) == inner_high
}
