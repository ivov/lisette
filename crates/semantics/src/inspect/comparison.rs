use crate::inspect::walk::{ClaimKind, FileVisitState};
use crate::model::store::Store;
use syntax::ast::{BinaryOperator, Expression, IdentifierResolution, Span, UnaryOperator};
use syntax::types::SimpleKind;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct RangeLimit {
    pub(super) value: i128,
    pub(super) inclusive: bool,
}

impl RangeLimit {
    pub(super) fn new(value: i128, inclusive: bool) -> Self {
        Self { value, inclusive }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MaskOp {
    And,
    Or,
}

pub(super) struct MaskComparison {
    pub(super) mask_op: MaskOp,
    pub(super) mask: i128,
    pub(super) operator: BinaryOperator,
    pub(super) constant: i128,
    pub(super) kind: SimpleKind,
}

pub(super) fn mask_comparison(expression: &Expression, store: &Store) -> Option<MaskComparison> {
    use BinaryOperator::*;
    let Expression::Binary { operator, .. } = expression else {
        return None;
    };
    if !operator.is_comparison() {
        return None;
    }

    let (mask_expr, operator, constant) = integer_literal_comparison(expression)?;

    let Expression::Binary {
        operator: bit_operator,
        left: bit_left,
        right: bit_right,
        ..
    } = mask_expr
    else {
        return None;
    };
    let mask_op = match bit_operator {
        BitwiseAnd => MaskOp::And,
        BitwiseOr => MaskOp::Or,
        _ => return None,
    };
    let bit_left = bit_left.unwrap_parens();
    let bit_right = bit_right.unwrap_parens();
    let mask = match (
        signed_integer_literal(bit_left),
        signed_integer_literal(bit_right),
    ) {
        (None, Some(mask)) | (Some(mask), None) => mask,
        _ => return None,
    };

    let kind = store.underlying_simple_kind(&mask_expr.get_type())?;
    if !kind.is_ordered() {
        return None;
    }
    let (min, max) = kind.integer_range()?;
    if mask == 0 || mask < min || mask > max || constant < min || constant > max {
        return None;
    }

    Some(MaskComparison {
        mask_op,
        mask,
        operator,
        constant,
        kind,
    })
}

pub(super) fn operands_fit_one_type(store: &Store, left: &Expression, right: &Expression) -> bool {
    match (signed_integer_literal(left), signed_integer_literal(right)) {
        (None, Some(value)) => integer_operand_fits(store, left, value),
        (Some(value), None) => integer_operand_fits(store, right, value),
        (None, None) => is_same_ordered_numeric(store, left, right),
        (Some(_), Some(_)) => false,
    }
}

fn integer_literal_comparison(
    expression: &Expression,
) -> Option<(&Expression, BinaryOperator, i128)> {
    let Expression::Binary {
        operator,
        left,
        right,
        ..
    } = expression.unwrap_parens()
    else {
        return None;
    };
    let left = left.unwrap_parens();
    let right = right.unwrap_parens();
    match (signed_integer_literal(left), signed_integer_literal(right)) {
        (None, Some(literal)) => Some((left, *operator, literal)),
        (Some(literal), None) => Some((right, swap_comparison_sides(*operator), literal)),
        _ => None,
    }
}

pub(super) fn fitting_integer_literal_comparison<'a>(
    store: &Store,
    expression: &'a Expression,
) -> Option<(&'a Expression, BinaryOperator, i128)> {
    let (operand, operator, literal) = integer_literal_comparison(expression)?;
    integer_operand_fits(store, operand, literal).then_some((operand, operator, literal))
}

fn integer_operand_fits(store: &Store, operand: &Expression, value: i128) -> bool {
    match store.unaliased(&operand.get_type()).as_simple() {
        Some(kind) if kind.is_ordered() => match kind.integer_range() {
            Some((min, max)) => min <= value && value <= max,
            None => kind.is_float(),
        },
        _ => false,
    }
}

fn is_same_ordered_numeric(store: &Store, left: &Expression, right: &Expression) -> bool {
    if is_maybe_negated_literal(left) || is_maybe_negated_literal(right) {
        return false;
    }
    match (
        store.unaliased(&left.get_type()).as_simple(),
        store.unaliased(&right.get_type()).as_simple(),
    ) {
        (Some(left_kind), Some(right_kind)) => left_kind == right_kind && left_kind.is_ordered(),
        _ => false,
    }
}

fn is_maybe_negated_literal(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Literal { .. } => true,
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => matches!(expression.unwrap_parens(), Expression::Literal { .. }),
        _ => false,
    }
}

pub(super) fn signed_integer_literal(expression: &Expression) -> Option<i128> {
    if let Some(value) = expression.as_integer() {
        return Some(value as i128);
    }
    if let Expression::Unary {
        operator: UnaryOperator::Negative,
        expression,
        ..
    } = expression
    {
        return expression.as_integer().map(|value| -(value as i128));
    }
    None
}

pub(super) fn swap_comparison_sides(operator: BinaryOperator) -> BinaryOperator {
    use BinaryOperator::*;
    match operator {
        LessThan => GreaterThan,
        GreaterThan => LessThan,
        LessThanOrEqual => GreaterThanOrEqual,
        GreaterThanOrEqual => LessThanOrEqual,
        other => other,
    }
}

pub(super) fn negated_comparison(operator: BinaryOperator) -> Option<BinaryOperator> {
    use BinaryOperator::*;
    Some(match operator {
        Equal => NotEqual,
        NotEqual => Equal,
        LessThan => GreaterThanOrEqual,
        LessThanOrEqual => GreaterThan,
        GreaterThan => LessThanOrEqual,
        GreaterThanOrEqual => LessThan,
        _ => return None,
    })
}

pub(super) enum ComparisonConstraint {
    Bounded {
        low: Option<RangeLimit>,
        high: Option<RangeLimit>,
    },
    Excluded(i128),
}

pub(super) fn comparison_constraint(
    operator: BinaryOperator,
    literal: i128,
) -> Option<ComparisonConstraint> {
    use BinaryOperator::*;
    let limit = |inclusive| Some(RangeLimit::new(literal, inclusive));
    Some(match operator {
        LessThan => ComparisonConstraint::Bounded {
            low: None,
            high: limit(false),
        },
        LessThanOrEqual => ComparisonConstraint::Bounded {
            low: None,
            high: limit(true),
        },
        GreaterThan => ComparisonConstraint::Bounded {
            low: limit(false),
            high: None,
        },
        GreaterThanOrEqual => ComparisonConstraint::Bounded {
            low: limit(true),
            high: None,
        },
        Equal => ComparisonConstraint::Bounded {
            low: limit(true),
            high: limit(true),
        },
        NotEqual => ComparisonConstraint::Excluded(literal),
        _ => return None,
    })
}

pub(super) fn claim_and_collect_chain<'a>(
    expression: &'a Expression,
    chain_operator: BinaryOperator,
    root_span: &Span,
    kind: ClaimKind,
    operands: &mut Vec<&'a Expression>,
    state: &mut FileVisitState,
) {
    match expression.unwrap_parens() {
        Expression::Binary {
            operator,
            left,
            right,
            span,
            ..
        } if *operator == chain_operator => {
            if span != root_span {
                state.claim(kind, *span);
            }
            claim_and_collect_chain(left, chain_operator, root_span, kind, operands, state);
            claim_and_collect_chain(right, chain_operator, root_span, kind, operands, state);
        }
        other => operands.push(other),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MinMaxOp {
    Min,
    Max,
}

pub(super) struct MinMaxCall<'a> {
    pub(super) op: MinMaxOp,
    pub(super) left: &'a Expression,
    pub(super) right: &'a Expression,
}

pub(crate) fn prelude_min_max(expression: &Expression) -> Option<MinMaxCall<'_>> {
    let Expression::Call {
        expression: callee,
        args,
        spread,
        ..
    } = expression
    else {
        return None;
    };
    if spread.is_some() || args.len() != 2 {
        return None;
    }
    let Expression::Identifier {
        resolution: IdentifierResolution::Definition {
            name: qualified, ..
        },
        ..
    } = callee.unwrap_parens()
    else {
        return None;
    };
    let op = match qualified.as_str() {
        "prelude.min" => MinMaxOp::Min,
        "prelude.max" => MinMaxOp::Max,
        _ => return None,
    };
    Some(MinMaxCall {
        op,
        left: &args[0],
        right: &args[1],
    })
}

pub(super) fn tighter_limit(
    first: Option<RangeLimit>,
    second: Option<RangeLimit>,
    first_is_tighter: impl Fn(i128, i128) -> bool,
) -> Option<RangeLimit> {
    match (first, second) {
        (None, other) | (other, None) => other,
        (Some(first), Some(second)) => {
            if first.value == second.value {
                Some(RangeLimit::new(
                    first.value,
                    first.inclusive && second.inclusive,
                ))
            } else if first_is_tighter(first.value, second.value) {
                Some(first)
            } else {
                Some(second)
            }
        }
    }
}
