use std::cell::RefCell;

use crate::checker::EnvResolve;
use crate::checker::TypeEnv;
use crate::checker::infer::InferCtx;
use crate::checker::scopes::Scopes;
use crate::model::store::Store;
use crate::types::comparability::{
    BuiltinBound, check_not_comparable, check_not_comparable_with_bounds, check_not_equatable,
    interface_bound_guarantees_equals, is_interface_or_unknown, type_has_usable_equals,
};
use syntax::ast::{Expression, Generic, Span, StructFields};
use syntax::program::{DefinitionBody, is_go_import};
use syntax::types::{CompoundKind, Type, substitute};

fn dedup_sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort_unstable();
    names.dedup();
    names
}

pub(crate) fn param_is_comparable(scopes: &Scopes, env: &TypeEnv, param_name: &str) -> bool {
    scopes.bounds_on_param(param_name).iter().any(|bound_ty| {
        bound_ty
            .resolve_in(env)
            .get_qualified_id()
            .and_then(BuiltinBound::from_qualified_id)
            .is_some_and(|declared| declared.satisfies(BuiltinBound::Comparable))
    })
}

pub(crate) fn param_is_equatable(
    scopes: &Scopes,
    env: &TypeEnv,
    store: &Store,
    param_name: &str,
) -> bool {
    if param_is_comparable(scopes, env, param_name) {
        return true;
    }
    scopes.bounds_on_param(param_name).iter().any(|bound_ty| {
        interface_bound_guarantees_equals(store, &bound_ty.resolve_in(env), param_name)
    })
}

impl InferCtx<'_> {
    fn comparable_bound_would_fix(&self, ty: &Type) -> Vec<String> {
        let mut missing = Vec::new();
        let remaining =
            check_not_comparable_with_bounds(&self.env, self.store, ty, &mut |parameter| {
                self.record_unbounded(parameter, &mut missing);
                true
            });
        if remaining.is_some() {
            return Vec::new();
        }
        dedup_sorted(missing)
    }

    fn equatable_bound_would_fix(&self, ty: &Type) -> Vec<String> {
        let missing = RefCell::new(Vec::new());
        let collect = |parameter: &str| {
            self.record_unbounded(parameter, &mut missing.borrow_mut());
            true
        };
        let remaining = check_not_equatable(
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
        if !self.parameter_satisfies_bound(parameter, BuiltinBound::Comparable) {
            missing.push(parameter.to_string());
        }
    }

    fn is_comparable_with_param_bounds(&self, ty: &Type) -> bool {
        let resolved = ty.resolve_in(&self.env);
        check_not_comparable_with_bounds(&self.env, self.store, &resolved, &mut |parameter| {
            self.parameter_satisfies_bound(parameter, BuiltinBound::Comparable)
        })
        .is_none()
    }

    pub(super) fn ensure_comparable(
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
        let Some(reason) = check_not_comparable(&self.env, store, &resolved) else {
            return true;
        };
        let bound_fix = self.comparable_bound_would_fix(&resolved);
        let equals_bound_fix = self.equatable_bound_would_fix(&resolved);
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
            |name: &str| self.parameter_satisfies_bound(name, BuiltinBound::Comparable);
        check_not_equatable(
            &self.env,
            self.store,
            ty,
            self.cursor.package_id(),
            &is_comparable,
            &is_comparable,
        )
    }

    /// Whether the `==` diagnostic may suggest `#[equality]` for this struct or enum.
    fn is_equality_derivable(&self, ty: &Type) -> bool {
        let resolved = self.store.peel_alias(ty);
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
            let field_resolved = self.store.peel_alias(&substituted);
            if field_resolved.get_qualified_id() == Some(name) {
                return true;
            }
            self.not_equatable_reason(&substituted).is_none()
        })
    }

    pub(super) fn gate_container_equals(&mut self, receiver_ty: &Type, span: Span) {
        let receiver = self.store.peel_alias(receiver_ty);
        if !receiver.is_slice() && !receiver.is_map() {
            return;
        }
        if let Some(reason) = self.not_equatable_reason(&receiver) {
            let bound_fix = self.equatable_bound_would_fix(&receiver);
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
        let resolved = self.peel_resolved(ty);
        match resolved.as_compound() {
            Some((CompoundKind::Slice, args)) => args.first().cloned(),
            Some((CompoundKind::Map, args)) => args.get(1).cloned(),
            _ => None,
        }
    }

    /// Gates `Slice.equals(a, b)` and its siblings, which parse as one identifier (not a dot access) so `infer_dot_access` never sees them.
    pub(super) fn check_native_equality_ufcs(&mut self, callee: &Expression, args: &[Expression]) {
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
        self.gate_container_equals(&receiver_ty, receiver.get_span());
    }
}
