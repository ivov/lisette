use crate::infer::core::interface::violations::blocked_by_type_parameter_permission;
use rustc_hash::FxHashMap;

use crate::task::EnvResolve;
use crate::types::promotion;
use crate::types::sealing::is_seal_key;
use diagnostics::infer::{InterfaceMethodViolation, InterfaceUse, InterfaceViolation};
use syntax::ast::Span;
use syntax::program::{
    CheckedMethod, ConformanceWitness, GoHint, InterfaceRequirement, Methods,
    interface_requirements, is_go_import,
};
use syntax::types::{Symbol, Type, TypeList, unqualified_name};

use crate::infer::core::context::InferCtx;

mod candidates;
mod go_methods;
mod receivers;
mod signatures;
mod violations;

struct ConformanceTraversal<'a> {
    receiver: &'a Type,
    span: Span,
    adapter_capable: bool,
    violations: Vec<InterfaceViolation>,
    reported_violations: usize,
    methods: Vec<CheckedMethod>,
}

impl ConformanceTraversal<'_> {
    fn push_violation(
        &mut self,
        interface: &Symbol,
        parent_of: Option<&Symbol>,
        method: InterfaceMethodViolation,
    ) {
        let interface_name = unqualified_name(interface);
        let parent_of = parent_of.map(|interface| unqualified_name(interface.as_str()));
        if let Some(group) = self.violations.iter_mut().find(|group| {
            group.interface_name == interface_name && group.parent_of.as_deref() == parent_of
        }) {
            group.methods.push(method);
            return;
        }
        self.violations.push(InterfaceViolation {
            interface_name: interface_name.to_string(),
            parent_of: parent_of.map(String::from),
            methods: vec![method],
        });
    }
}

struct ConformanceSite<'a> {
    ty: &'a Type,
    receiver_methods: &'a Methods,
    interface_qualified_id: &'a str,
    interface_is_public: bool,
    receiver_id: Option<&'a str>,
}

impl InferCtx<'_> {
    fn conformance_receiver(&self, ty: &Type) -> Type {
        promotion::selector_receiver(&ty.resolve_in(&self.env), |id| {
            self.store.get_definition(id)
        })
    }

    fn method_in_value_method_set(&self, receiver: &Type, method: &str) -> bool {
        let store = self.store;
        let resolved = self.conformance_receiver(receiver);
        let Some(id) = resolved.get_qualified_id() else {
            return false;
        };
        let owner = if store.get_method(id, method).is_some() {
            id.to_string()
        } else {
            match promotion::resolve_selector(store, &resolved, method) {
                promotion::SelectorResolution::Found(member) => member.declaring_type.to_string(),
                _ => return false,
            }
        };

        if !is_go_import(&owner) {
            return false;
        }
        store
            .get_method(&owner, method)
            .is_some_and(|method| method.go_hints.contains(&GoHint::ValueMethodSet))
    }

    pub(crate) fn check_concrete_bound(&mut self, ty: &Type, bound: &Type, span: &Span) {
        self.check_concrete_bound_with_hint(ty, bound, span, None);
    }

    pub(super) fn check_concrete_bound_with_hint(
        &mut self,
        ty: &Type,
        bound: &Type,
        span: &Span,
        parameter_hint: Option<diagnostics::infer::BoundParameterHint<'_>>,
    ) {
        let bound = self.store.unaliased(bound).into_type();
        if !self.store.is_interface(&bound) {
            return;
        }
        let store = self.store;
        let resolved = self.unaliased_resolved(ty);
        if resolved.contains_error() || bound.contains_error() {
            return;
        }
        let methods = if store.points_to_ref(&resolved) {
            Methods::default()
        } else {
            self.get_all_methods(store, &resolved)
        };
        if let Ok(Some(witness)) =
            self.check_interface_methods_with(&resolved, &bound, span, &methods)
            && self
                .check_pointer_receivers(&resolved, &bound, span, parameter_hint)
                .is_ok()
        {
            let _ = self.check_go_method_forms(&witness, InterfaceUse::Bound, span);
        }
    }

    fn check_interface_methods(
        &mut self,
        ty: &Type,
        interface_ty: &Type,
        span: &Span,
    ) -> Result<Option<ConformanceWitness>, Vec<InterfaceViolation>> {
        let store = self.store;
        let methods = self.get_all_methods(store, ty);
        self.check_interface_methods_with(ty, interface_ty, span, &methods)
    }

    pub(crate) fn check_conformance(
        &mut self,
        ty: &Type,
        interface_ty: &Type,
        span: &Span,
    ) -> Result<(), Vec<InterfaceViolation>> {
        let witness = self.check_interface_methods(ty, interface_ty, span)?;
        self.check_pointer_receivers(ty, interface_ty, span, None)?;
        match witness {
            Some(witness) => self.check_go_method_forms(&witness, InterfaceUse::Value, span),
            None => Ok(()),
        }
    }

    fn check_interface_methods_with(
        &mut self,
        ty: &Type,
        interface_ty: &Type,
        span: &Span,
        methods: &Methods,
    ) -> Result<Option<ConformanceWitness>, Vec<InterfaceViolation>> {
        let interface_ty = self.store.unaliased(interface_ty).into_type();
        let Type::Nominal {
            id: interface_qualified_id,
            ..
        } = &interface_ty
        else {
            return Err(vec![]);
        };
        let requirements =
            interface_requirements(&interface_ty, |id| self.store.get_definition(id));
        if self.has_conflicting_requirements(&requirements) {
            self.facts.reject_value_at(*span);
            return Err(vec![]);
        }
        let requires_methods = !requirements.is_empty();
        let resolved = ty.resolve_in(&self.env);
        let core = self.store.receiver_shape(&resolved);
        let behind_ref = self.store.is_reference(&resolved);
        if behind_ref && self.store.is_interface(&core) && requires_methods {
            self.sink
                .push(diagnostics::infer::ref_to_interface_does_not_implement(
                    unqualified_name(interface_qualified_id),
                    &resolved,
                    *span,
                ));
            return Err(vec![]);
        }

        let owner = |ty: &Type| match ty {
            Type::Nominal { id, .. } => Type::Nominal {
                id: id.clone(),
                params: TypeList::new(),
                writable: false,
            },
            other => other.clone(),
        };

        let pair = (owner(&resolved), owner(&interface_ty));

        let Some((violations, reported_violations, checked_methods)) = self
            .with_satisfaction_cycle_guard(pair, |this| {
                let adapter_capable = this.adapter_capable_receiver(ty);
                let mut check = ConformanceTraversal {
                    receiver: ty,
                    span: *span,
                    adapter_capable,
                    violations: Vec::new(),
                    reported_violations: 0,
                    methods: Vec::new(),
                };

                this.check_interface_requirements(&mut check, &requirements, methods);
                (check.violations, check.reported_violations, check.methods)
            })
        else {
            return Ok(None);
        };

        let builtin_receiver = self.is_builtin_receiver(ty);

        if violations.is_empty() && !(builtin_receiver && requires_methods) {
            if checked_methods.len() == requirements.len() {
                let witness = ConformanceWitness {
                    receiver: ty.resolve_in(&self.env),
                    interface: interface_ty.clone(),
                    methods: checked_methods,
                };
                self.facts.add_selected_witnesses([witness.clone()]);
                if !matches!(self.conformance_receiver(ty), Type::Parameter(_)) {
                    let store = self.store;
                    self.facts
                        .add_conformance(witness.clone(), |id| store.get_definition(id));
                }
                return Ok(Some(witness));
            }
            return Ok(None);
        }

        let violation_count: usize = violations.iter().map(|v| v.methods.len()).sum();
        if violation_count > 0 && violation_count == reported_violations {
            return Err(violations);
        }

        self.report_interface_not_implemented(
            ty,
            interface_qualified_id,
            &violations,
            builtin_receiver,
            span,
        );
        Err(violations)
    }

    fn report_interface_not_implemented(
        &mut self,
        ty: &Type,
        interface_qualified_id: &Symbol,
        violations: &[InterfaceViolation],
        builtin_receiver: bool,
        span: &Span,
    ) {
        let resolved = ty.resolve_in(&self.env);
        if let Some(sealed) = violations.iter().find(|v| {
            v.methods
                .iter()
                .filter_map(|method| match method {
                    InterfaceMethodViolation::Missing(method) => Some(method),
                    InterfaceMethodViolation::Incompatible { .. } => None,
                })
                .any(|method| is_seal_key(&method.name))
        }) {
            let type_name = resolved
                .display_name()
                .map_or_else(|| resolved.to_string(), |name| name.to_string());
            self.sink
                .push(diagnostics::infer::sealed_interface_not_satisfiable(
                    &sealed.interface_name,
                    &type_name,
                    resolved.get_qualified_id().is_some_and(is_go_import),
                    *span,
                ));
            return;
        }
        let wrapper = if resolved.is_result() {
            Some(diagnostics::infer::WrapperKind::Result)
        } else if resolved.is_option() {
            Some(diagnostics::infer::WrapperKind::Option)
        } else if resolved.is_partial() {
            Some(diagnostics::infer::WrapperKind::Partial)
        } else {
            None
        };

        let type_name = resolved
            .display_name()
            .map_or_else(|| resolved.to_string(), |name| name.to_string());
        let diagnostic = if let Some(wrapper) = wrapper {
            diagnostics::infer::wrapper_does_not_implement_interface(
                unqualified_name(interface_qualified_id),
                wrapper,
                &resolved,
                *span,
            )
        } else if resolved.is_unknown() {
            diagnostics::infer::unknown_cannot_implement_interface(
                unqualified_name(interface_qualified_id),
                *span,
            )
        } else if builtin_receiver {
            diagnostics::infer::builtin_type_cannot_implement_interface(
                unqualified_name(interface_qualified_id),
                &type_name,
                *span,
            )
        } else if blocked_by_type_parameter_permission(violations) {
            diagnostics::infer::unsupported_generic_go_interface(
                unqualified_name(interface_qualified_id),
                &type_name,
                *span,
            )
        } else {
            let foreign_package = resolved
                .get_qualified_id()
                .filter(|id| is_go_import(id))
                .and_then(|id| id.rsplit_once('.').map(|(package, _)| package));
            diagnostics::infer::interface_not_implemented(
                unqualified_name(interface_qualified_id),
                &type_name,
                violations,
                foreign_package,
                *span,
            )
        };

        self.sink.push(diagnostic);
    }

    fn has_conflicting_requirements(&self, requirements: &[InterfaceRequirement]) -> bool {
        requirements.iter().enumerate().any(|(i, requirement)| {
            requirements[..i]
                .iter()
                .filter(|earlier| earlier.name == requirement.name)
                .any(|earlier| {
                    self.store
                        .normalized_annotation_type(&earlier.ty, &mut FxHashMap::default())
                        != self
                            .store
                            .normalized_annotation_type(&requirement.ty, &mut FxHashMap::default())
                })
        })
    }

    fn with_satisfaction_cycle_guard<T>(
        &mut self,
        pair: (Type, Type),
        check: impl FnOnce(&mut Self) -> T,
    ) -> Option<T> {
        if !self.satisfactions_in_progress.insert(pair.clone()) {
            return None;
        }
        let result = check(self);
        let removed = self.satisfactions_in_progress.remove(&pair);
        debug_assert!(removed, "satisfaction check must remove its own guard");
        Some(result)
    }
}
