use crate::inspect::comparison::{MaskComparison, MaskOp, mask_comparison};
use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

pub(crate) fn check_bad_bit_mask(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary { span, .. } = expression else {
        return;
    };
    let Some(mask) = mask_comparison(expression, state.store) else {
        return;
    };
    let Some(always_true) = constant_result(&mask) else {
        return;
    };
    state
        .sink
        .push(diagnostics::lint::bad_bit_mask(span, always_true));
}

fn constant_result(mask: &MaskComparison) -> Option<bool> {
    use BinaryOperator::*;
    match mask.operator {
        Equal | NotEqual => equality_result(mask),
        LessThan | LessThanOrEqual | GreaterThan | GreaterThanOrEqual => relational_result(mask),
        _ => None,
    }
}

fn equality_result(mask: &MaskComparison) -> Option<bool> {
    let reachable = match mask.mask_op {
        MaskOp::And => (mask.constant & mask.mask) == mask.constant,
        MaskOp::Or => (mask.constant | mask.mask) == mask.constant,
    };
    if reachable {
        return None;
    }
    Some(matches!(mask.operator, BinaryOperator::NotEqual))
}

fn relational_result(mask: &MaskComparison) -> Option<bool> {
    let (low, high) = mask_range(mask)?;
    let always_true = relational_result_over_range(low, high, mask.operator, mask.constant)?;
    let (type_low, type_high) = mask.kind.integer_range()?;
    if relational_result_over_range(type_low, type_high, mask.operator, mask.constant).is_some() {
        return None;
    }
    Some(always_true)
}

fn mask_range(mask: &MaskComparison) -> Option<(i128, i128)> {
    if mask.mask < 1 {
        return None;
    }
    match mask.mask_op {
        MaskOp::And => Some((0, mask.mask)),
        MaskOp::Or => {
            if !mask.kind.is_unsigned_int() {
                return None;
            }
            let (_, max) = mask.kind.integer_range()?;
            Some((mask.mask, max))
        }
    }
}

fn relational_result_over_range(
    low: i128,
    high: i128,
    operator: BinaryOperator,
    constant: i128,
) -> Option<bool> {
    let at_low = relational_holds(low, operator, constant);
    if at_low == relational_holds(high, operator, constant) {
        Some(at_low)
    } else {
        None
    }
}

fn relational_holds(value: i128, operator: BinaryOperator, constant: i128) -> bool {
    use BinaryOperator::*;
    match operator {
        LessThan => value < constant,
        LessThanOrEqual => value <= constant,
        GreaterThan => value > constant,
        GreaterThanOrEqual => value >= constant,
        _ => false,
    }
}
