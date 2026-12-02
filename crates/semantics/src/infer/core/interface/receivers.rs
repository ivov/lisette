use crate::infer::core::context::InferCtx;
use crate::task::EnvResolve;
use diagnostics::infer::InterfaceViolation;
use syntax::ast::Span;
use syntax::go_names;
use syntax::program::{DefinitionBody, interface_requirements, is_go_import, is_prelude_symbol};
use syntax::types::{Type, unqualified_name};

impl InferCtx<'_> {
    pub(super) fn is_builtin_receiver(&self, ty: &Type) -> bool {
        let resolved = self.conformance_receiver(ty);
        match resolved.strip_refs() {
            Type::Simple(_) | Type::Compound { .. } | Type::Array { .. } => true,
            Type::Nominal { id, .. } => {
                is_prelude_symbol(&id) && self.store.get_interface(id.as_str()).is_none()
            }
            _ => false,
        }
    }

    pub(super) fn check_pointer_receivers(
        &mut self,
        ty: &Type,
        interface_ty: &Type,
        span: &Span,
        parameter_hint: Option<diagnostics::infer::BoundParameterHint<'_>>,
    ) -> Result<(), Vec<InterfaceViolation>> {
        let store = self.store;
        let peeled = store.unaliased(ty).into_type();
        let value_is_ref = peeled.is_ref();
        if value_is_ref && peeled.is_writable() {
            return Ok(());
        }
        let interface_ty = store.unaliased(interface_ty).into_type();
        let Some(interface_qualified_id) = interface_ty.get_qualified_id() else {
            return Ok(());
        };
        let ptr_methods = self
            .reference_receiver_conformance(ty, &interface_ty)
            .into_iter()
            .filter(|(_, writes_through_receiver)| !value_is_ref || *writes_through_receiver)
            .collect::<Vec<_>>();

        if ptr_methods.is_empty() {
            return Ok(());
        }

        let type_name = ty
            .display_name()
            .map_or_else(|| ty.to_string(), |name| name.to_string());
        let diagnostic = if value_is_ref {
            let pointee = self.conformance_receiver(ty);
            let pointee_name = pointee
                .display_name()
                .map_or_else(|| pointee.to_string(), |name| name.to_string());
            let names = ptr_methods
                .into_iter()
                .map(|(impl_name, _)| impl_name)
                .collect::<Vec<_>>();
            diagnostics::infer::interface_needs_writable_receiver(
                unqualified_name(interface_qualified_id),
                &pointee_name,
                &names,
                *span,
            )
        } else {
            diagnostics::infer::pointer_receiver_interface_mismatch(
                unqualified_name(interface_qualified_id),
                &type_name,
                &ptr_methods,
                *span,
                parameter_hint,
            )
        };
        self.sink.push(diagnostic);
        Err(vec![])
    }

    /// The conformance methods of `interface_ty` on `ty` that take a reference
    /// receiver, each paired with whether that receiver is writable. Methods in
    /// the value method set are absent, because a value satisfies those.
    fn reference_receiver_conformance(
        &mut self,
        ty: &Type,
        interface_ty: &Type,
    ) -> Vec<(String, bool)> {
        let store = self.store;
        let receiver = ty.resolve_in(&self.env);
        if let Some(witness) = self
            .facts
            .conformances()
            .get(&receiver, interface_ty, |id| store.get_definition(id))
        {
            return witness
                .methods
                .iter()
                .filter_map(|method| {
                    if !method.pointer_receiver
                        || self.method_in_value_method_set(ty, &method.selected_name)
                    {
                        return None;
                    }
                    let receiver = &method
                        .signature
                        .unwrap_forall()
                        .get_function_params()?
                        .first()?
                        .ty;
                    Some((method.selected_name.to_string(), receiver.is_writable()))
                })
                .collect();
        }
        let methods = self.get_all_methods(store, ty);
        interface_requirements(interface_ty, |id| store.get_definition(id))
            .into_iter()
            .filter_map(|requirement| {
                let interface_is_public = store
                    .get_definition(&requirement.declaring_interface)
                    .is_some_and(|d| d.visibility.is_public());
                let (impl_name, method_ty) = go_names::conformance_method(
                    &methods,
                    requirement.declaring_interface.as_str(),
                    interface_is_public,
                    requirement.name.as_str(),
                    &|candidate| self.conformance_candidate(ty, candidate),
                )?;
                let func = match method_ty {
                    Type::Forall { body, .. } => body.as_ref(),
                    other => other,
                };
                let Type::Function(f) = func else {
                    return None;
                };
                let receiver = &f.params.first()?.ty;
                if !receiver.is_ref() || self.method_in_value_method_set(ty, impl_name) {
                    return None;
                }
                Some((impl_name.to_string(), receiver.is_writable()))
            })
            .collect()
    }

    /// A reference passed as `interface_ty` reaches a method that writes through
    /// the receiver, so the call can mutate the referent. The interface hides
    /// the receiver qualifier, so a caller cannot read this off the signature.
    pub(crate) fn interface_writes_through_receiver(
        &mut self,
        ty: &Type,
        interface_ty: &Type,
    ) -> bool {
        let store = self.store;
        if !store.is_reference(ty) {
            return false;
        }
        let interface_ty = store.unaliased(interface_ty).into_type();
        if interface_ty.get_qualified_id().is_none() {
            return false;
        }
        self.reference_receiver_conformance(ty, &interface_ty)
            .into_iter()
            .any(|(_, writes_through_receiver)| writes_through_receiver)
    }

    pub(super) fn adapter_capable_receiver(&self, ty: &Type) -> bool {
        let resolved = self.conformance_receiver(ty);
        let Some(id) = resolved.get_qualified_id() else {
            return false;
        };
        !is_go_import(id)
            && matches!(
                self.store
                    .get_definition(id)
                    .map(|definition| &definition.body),
                Some(DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. })
            )
    }
}
