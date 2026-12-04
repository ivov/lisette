use crate::task::EnvResolve;
use diagnostics::infer::InvalidCastKind;
use syntax::ast::{Expression, Span};
use syntax::types::{CompoundKind, SimpleKind, Type};

use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use syntax::ast::Literal;
use syntax::ast::UnaryOperator;

impl InferCtx<'_> {
    pub(crate) fn check_valid_cast(
        &mut self,
        raw_source_ty: &Type,
        raw_target_ty: &Type,
        span: Span,
    ) {
        let store = self.store;
        let raw_source_resolved = raw_source_ty.resolve_in(&self.env);
        let raw_target_resolved = raw_target_ty.resolve_in(&self.env);
        let source_is_function = store
            .resolve_to_function_type(&raw_source_resolved)
            .is_some();
        let target_is_function = store
            .resolve_to_function_type(&raw_target_resolved)
            .is_some();
        if source_is_function && target_is_function {
            self.unify(&raw_target_resolved, &raw_source_resolved, &span);
            return;
        }
        if !self.cast_keeps_writability(&raw_source_resolved, &raw_target_resolved) {
            self.sink.push(diagnostics::infer::cast_grants_permission(
                &raw_source_resolved.to_string(),
                &raw_target_resolved.to_string(),
                span,
            ));
            return;
        }
        let source_ty = raw_source_resolved.demoted();
        let target_ty = raw_target_resolved.demoted();

        if source_ty.contains_error() || target_ty.contains_error() {
            return;
        }

        let has_complex_underlying = |ty: &Type| {
            store
                .underlying_numeric_type(ty)
                .is_some_and(|underlying| store.unaliased(&underlying).is_complex())
        };
        if has_complex_underlying(&source_ty) || has_complex_underlying(&target_ty) {
            self.sink.push(diagnostics::infer::invalid_cast(
                raw_source_ty,
                raw_target_ty,
                InvalidCastKind::Complex,
                span,
            ));
            return;
        }

        if store.has_underlying_rune(&source_ty) && store.has_underlying_byte(&target_ty) {
            self.sink.push(diagnostics::infer::invalid_cast(
                raw_source_ty,
                raw_target_ty,
                InvalidCastKind::RuneToByte,
                span,
            ));
            return;
        }

        if store.has_underlying_numeric_type(&source_ty)
            && store.has_underlying_numeric_type(&target_ty)
        {
            return;
        }

        if is_uintptr_scalar_conversion(store, &source_ty, &target_ty) {
            return;
        }

        if store.unaliased(&source_ty) == store.unaliased(&target_ty) {
            return;
        }

        let source_is_string = store.unaliased(&source_ty).is_string();
        let target_is_string = store.unaliased(&target_ty).is_string();

        if store.has_underlying_rune(&source_ty) && target_is_string {
            return;
        }

        if (source_is_string && store.has_byte_or_rune_slice_underlying(&target_ty))
            || (target_is_string && store.has_byte_or_rune_slice_underlying(&source_ty))
        {
            return;
        }

        if is_byte_slice(store, &source_ty) && is_byte_slice(store, &target_ty) {
            return;
        }

        if store.unalias_deep(&store.peel_underlying(&source_ty))
            == store.unalias_deep(&store.peel_underlying(&target_ty))
        {
            return;
        }

        let peeled_target = store.unaliased(&target_ty).into_type();
        if let Type::Nominal { id, .. } = &peeled_target
            && store.get_interface(id).is_some()
        {
            let _ = self.check_conformance(&raw_source_resolved, &peeled_target, &span);
            return;
        }

        self.sink.push(diagnostics::infer::invalid_cast(
            raw_source_ty,
            raw_target_ty,
            if store.has_underlying_byte(&source_ty) && target_is_string {
                InvalidCastKind::ByteToString
            } else {
                InvalidCastKind::Other
            },
            span,
        ));
    }

    pub(crate) fn check_redundant_cast(
        &mut self,
        raw_source_ty: &Type,
        raw_target_ty: &Type,
        span: Span,
    ) -> bool {
        let source_ty = raw_source_ty.resolve_in(&self.env);

        if source_ty == raw_target_ty.resolve_in(&self.env) {
            self.sink
                .push(diagnostics::infer::redundant_cast(&source_ty, span));
            return true;
        }
        false
    }

    pub(crate) fn check_redundant_literal_cast(
        &mut self,
        expression: &Expression,
        target_ty: &Type,
        expected_ty: &Type,
        span: Span,
    ) {
        let target_resolved = target_ty.resolve_in(&self.env);
        let expected_resolved = expected_ty.resolve_in(&self.env);

        if expected_resolved.is_variable() {
            return;
        }

        if expected_resolved != target_resolved {
            return;
        }

        let inner_expression = unwrap_parens_and_negation(expression);

        match inner_expression {
            Expression::Literal {
                literal: Literal::Integer { .. },
                ..
            } if self.store.unaliased(&target_resolved).is_numeric()
                && !self.store.unaliased(&target_resolved).is_rune() =>
            {
                self.sink
                    .push(diagnostics::infer::redundant_cast(&target_resolved, span));
            }
            Expression::Literal {
                literal: Literal::Float { .. },
                ..
            } if self.store.unaliased(&target_resolved).is_float() => {
                self.sink
                    .push(diagnostics::infer::redundant_cast(&target_resolved, span));
            }
            _ => {}
        }
    }

    fn cast_keeps_writability(&self, source: &Type, target: &Type) -> bool {
        let source = self.store.peel_underlying(&source.resolve_in(&self.env));
        let target = self.store.peel_underlying(&target.resolve_in(&self.env));
        match (&source, &target) {
            (
                Type::Compound {
                    writable: source_writable,
                    args: source_args,
                    ..
                },
                Type::Compound {
                    writable: target_writable,
                    args: target_args,
                    ..
                },
            ) => {
                (*source_writable || !*target_writable)
                    && source_args
                        .iter()
                        .zip(target_args)
                        .all(|(s, t)| self.cast_keeps_writability(s, t))
            }
            (
                Type::Nominal {
                    writable: source_writable,
                    params: source_params,
                    ..
                },
                Type::Nominal {
                    writable: target_writable,
                    params: target_params,
                    ..
                },
            ) => {
                (*source_writable || !*target_writable)
                    && source_params
                        .iter()
                        .zip(target_params)
                        .all(|(s, t)| self.cast_keeps_writability(s, t))
            }
            (Type::Tuple(source_elements), Type::Tuple(target_elements)) => source_elements
                .iter()
                .zip(target_elements)
                .all(|(s, t)| self.cast_keeps_writability(s, t)),
            (
                Type::Array {
                    element: source_element,
                    ..
                },
                Type::Array {
                    element: target_element,
                    ..
                },
            ) => self.cast_keeps_writability(source_element, target_element),
            _ => true,
        }
    }
}

fn is_uintptr_scalar_conversion(store: &Store, source: &Type, target: &Type) -> bool {
    let castable = |ty: &Type| {
        store.has_underlying_numeric_type(ty)
            || store.underlying_simple_kind(ty) == Some(SimpleKind::Uintptr)
    };
    let either_uintptr = store.underlying_simple_kind(source) == Some(SimpleKind::Uintptr)
        || store.underlying_simple_kind(target) == Some(SimpleKind::Uintptr);
    either_uintptr && castable(source) && castable(target)
}

fn is_byte_slice(store: &Store, ty: &Type) -> bool {
    matches!(
        store.unaliased(ty).as_compound(),
        Some((CompoundKind::Slice, [element]))
            if matches!(store.unaliased(element).as_simple(), Some(SimpleKind::Byte | SimpleKind::Uint8))
    )
}

fn unwrap_parens_and_negation(expression: &Expression) -> &Expression {
    match expression {
        Expression::Paren { expression, .. } => unwrap_parens_and_negation(expression),
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => unwrap_parens_and_negation(expression),
        _ => expression,
    }
}
