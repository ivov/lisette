use crate::inspect::comparison::{MaskComparison, MaskOp, mask_comparison};
use crate::inspect::walk::FileVisitState;
use syntax::ast::{BinaryOperator, Expression};

pub(crate) fn check_ineffective_bit_mask(expression: &Expression, state: &FileVisitState) {
    let Expression::Binary { span, .. } = expression else {
        return;
    };
    let Some(mask) = mask_comparison(expression, state.store) else {
        return;
    };
    if mask.mask_op != MaskOp::Or || !is_ineffective(&mask) {
        return;
    }

    state.sink.push(diagnostics::lint::ineffective_bit_mask(
        span,
        "|",
        mask.mask,
        mask.constant,
    ));
}

fn is_ineffective(mask: &MaskComparison) -> bool {
    use BinaryOperator::*;
    if mask.mask < 1 {
        return false;
    }
    let constant = mask.constant;
    match mask.operator {
        LessThan | GreaterThanOrEqual => is_power_of_two(constant) && mask.mask < constant,
        LessThanOrEqual | GreaterThan => is_power_of_two(constant + 1) && mask.mask <= constant,
        _ => false,
    }
}

fn is_power_of_two(value: i128) -> bool {
    value > 0 && value & (value - 1) == 0
}
