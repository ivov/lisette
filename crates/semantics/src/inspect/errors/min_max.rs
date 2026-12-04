use crate::inspect::comparison::{MinMaxOp, prelude_min_max, signed_integer_literal};
use crate::inspect::walk::{ClaimKind, FileVisitState};
use syntax::ast::Expression;
use syntax::types::SimpleKind;

pub(super) fn check(expression: &Expression, state: &mut FileVisitState) {
    let span = expression.get_span();
    if state.is_claimed(ClaimKind::MinMax, &span) {
        return;
    }

    let Some(outer) = prelude_min_max(expression) else {
        return;
    };

    let Some(kind) = state.store.unaliased(&expression.get_type()).as_simple() else {
        return;
    };
    if kind.integer_range().is_none() {
        return;
    }

    let (outer_constant, nested) = match (
        in_range_literal(outer.left, kind),
        in_range_literal(outer.right, kind),
    ) {
        (Some(constant), None) => (constant, outer.right),
        (None, Some(constant)) => (constant, outer.left),
        _ => return,
    };

    let nested = nested.unwrap_parens();
    let Some(inner) = prelude_min_max(nested) else {
        return;
    };
    if inner.op == outer.op {
        return;
    }

    let inner_constant = match (
        in_range_literal(inner.left, kind),
        in_range_literal(inner.right, kind),
    ) {
        (Some(constant), None) | (None, Some(constant)) => constant,
        _ => return,
    };

    let always_constant = match outer.op {
        MinMaxOp::Min => outer_constant <= inner_constant,
        MinMaxOp::Max => outer_constant >= inner_constant,
    };
    if !always_constant {
        return;
    }

    state.claim(ClaimKind::MinMax, nested.get_span());
    state
        .sink
        .push(diagnostics::infer::min_max(&span, outer_constant));
}

fn in_range_literal(expression: &Expression, kind: SimpleKind) -> Option<i128> {
    let value = signed_integer_literal(expression.unwrap_parens())?;
    let (min, max) = kind.integer_range()?;
    (min <= value && value <= max).then_some(value)
}
