use diagnostics::{Lint, LisetteDiagnostic, UnusedExpressionKind};
use syntax::ast::{Expression, SelectArm, Span, UnaryOperator};
use syntax::program::{CallOperation, NativeTypeKind};
use syntax::types::Unaliased;

use crate::model::facts::Selections;
use diagnostics::infer::MismatchedTailKind;

use super::callees::{callee_allowed_lints, get_call_return_type, is_channel_send};
use super::{CalleeLookup, TailContext, produces_no_value};

pub(super) enum DiscardMode<'a> {
    Tail(&'a TailContext<'a>),
    NonTail,
}

pub(super) fn check_discarded(
    expression: &Expression,
    mode: &DiscardMode<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    match expression.unwrap_parens() {
        Expression::Block { items, .. }
        | Expression::TryBlock { items, .. }
        | Expression::RecoverBlock { items, .. } => {
            if let Some(last) = items.last()
                && !produces_no_value(last)
            {
                check_discarded(last, mode, lookup, diagnostics);
            }
        }
        Expression::If {
            consequence,
            alternative,
            ..
        } => {
            check_discarded(consequence, mode, lookup, diagnostics);
            if let Some(alternative) = alternative {
                check_discarded(alternative, mode, lookup, diagnostics);
            }
        }
        Expression::IfLet {
            consequence,
            alternative,
            ..
        } => {
            check_discarded(consequence, mode, lookup, diagnostics);
            if let Some(alternative) = alternative.expression() {
                check_discarded(alternative, mode, lookup, diagnostics);
            }
        }
        Expression::Match { arms, .. } => {
            for arm in arms {
                check_discarded(&arm.expression, mode, lookup, diagnostics);
            }
        }
        Expression::Select { arms, .. } => {
            for arm in arms {
                match arm {
                    SelectArm::Receive { body, .. }
                    | SelectArm::Send { body, .. }
                    | SelectArm::WildCard { body, .. } => {
                        check_discarded(body, mode, lookup, diagnostics);
                    }
                    SelectArm::MatchReceive {
                        arms: match_arms, ..
                    } => {
                        for match_arm in match_arms {
                            check_discarded(&match_arm.expression, mode, lookup, diagnostics);
                        }
                    }
                }
            }
        }
        Expression::Loop { body, .. } => {
            check_loop_break_values(body, mode, lookup, diagnostics);
        }
        Expression::Let { .. }
        | Expression::Const { .. }
        | Expression::Assignment { .. }
        | Expression::Return { .. }
        | Expression::Break { .. }
        | Expression::Continue { .. }
        | Expression::Defer { .. }
        | Expression::Task { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. }
        | Expression::For { .. } => {}
        unwrapped => match mode {
            DiscardMode::Tail(tail_ctx) => {
                check_discarded_tail(expression, tail_ctx, lookup, diagnostics)
            }
            DiscardMode::NonTail => check_unused_leaf(unwrapped, lookup, diagnostics),
        },
    }
}

fn check_loop_break_values(
    expression: &Expression,
    mode: &DiscardMode<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    match expression {
        Expression::Break {
            value: Some(value), ..
        } => {
            check_discarded(value, mode, lookup, diagnostics);
        }
        Expression::Loop { .. }
        | Expression::While { .. }
        | Expression::WhileLet { .. }
        | Expression::For { .. }
        | Expression::Function { .. }
        | Expression::Lambda { .. }
        | Expression::Task { .. }
        | Expression::Defer { .. } => {}
        _ => {
            expression.for_each_child(|child| {
                check_loop_break_values(child, mode, lookup, diagnostics);
            });
        }
    }
}

fn check_unused_leaf(
    leaf: &Expression,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let span = leaf.get_span();
    if let Expression::Lambda { params, .. } = leaf {
        let kind = if params.is_empty() {
            UnusedExpressionKind::ParameterlessLambda
        } else {
            UnusedExpressionKind::Lambda
        };
        diagnostics.push(diagnostics::lint::unused_expression(&span, kind));
        return;
    }
    let is_literal = is_literal_or_negated_literal(leaf);
    let ty = lookup.store.unaliased(&leaf.get_type());
    let mut allowed_lints = callee_allowed_lints(leaf, lookup.package_id, lookup.store);
    if is_channel_send(leaf, lookup.store) {
        allowed_lints.push(Lint::unused_value.name().to_string());
    }
    if let Some(kind) = variable_slice_growth_kind(leaf, lookup.selections) {
        if !allowed_lints.iter().any(|s| s == Lint::unused_value.name()) {
            diagnostics.push(diagnostics::lint::unused_expression(&span, kind));
        }
        return;
    }
    check_unused_value(span, &ty, is_literal, &allowed_lints, diagnostics);
}

fn variable_slice_growth_kind(
    expression: &Expression,
    selections: &Selections,
) -> Option<UnusedExpressionKind> {
    let Expression::Call {
        expression: callee, ..
    } = expression
    else {
        return None;
    };
    if !matches!(
        selections.call_operation(expression),
        Some(CallOperation::Native {
            kind: NativeTypeKind::Slice,
            ..
        })
    ) {
        return None;
    }
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.as_ref()
    else {
        return None;
    };
    let kind = match member.as_str() {
        "append" => UnusedExpressionKind::SliceGrow,
        "reserve" => UnusedExpressionKind::SliceReserve,
        _ => return None,
    };
    receiver.get_var_name().map(|_| kind)
}

fn check_discarded_tail(
    item: &Expression,
    expected: &TailContext<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let unwrapped = item.unwrap_parens();
    let reported_ty = get_call_return_type(unwrapped).unwrap_or_else(|| unwrapped.get_type());
    let unaliased = lookup.store.unaliased(&reported_ty);
    let unaliased_ty = unaliased.ty();

    let kind = if unaliased.is_result() {
        MismatchedTailKind::Result
    } else if unaliased.is_option() {
        MismatchedTailKind::Option
    } else if unaliased.is_partial() {
        MismatchedTailKind::Partial
    } else if unaliased.is_unit()
        || unaliased_ty.is_ignored()
        || unaliased_ty.is_never()
        || unaliased_ty.is_variable()
        || unaliased_ty.is_error()
    {
        return;
    } else {
        MismatchedTailKind::Value
    };

    let allowed_lints = callee_allowed_lints(unwrapped, lookup.package_id, lookup.store);
    let alias = kind.allow_alias();
    if allowed_lints.iter().any(|s| s == alias.name()) {
        return;
    }

    diagnostics.push(diagnostics::infer::mismatched_tail_value(
        &item.get_span(),
        &reported_ty.to_string(),
        &expected.expected_span,
        &expected.expected_ty.to_string(),
    ));
}

fn check_unused_value(
    span: Span,
    ty: &Unaliased,
    is_literal: bool,
    allowed_lints: &[String],
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let kind = if is_literal {
        Some(UnusedExpressionKind::Literal)
    } else if ty.is_result() {
        Some(UnusedExpressionKind::Result)
    } else if ty.is_option() {
        Some(UnusedExpressionKind::Option)
    } else if ty.is_partial() {
        Some(UnusedExpressionKind::Partial)
    } else if !ty.is_unit()
        && !ty.ty().is_variable()
        && !ty.ty().is_placeholder()
        && !ty.ty().is_never()
        && !ty.ty().is_error()
    {
        Some(UnusedExpressionKind::Value)
    } else {
        None
    };

    if let Some(kind) = kind
        && !allowed_lints.iter().any(|s| s == kind.lint().name())
    {
        diagnostics.push(diagnostics::lint::unused_expression(&span, kind));
    }
}

fn is_literal_or_negated_literal(expression: &Expression) -> bool {
    match expression {
        Expression::Literal { .. } => true,
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => matches!(expression.as_ref(), Expression::Literal { .. }),
        _ => false,
    }
}
