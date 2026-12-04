use crate::inspect::walk::FileVisitState;
use crate::model::store::Store;
use crate::types::relate::identical;
use syntax::ast::{Expression, Pattern, Span};
use syntax::types::Type;

use super::helpers::{
    enum_variant_binding, is_bare_identifier, is_none_pattern, unguarded_two_arm_match,
    unwrap_block, wraps_binding,
};

type Arm<'a> = (&'a Pattern, &'a Expression);

pub(crate) fn check(expression: &Expression, state: &FileVisitState) {
    let (is_verbose, span, keyword_len) =
        if let Some((subject, first, second, span)) = unguarded_two_arm_match(expression) {
            let first_arm = (&first.pattern, first.expression.as_ref());
            let second_arm = (&second.pattern, second.expression.as_ref());
            (
                is_verbose_propagation(subject, first_arm, second_arm, state.store),
                span,
                5,
            )
        } else if let Expression::IfLet {
            scrutinee,
            pattern,
            consequence,
            alternative,
            span,
            ..
        } = expression
        {
            let Some(alternative) = alternative.expression() else {
                return;
            };
            let wildcard = Pattern::WildCard {
                span: alternative.get_span(),
            };
            let first_arm = (pattern, consequence.as_ref());
            let second_arm = (&wildcard, alternative);
            (
                is_verbose_propagation(scrutinee, first_arm, second_arm, state.store),
                span,
                2,
            )
        } else {
            return;
        };

    if is_verbose {
        let keyword_span = Span::new(span.file_id, span.byte_offset, keyword_len);
        state
            .sink
            .push(diagnostics::lint::verbose_failure_propagation(
                &keyword_span,
            ));
    }
}

fn is_verbose_propagation(
    subject: &Expression,
    first_arm: Arm,
    second_arm: Arm,
    store: &Store,
) -> bool {
    let subject_ty = store.unaliased(&subject.get_type());
    if subject_ty.is_option() {
        is_verbose_option_propagation(first_arm, second_arm)
    } else if subject_ty.is_result() {
        is_verbose_result_propagation(subject_ty.ty(), first_arm, second_arm, store)
    } else {
        false
    }
}

fn is_verbose_option_propagation(arm_a: Arm, arm_b: Arm) -> bool {
    let try_pair = |some_arm: Arm, fail_arm: Arm| {
        let Some(name) = enum_variant_binding(some_arm.0, "Some") else {
            return false;
        };
        (matches!(fail_arm.0, Pattern::WildCard { .. }) || is_none_pattern(fail_arm.0))
            && is_bare_identifier(unwrap_block(some_arm.1), name)
            && matches!(unwrap_block(fail_arm.1), Expression::Return { expression, .. }
                if is_bare_identifier(expression, "None"))
    };

    try_pair(arm_a, arm_b) || try_pair(arm_b, arm_a)
}

fn is_verbose_result_propagation(subject_ty: &Type, arm_a: Arm, arm_b: Arm, store: &Store) -> bool {
    let try_pair = |ok_arm: Arm, err_arm: Arm| {
        let Some(ok_name) = enum_variant_binding(ok_arm.0, "Ok") else {
            return false;
        };
        let Some(err_name) = enum_variant_binding(err_arm.0, "Err") else {
            return false;
        };
        if !is_bare_identifier(unwrap_block(ok_arm.1), ok_name) {
            return false;
        }
        let Expression::Return { expression, .. } = unwrap_block(err_arm.1) else {
            return false;
        };
        let returned = expression.unwrap_parens();
        wraps_binding(returned, "Err", err_name)
            && err_types_match(subject_ty, &returned.get_type(), store)
    };

    try_pair(arm_a, arm_b) || try_pair(arm_b, arm_a)
}

fn err_types_match(subject_ty: &Type, returned_ty: &Type, store: &Store) -> bool {
    let returned_ty = store.unaliased(returned_ty);
    returned_ty.is_result()
        && identical(store, &subject_ty.err_type(), &returned_ty.ty().err_type())
}
