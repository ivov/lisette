use crate::infer::core::context::InferCtx;
use crate::infer::core::interface::ConformanceTraversal;
use crate::types::promotion;
use diagnostics::infer::{InterfaceUse, InterfaceViolation};
use syntax::ast::Span;
use syntax::program::{
    CheckedMethod, ConformanceWitness, GoHint, GoReturnForm, InterfaceRequirement, go_return_form,
    interface_requirements, is_go_import, requirement_uses_tagged_counterpart,
};
use syntax::types::{Type, unqualified_name};

impl InferCtx<'_> {
    pub(super) fn check_go_method_forms(
        &mut self,
        witness: &ConformanceWitness,
        interface_use: InterfaceUse,
        span: &Span,
    ) -> Result<(), Vec<InterfaceViolation>> {
        let store = self.store;
        let Some(requirement) =
            interface_requirements(&witness.interface, |id| store.get_definition(id))
                .into_iter()
                .find(|requirement| {
                    self.go_method_form_differs(
                        requirement,
                        witness.method_for(requirement),
                        &witness.receiver,
                        interface_use,
                    )
                })
        else {
            return Ok(());
        };
        let receiver = self.conformance_receiver(&witness.receiver);
        self.push_unsupported_bound_argument(&receiver, &requirement, interface_use, span);
        Err(Vec::new())
    }

    fn go_method_form_differs(
        &self,
        requirement: &InterfaceRequirement,
        checked: &CheckedMethod,
        receiver: &Type,
        interface_use: InterfaceUse,
    ) -> bool {
        let store = self.store;
        let lookup = |id: &str| store.get_definition(id);
        let target_is_go = is_go_import(&requirement.declaring_interface);
        let tagged = requirement_uses_tagged_counterpart(requirement, lookup);
        match &checked.selected_requirement {
            Some(source) => requirement_uses_tagged_counterpart(source, lookup) != tagged,
            None if is_go_import(&checked.selected_owner) => tagged,
            None if target_is_go => {
                interface_use == InterfaceUse::Bound
                    && self.type_parameter_blocks_go_form(&checked.declared_signature, requirement)
            }
            None => !tagged && self.lisette_method_form_differs(requirement, checked, receiver),
        }
    }

    fn lisette_method_form_differs(
        &self,
        requirement: &InterfaceRequirement,
        checked: &CheckedMethod,
        receiver: &Type,
    ) -> bool {
        let store = self.store;
        let lookup = |id: &str| store.get_definition(id);
        let (Some(declared), Some(required)) = (
            checked
                .declared_signature
                .unwrap_forall()
                .get_function_ret(),
            requirement.ty.get_function_ret(),
        ) else {
            return false;
        };

        let provided = go_return_form(declared, lookup);
        let required = go_return_form(required, lookup);
        if required == GoReturnForm::NullableOption
            && requirement.method.go_hints.contains(&GoHint::CommaOk)
        {
            let adapter_converts_return =
                provided == GoReturnForm::NullableOption && self.adapter_capable_receiver(receiver);
            return provided != GoReturnForm::CommaOkOption && !adapter_converts_return;
        }
        provided != required
    }

    fn push_unsupported_bound_argument(
        &mut self,
        receiver: &Type,
        requirement: &InterfaceRequirement,
        interface_use: InterfaceUse,
        span: &Span,
    ) {
        let type_name = receiver
            .display_name()
            .map_or_else(|| receiver.to_string(), |name| name.to_string());
        self.sink
            .push(diagnostics::infer::unsupported_bound_argument(
                unqualified_name(&requirement.declaring_interface),
                &type_name,
                interface_use,
                *span,
            ));
    }

    fn type_parameter_blocks_go_form(
        &self,
        declared: &Type,
        requirement: &InterfaceRequirement,
    ) -> bool {
        let store = self.store;
        let (Some(declared), Some(go)) = (
            declared.unwrap_forall().as_function_type(),
            requirement.ty.as_function_type(),
        ) else {
            return false;
        };

        let is_parameter =
            |ty: &Type| matches!(store.unaliased(ty).into_type(), Type::Parameter(_));
        let go_return = store.unaliased(&go.return_type).into_type();
        let return_differs = is_parameter(&declared.return_type)
            && (go_return.is_result()
                || go_return.is_option()
                || go_return.is_partial()
                || go_return.is_tuple());
        return_differs
            || declared
                .params
                .iter()
                .skip(1)
                .zip(&go.params)
                .any(|(declared, go)| {
                    is_parameter(&declared.ty) && store.unaliased(&go.ty).into_type().is_option()
                })
    }

    pub(super) fn check_comma_ok_abi(
        &mut self,
        check: &ConformanceTraversal<'_>,
        interface_qualified_id: &str,
        method_name: &str,
        interface_comma_ok: bool,
        impl_method_name: &str,
    ) {
        let store = self.store;
        let resolved_ty = self.conformance_receiver(check.receiver);
        if resolved_ty.get_qualified_id().is_none() {
            return;
        }
        let promotion::SelectorResolution::Found(member) =
            promotion::resolve_selector(store, &resolved_ty, impl_method_name)
        else {
            return;
        };
        let promotion::MemberKind::Method(method) = member.kind else {
            return;
        };
        let selected_comma_ok = method.go_hints.contains(&GoHint::CommaOk);
        let adapter_converts_return =
            check.adapter_capable && interface_comma_ok && !selected_comma_ok;
        if interface_comma_ok != selected_comma_ok && !adapter_converts_return {
            self.sink.push(diagnostics::embed::comma_ok_abi_mismatch(
                unqualified_name(interface_qualified_id),
                method_name,
                check.span,
            ));
        }
    }
}
