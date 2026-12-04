use std::cell::RefCell;

use crate::infer::core::context::InferCtx;
use crate::model::facts::obligations::EqualityUse;
use crate::task::EnvResolve;
use crate::types::comparability::{
    BuiltinBound, is_interface_or_unknown, not_comparable_reason, not_equatable_reason,
    type_has_usable_equals,
};
use syntax::ast::{Expression, ExpressionId, Generic, Span, StructFields};
use syntax::program::{CallOperation, DefinitionBody, NativeTypeKind, is_go_import};
use syntax::types::{CompoundKind, Type, substitute};

fn dedup_sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort_unstable();
    names.dedup();
    names
}

impl InferCtx<'_> {
    pub(super) fn record_native_equality(
        &mut self,
        callee: &Expression,
        operation: &CallOperation,
        args: &[Expression],
    ) {
        let CallOperation::Native { kind, method } = operation else {
            return;
        };
        let collection = match (method.as_str(), kind) {
            ("equals" | "contains", NativeTypeKind::Slice) => CompoundKind::Slice,
            ("equals", NativeTypeKind::Map) => CompoundKind::Map,
            _ => return,
        };
        let callee = callee.unwrap_parens();
        let receiver = match callee {
            Expression::DotAccess { expression, .. } => Some(expression.as_ref()),
            _ => args.first(),
        };
        if let Some(receiver) = receiver {
            self.facts.add_equality_obligation(
                callee.id(),
                receiver.get_type(),
                EqualityUse::Collection(collection),
            );
        }
    }

    pub(super) fn record_assert_equality(&mut self, id: ExpressionId, operand: &Expression) {
        if let Expression::Call {
            expression: callee,
            args,
            ..
        } = operand.unwrap_parens()
            && let Expression::DotAccess {
                expression: receiver,
                member,
                ..
            } = callee.unwrap_parens()
            && member == "equals"
            && args.len() == 1
        {
            self.facts
                .add_equality_obligation(id, receiver.get_type(), EqualityUse::Assertion);
        }
    }

    fn parameters_missing_comparable_bound(&self, ty: &Type) -> Vec<String> {
        let mut missing = Vec::new();
        let remaining = not_comparable_reason(&self.env, self.store, ty, &mut |parameter| {
            self.record_unbounded(parameter, &mut missing);
            true
        });
        if remaining.is_some() {
            return Vec::new();
        }
        dedup_sorted(missing)
    }

    fn params_missing_comparable_bound_for_equals(&self, ty: &Type) -> Vec<String> {
        let missing = RefCell::new(Vec::new());
        let collect = |parameter: &str| {
            self.record_unbounded(parameter, &mut missing.borrow_mut());
            true
        };
        let remaining = not_equatable_reason(
            &self.env,
            self.store,
            ty,
            self.cursor.package_id(),
            &collect,
            &collect,
        );

        if remaining.is_some() {
            return Vec::new();
        }
        dedup_sorted(missing.into_inner())
    }

    fn record_unbounded(&self, parameter: &str, missing: &mut Vec<String>) {
        if !self.type_param_satisfies_bound(parameter, BuiltinBound::Comparable) {
            missing.push(parameter.to_string());
        }
    }

    fn is_comparable_with_param_bounds(&self, ty: &Type) -> bool {
        let resolved = ty.resolve_in(&self.env);
        not_comparable_reason(&self.env, self.store, &resolved, &mut |parameter| {
            self.type_param_satisfies_bound(parameter, BuiltinBound::Comparable)
        })
        .is_none()
    }

    pub(super) fn check_comparable(
        &mut self,
        ty: &Type,
        span: &Span,
        operands_match: bool,
    ) -> bool {
        let store = self.store;
        let resolved = ty.resolve_in(&self.env);
        if resolved.is_error() {
            return true;
        }
        if self.is_comparable_with_param_bounds(&resolved) {
            return true;
        }
        let Some(reason) = not_comparable_reason(&self.env, store, &resolved, &mut |_| false)
        else {
            return true;
        };
        let bound_fix = self.parameters_missing_comparable_bound(&resolved);
        let equals_bound_fix = self.params_missing_comparable_bound_for_equals(&resolved);
        if is_interface_or_unknown(store, &resolved) {
            self.sink.push(diagnostics::infer::not_comparable_interface(
                &resolved, *span,
            ));
        } else if operands_match && let Some(element) = self.container_equals_element(&resolved) {
            match self.not_equatable_reason(&element) {
                Some(_) if !equals_bound_fix.is_empty() => self.sink.push(
                    diagnostics::infer::param_needs_comparable_bound_then_equals(
                        &resolved,
                        &equals_bound_fix,
                        *span,
                    ),
                ),
                Some(element_reason) => self.sink.push(
                    diagnostics::infer::not_comparable_no_equals(&resolved, element_reason, *span),
                ),
                None => self
                    .sink
                    .push(diagnostics::infer::not_comparable_use_equals(
                        &resolved, reason, *span,
                    )),
            }
        } else if !bound_fix.is_empty() {
            self.sink
                .push(diagnostics::infer::param_needs_comparable_bound(
                    &resolved, &bound_fix, *span,
                ));
        } else if operands_match
            && type_has_usable_equals(store, &resolved, self.cursor.package_id())
        {
            self.sink
                .push(diagnostics::infer::not_comparable_value_use_equals(
                    &resolved, *span,
                ));
        } else if operands_match && self.is_equality_derivable(&resolved) {
            self.sink
                .push(diagnostics::infer::not_comparable_derive_equality(
                    &resolved, *span,
                ));
        } else {
            self.sink
                .push(diagnostics::infer::not_comparable(&resolved, reason, *span));
        }
        false
    }

    fn not_equatable_reason(&self, ty: &Type) -> Option<&'static str> {
        let is_comparable =
            |name: &str| self.type_param_satisfies_bound(name, BuiltinBound::Comparable);
        not_equatable_reason(
            &self.env,
            self.store,
            ty,
            self.cursor.package_id(),
            &is_comparable,
            &is_comparable,
        )
    }

    fn is_equality_derivable(&self, ty: &Type) -> bool {
        let resolved = self.store.unaliased(ty).into_type();
        let Some(name) = resolved.get_qualified_id() else {
            return false;
        };
        if is_go_import(name) {
            return false;
        }
        let Some(definition) = self.store.get_definition(name) else {
            return false;
        };
        let type_args = resolved.get_type_params().unwrap_or_default();
        let (generics, field_types): (&[Generic], Vec<Type>) = match &definition.body {
            DefinitionBody::Struct {
                fields: StructFields::Tuple(_),
                ..
            } => return false,
            DefinitionBody::Struct {
                generics, fields, ..
            } => (generics, fields.iter().map(|f| f.ty.clone()).collect()),
            DefinitionBody::Enum {
                generics, variants, ..
            } => (
                generics,
                variants
                    .iter()
                    .flat_map(|v| v.fields.iter().map(|f| f.ty.clone()))
                    .collect(),
            ),
            _ => return false,
        };

        let sub_map = generics
            .iter()
            .map(|g| g.name.clone())
            .zip(type_args.iter().cloned())
            .collect();
        field_types.iter().all(|field_ty| {
            let substituted = substitute(&field_ty.resolve_in(&self.env), &sub_map);
            let field_resolved = self.store.unaliased(&substituted).into_type();
            if field_resolved.get_qualified_id() == Some(name) {
                return true;
            }
            self.not_equatable_reason(&substituted).is_none()
        })
    }

    pub(super) fn check_container_equatable(&mut self, receiver_ty: &Type, span: Span) {
        let unaliased = self.store.unaliased(receiver_ty);
        if !unaliased.is_slice() && !unaliased.is_map() {
            return;
        }
        let receiver = unaliased.into_type();
        if let Some(reason) = self.not_equatable_reason(&receiver) {
            let bound_fix = self.params_missing_comparable_bound_for_equals(&receiver);
            if bound_fix.is_empty() {
                self.sink
                    .push(diagnostics::infer::not_equatable(&receiver, reason, span));
            } else {
                self.sink
                    .push(diagnostics::infer::param_needs_comparable_bound_for_equals(
                        &receiver, &bound_fix, span,
                    ));
            }
        }
    }

    fn container_equals_element(&self, ty: &Type) -> Option<Type> {
        let resolved = self.unaliased_resolved(ty);
        match resolved.as_compound() {
            Some((CompoundKind::Slice, args)) => args.first().cloned(),
            Some((CompoundKind::Map, args)) => args.get(1).cloned(),
            _ => None,
        }
    }

    pub(super) fn check_native_equality_by_type_path(
        &mut self,
        callee: &Expression,
        args: &[Expression],
    ) {
        let Expression::Identifier { value, .. } = callee.unwrap_parens() else {
            return;
        };
        if !matches!(
            value.as_str(),
            "Slice.equals" | "Map.equals" | "Slice.contains"
        ) {
            return;
        }
        let Some(receiver) = args.first() else {
            return;
        };
        let receiver_ty = receiver.get_type().resolve_in(&self.env).strip_refs();
        self.check_container_equatable(&receiver_ty, receiver.get_span());
    }
}
