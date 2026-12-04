mod callees;
mod discarded;

use diagnostics::LisetteDiagnostic;
use syntax::ast::{Annotation, Expression, MatchArm, SelectArm, Span};
use syntax::types::Type;

use crate::infer::core::position;
use crate::model::facts::Selections;
use crate::model::store::Store;

use discarded::{DiscardMode, check_discarded};

struct TailContext<'a> {
    expected_span: Span,
    expected_ty: &'a Type,
}

struct CalleeLookup<'a> {
    package_id: &'a str,
    store: &'a Store,
    selections: &'a Selections,
}

pub(crate) fn run(
    typed_ast: &[Expression],
    package_id: &str,
    store: &Store,
    selections: &Selections,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let lookup = CalleeLookup {
        package_id,
        store,
        selections,
    };
    for item in typed_ast {
        walk_expression(item, TailUse::Kept, &lookup, diagnostics);
    }
}

#[derive(Clone, Copy)]
enum TailUse<'a> {
    ImplicitReturn(&'a TailContext<'a>),
    Kept,
    Dropped,
    AlreadyChecked,
}

fn walk_expression(
    expression: &Expression,
    tail_use: TailUse<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    match expression {
        Expression::Block { items, ty, .. }
        | Expression::TryBlock { items, ty, .. }
        | Expression::RecoverBlock { items, ty, .. } => {
            walk_block_items(items, ty, tail_use, lookup, diagnostics);
            return;
        }
        Expression::Function { .. } => {
            walk_function(expression, lookup, diagnostics);
            return;
        }
        Expression::Lambda { .. } => {
            walk_lambda(expression, lookup, diagnostics);
            return;
        }
        Expression::For {
            iterable: pre_child,
            body,
            ..
        }
        | Expression::While {
            condition: pre_child,
            body,
            ..
        }
        | Expression::WhileLet {
            scrutinee: pre_child,
            body,
            ..
        } => {
            walk_expression(pre_child, TailUse::Kept, lookup, diagnostics);
            walk_loop_body(body, tail_use, lookup, diagnostics);
            return;
        }
        Expression::Loop { body, .. } => {
            walk_loop_body(body, tail_use, lookup, diagnostics);
            return;
        }
        Expression::Break { .. } => return,
        Expression::Defer {
            expression: wrapped,
            ..
        }
        | Expression::Task {
            expression: wrapped,
            ..
        } => {
            walk_discarded_expression(wrapped, lookup, diagnostics);
            return;
        }
        Expression::Paren {
            expression: inner, ..
        } => {
            walk_expression(inner, tail_use, lookup, diagnostics);
            return;
        }
        Expression::If {
            condition,
            consequence,
            alternative,
            ty,
            ..
        } => {
            walk_expression(condition, TailUse::Kept, lookup, diagnostics);
            let branch_use = branch_use(lookup.store, tail_use, ty);
            walk_expression(consequence, branch_use, lookup, diagnostics);
            if let Some(alternative) = alternative {
                walk_expression(alternative, branch_use, lookup, diagnostics);
            }
            return;
        }
        Expression::IfLet {
            scrutinee,
            consequence,
            alternative,
            ty,
            ..
        } => {
            walk_expression(scrutinee, TailUse::Kept, lookup, diagnostics);
            let branch_use = branch_use(lookup.store, tail_use, ty);
            walk_expression(consequence, branch_use, lookup, diagnostics);
            if let Some(alternative) = alternative.expression() {
                walk_expression(alternative, branch_use, lookup, diagnostics);
            }
            return;
        }
        Expression::Match { subject, arms, .. } => {
            walk_expression(subject, TailUse::Kept, lookup, diagnostics);
            walk_match_arms(arms, tail_use, lookup, diagnostics);
            return;
        }
        Expression::Select { .. } => {
            walk_select(expression, tail_use, lookup, diagnostics);
            return;
        }
        _ => {}
    }

    expression.for_each_child(|child| {
        walk_expression(child, TailUse::Kept, lookup, diagnostics);
    });
}

fn walk_function(
    expression: &Expression,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let Expression::Function {
        body,
        return_type,
        return_annotation,
        ..
    } = expression
    else {
        return;
    };
    let Some(body) = body.definition() else {
        return;
    };
    let ctx = tail_context_for_function(lookup.store, body, return_type, return_annotation);
    walk_expression(body, implicit_return_or_kept(&ctx), lookup, diagnostics);
}

fn walk_lambda(
    expression: &Expression,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let Expression::Lambda {
        body,
        ty,
        span,
        return_annotation,
        ..
    } = expression
    else {
        return;
    };
    let body_ty = body.get_type();
    let ctx = tail_context_for_lambda(lookup.store, ty, *span, return_annotation, &body_ty);

    let body_use = match &ctx {
        Some(ctx) if matches!(body.as_ref(), Expression::Block { .. }) => {
            TailUse::ImplicitReturn(ctx)
        }
        Some(ctx) => {
            check_discarded(body, &DiscardMode::Tail(ctx), lookup, diagnostics);
            TailUse::AlreadyChecked
        }
        None => TailUse::Kept,
    };

    walk_expression(body, body_use, lookup, diagnostics);
}

fn walk_select(
    expression: &Expression,
    tail_use: TailUse<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let Expression::Select { arms, .. } = expression else {
        return;
    };
    for arm in arms {
        match arm {
            SelectArm::Receive {
                receive_expression,
                body,
                ..
            }
            | SelectArm::Send {
                send_expression: receive_expression,
                body,
            } => {
                walk_expression(receive_expression, TailUse::Kept, lookup, diagnostics);
                walk_expression(body, tail_use, lookup, diagnostics);
            }
            SelectArm::MatchReceive {
                receive_expression,
                arms,
            } => {
                walk_expression(receive_expression, TailUse::Kept, lookup, diagnostics);
                walk_match_arms(arms, tail_use, lookup, diagnostics);
            }
            SelectArm::WildCard { body, .. } => {
                walk_expression(body, tail_use, lookup, diagnostics);
            }
        }
    }
}

fn walk_match_arms(
    arms: &[MatchArm],
    tail_use: TailUse<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    for arm in arms {
        if let Some(guard) = &arm.guard {
            walk_expression(guard, TailUse::Kept, lookup, diagnostics);
        }
        walk_expression(&arm.expression, tail_use, lookup, diagnostics);
    }
}

fn branch_use<'a>(store: &Store, tail_use: TailUse<'a>, conditional_ty: &Type) -> TailUse<'a> {
    match tail_use {
        TailUse::Kept if carries_no_value(store, conditional_ty) => TailUse::Dropped,
        other => other,
    }
}

fn implicit_return_or_kept<'a>(ctx: &'a Option<TailContext<'a>>) -> TailUse<'a> {
    match ctx {
        Some(ctx) => TailUse::ImplicitReturn(ctx),
        None => TailUse::Kept,
    }
}

fn carries_no_value(store: &Store, ty: &Type) -> bool {
    store.unaliased(ty).is_unit() || ty.is_ignored() || ty.is_never()
}

fn walk_loop_body(
    body: &Expression,
    loop_use: TailUse<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    walk_break_values(body, loop_use, lookup, diagnostics);

    match body {
        Expression::Block { items, .. }
        | Expression::TryBlock { items, .. }
        | Expression::RecoverBlock { items, .. } => {
            walk_discarded_items(items, lookup, diagnostics);
        }
        _ => walk_expression(body, TailUse::Kept, lookup, diagnostics),
    }
}

fn walk_break_values(
    expression: &Expression,
    loop_use: TailUse<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    match expression {
        Expression::Break {
            value: Some(value), ..
        } => {
            walk_expression(value, loop_use, lookup, diagnostics);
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
                walk_break_values(child, loop_use, lookup, diagnostics);
            });
        }
    }
}

fn walk_discarded_expression(
    expression: &Expression,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    match expression {
        Expression::Block { items, .. }
        | Expression::TryBlock { items, .. }
        | Expression::RecoverBlock { items, .. } => {
            walk_discarded_items(items, lookup, diagnostics);
        }
        _ => {
            check_discarded(expression, &DiscardMode::NonTail, lookup, diagnostics);
            walk_expression(expression, TailUse::AlreadyChecked, lookup, diagnostics);
        }
    }
}

fn walk_discarded_items(
    items: &[Expression],
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    for item in items {
        let walked = if produces_no_value(item) {
            false
        } else {
            check_discarded(item, &DiscardMode::NonTail, lookup, diagnostics);
            true
        };

        let item_use = if walked {
            TailUse::AlreadyChecked
        } else {
            TailUse::Kept
        };
        walk_expression(item, item_use, lookup, diagnostics);
    }
}

fn walk_block_items(
    items: &[Expression],
    block_ty: &Type,
    tail_use: TailUse<'_>,
    lookup: &CalleeLookup,
    diagnostics: &mut Vec<LisetteDiagnostic>,
) {
    let len = items.len();
    for (i, item) in items.iter().enumerate() {
        let walked = if produces_no_value(item) {
            false
        } else if i != len - 1 {
            check_discarded(item, &DiscardMode::NonTail, lookup, diagnostics);
            true
        } else {
            match tail_use {
                TailUse::ImplicitReturn(ctx) => {
                    check_discarded(item, &DiscardMode::Tail(ctx), lookup, diagnostics);
                    true
                }
                TailUse::Dropped => {
                    check_discarded(item, &DiscardMode::NonTail, lookup, diagnostics);
                    true
                }
                TailUse::Kept if carries_no_value(lookup.store, block_ty) => {
                    check_discarded(item, &DiscardMode::NonTail, lookup, diagnostics);
                    true
                }
                TailUse::Kept => false,
                TailUse::AlreadyChecked => true,
            }
        };

        let item_use = if walked {
            TailUse::AlreadyChecked
        } else {
            TailUse::Kept
        };
        walk_expression(item, item_use, lookup, diagnostics);
    }
}

fn produces_no_value(expression: &Expression) -> bool {
    position::is_statement_only(expression)
        || matches!(
            expression,
            Expression::While { .. }
                | Expression::WhileLet { .. }
                | Expression::For { .. }
                | Expression::Struct { .. }
                | Expression::Enum { .. }
                | Expression::TypeAlias { .. }
                | Expression::Interface { .. }
                | Expression::Function { .. }
                | Expression::ImplBlock { .. }
                | Expression::Const { .. }
                | Expression::VariableDeclaration { .. }
                | Expression::PackageImport { .. }
        )
}

fn tail_context_for_function<'a>(
    store: &Store,
    body: &Expression,
    return_type: &'a Type,
    return_annotation: &Annotation,
) -> Option<TailContext<'a>> {
    let is_implicit_return = matches!(return_annotation, Annotation::Unknown);
    let body_ty = body.get_type();
    let tail_is_discarded = is_implicit_return
        && (store.unaliased(return_type).is_unit() || body_ty.is_ignored() || body_ty.is_never());
    tail_is_discarded.then(|| TailContext {
        expected_span: return_anchor_span(body.get_span()),
        expected_ty: return_type,
    })
}

fn tail_context_for_lambda<'a>(
    store: &Store,
    ty: &'a Type,
    span: Span,
    return_annotation: &Annotation,
    body_ty: &'a Type,
) -> Option<TailContext<'a>> {
    let is_implicit_return = matches!(return_annotation, Annotation::Unknown);
    let lambda_returns_unit =
        matches!(ty, Type::Function(f) if store.unaliased(&f.return_type).is_unit());
    let tail_is_discarded =
        is_implicit_return && (lambda_returns_unit || carries_no_value(store, body_ty));
    let lambda_return_ty: &'a Type = match ty {
        Type::Function(f) => &f.return_type,
        _ => body_ty,
    };
    tail_is_discarded.then(|| TailContext {
        expected_span: return_anchor_span(span),
        expected_ty: lambda_return_ty,
    })
}

fn return_anchor_span(span: Span) -> Span {
    Span::new(span.file_id, span.byte_offset, 1)
}
