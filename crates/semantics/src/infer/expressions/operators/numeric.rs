use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::task::{EnvResolve, TypeEnv};
use crate::types::comparability::BuiltinBound;
use crate::types::relate;
use BinaryOperator::*;
use syntax::ast::{BinaryOperator, Span};
use syntax::program::OperandConversion;
use syntax::types::{SimpleKind, Type};

pub(super) fn is_integer_type(ty: &Type, env: &TypeEnv, store: &Store) -> bool {
    store
        .underlying_simple_kind(&ty.resolve_in(env))
        .is_some_and(|kind| kind.integer_range().is_some())
}

pub(super) fn is_integer_adaptation_target(ty: &Type, store: &Store) -> bool {
    store
        .literal_adaptation_target(ty)
        .and_then(|target| store.underlying_simple_kind(&target))
        .is_some_and(|kind| kind.integer_range().is_some())
}

fn operand_needs_conversion(operand: &Type, alias: &Type, store: &Store) -> bool {
    !relate::identical(store, operand, alias)
}

pub(super) fn is_nominal_defined_type(ty: &Type, store: &Store) -> bool {
    matches!(store.unaliased(ty).into_type(), Type::Nominal { id, .. } if store.is_nominal_defined_type(id.as_str()))
}

fn is_plain_numeric_primitive(ty: &Type, store: &Store) -> bool {
    ty.is_numeric() && !store.is_aliased_numeric_type(ty)
}

fn plain_primitive_of_backing(defined_ty: &Type, other: &Type, store: &Store) -> bool {
    match store.underlying_simple_kind(defined_ty) {
        Some(SimpleKind::String) => other.is_string(),
        Some(SimpleKind::Bool) => other.is_boolean(),
        _ => is_plain_numeric_primitive(other, store),
    }
}

impl InferCtx<'_> {
    /// Report a plain operand that is wider than the numeric alias it converts to, because the conversion would cut its value.
    pub(super) fn reject_narrowing_conversion(
        &mut self,
        conversion: OperandConversion,
        left: &Type,
        right: &Type,
        span: Span,
    ) -> bool {
        let (plain, alias) = match conversion {
            OperandConversion::Left => (left, right),
            OperandConversion::Right => (right, left),
        };
        let bits = |ty: &Type| {
            self.store
                .underlying_numeric_type(ty)
                .and_then(|numeric| numeric.as_simple())
                .and_then(SimpleKind::numeric_bits)
        };
        let (Some(plain_bits), Some(alias_bits)) = (bits(plain), bits(alias)) else {
            return false;
        };
        if plain_bits <= alias_bits {
            return false;
        }
        self.sink
            .push(diagnostics::infer::named_primitive_needs_cast(
                plain, alias, span,
            ));
        true
    }

    /// The plain operand of two resolved operands that `numerically_compatible` accepts, which converts to the numeric alias of the other.
    pub(super) fn plain_operand_conversion(
        &self,
        left: &Type,
        right: &Type,
    ) -> Option<OperandConversion> {
        if relate::identical(self.store, left, right) {
            return None;
        }
        if self.store.is_aliased_numeric_type(left) {
            operand_needs_conversion(right, left, self.store).then_some(OperandConversion::Right)
        } else {
            operand_needs_conversion(left, right, self.store).then_some(OperandConversion::Left)
        }
    }

    /// Whether resolved operands can share an aliased numeric type.
    pub(super) fn numerically_compatible(&self, left: &Type, right: &Type) -> bool {
        if relate::identical(self.store, left, right) {
            self.store.is_aliased_numeric_type(left)
        } else {
            self.store.is_numeric_compatible_with(left, right)
                && (self.store.is_aliased_numeric_type(left)
                    ^ self.store.is_aliased_numeric_type(right))
        }
    }

    /// Returns `true` if the type is numeric (or unresolved), `false` if an error was emitted.
    pub(super) fn ensure_numeric_for_binary(
        &mut self,
        operator: &BinaryOperator,
        ty: &Type,
        span: &Span,
    ) -> bool {
        let resolved_ty = self.env.resolve(ty);
        // Type variables (unresolved inference vars) are allowed, they'll be resolved later.
        // But type parameters (generic T without bounds) should be rejected:
        // Go requires `constraints.Ordered` for arithmetic on type params.
        if matches!(resolved_ty, Type::Var { .. } | Type::Error(_) | Type::Never) {
            return true;
        }
        if matches!(resolved_ty, Type::Parameter(_)) {
            self.sink
                .push(diagnostics::infer::not_orderable(&resolved_ty, *span));
            return false;
        }
        if !resolved_ty.is_numeric() {
            self.sink.push(diagnostics::infer::not_numeric_for_binary(
                operator,
                &resolved_ty,
                *span,
            ));
            return false;
        }
        true
    }

    pub(super) fn ensure_integer_for_binary(
        &mut self,
        operator: &BinaryOperator,
        ty: &Type,
        span: &Span,
    ) -> bool {
        let resolved_ty = self.env.resolve(ty);
        if matches!(resolved_ty, Type::Var { .. } | Type::Error(_) | Type::Never) {
            return true;
        }
        if !is_integer_type(&resolved_ty, &self.env, self.store) {
            self.sink.push(diagnostics::infer::not_integer_for_binary(
                operator,
                &resolved_ty,
                *span,
            ));
            return false;
        }
        true
    }

    pub(super) fn ensure_orderable(&mut self, ty: &Type, span: &Span) {
        let resolved_ty = ty.resolve_in(&self.env);

        if resolved_ty.is_error() {
            return;
        }

        if let Type::Parameter(name) = &resolved_ty {
            if !self.parameter_satisfies_bound(name, BuiltinBound::Ordered) {
                self.sink
                    .push(diagnostics::infer::param_needs_ordered_bound(name, *span));
            }
            return;
        }

        if !self.store.is_orderable(&resolved_ty) {
            self.sink
                .push(diagnostics::infer::not_orderable(&resolved_ty, *span));
        }
    }

    pub(super) fn report_named_type_boundary(
        &mut self,
        left: &Type,
        right: &Type,
        span: Span,
    ) -> bool {
        let store = self.store;
        if relate::identical(store, left, right) {
            return false;
        }
        let left_is_defined_type = is_nominal_defined_type(left, store);
        let right_is_defined_type = is_nominal_defined_type(right, store);

        if left_is_defined_type && right_is_defined_type {
            let underlying = store
                .underlying_simple_kind(left)
                .map(Type::Simple)
                .unwrap_or_else(|| left.clone());
            self.sink.push(diagnostics::infer::incompatible_named_types(
                &underlying,
                span,
            ));
            true
        } else if left_is_defined_type && plain_primitive_of_backing(left, right, store) {
            self.sink
                .push(diagnostics::infer::named_primitive_needs_cast(
                    right, left, span,
                ));
            true
        } else if right_is_defined_type && plain_primitive_of_backing(right, left, store) {
            self.sink
                .push(diagnostics::infer::named_primitive_needs_cast(
                    left, right, span,
                ));
            true
        } else {
            false
        }
    }

    pub(super) fn try_operation_with_numeric_alias(
        &mut self,
        operator: &BinaryOperator,
        left_ty: &Type,
        right_ty: &Type,
        span: &Span,
    ) -> Option<(Type, Option<OperandConversion>)> {
        let store = self.store;
        let left_underlying = store.underlying_numeric_type(left_ty);
        let right_underlying = store.underlying_numeric_type(right_ty);

        let (left_underlying, right_underlying) = match (left_underlying, right_underlying) {
            (Some(l), Some(r)) => (l, r),
            _ => return None,
        };

        let left_family = left_underlying.numeric_family()?;
        let right_family = right_underlying.numeric_family()?;

        if left_family != right_family {
            return None;
        }

        if matches!(
            operator,
            BitwiseAnd | BitwiseOr | BitwiseXor | BitwiseAndNot
        ) && !left_family.is_integer()
        {
            return None;
        }

        let left_is_aliased = store.is_aliased_numeric_type(left_ty);
        let right_is_aliased = store.is_aliased_numeric_type(right_ty);

        match (left_is_aliased, right_is_aliased) {
            (false, false) => None,

            (true, true) if relate::identical(store, left_ty, right_ty) => {
                Some((left_ty.clone(), None))
            }

            (true, true) => {
                self.sink.push(diagnostics::infer::incompatible_named_types(
                    &left_underlying,
                    *span,
                ));
                Some((left_ty.clone(), None))
            }

            (true, false) => {
                if is_nominal_defined_type(left_ty, store) {
                    self.sink
                        .push(diagnostics::infer::named_primitive_needs_cast(
                            right_ty, left_ty, *span,
                        ));
                }
                Some((
                    left_ty.clone(),
                    operand_needs_conversion(right_ty, left_ty, store)
                        .then_some(OperandConversion::Right),
                ))
            }
            (false, true) => {
                if is_nominal_defined_type(right_ty, store) {
                    self.sink
                        .push(diagnostics::infer::named_primitive_needs_cast(
                            left_ty, right_ty, *span,
                        ));
                } else if matches!(operator, Division | Remainder) {
                    self.sink.push(diagnostics::infer::invalid_division_order(
                        operator, left_ty, right_ty, *span,
                    ));
                    return None;
                }
                Some((
                    right_ty.clone(),
                    operand_needs_conversion(left_ty, right_ty, store)
                        .then_some(OperandConversion::Left),
                ))
            }
        }
    }
}
