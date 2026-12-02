use crate::infer::core::context::InferCtx;
use crate::infer::core::interface::candidates::SelectedMethod;
use crate::infer::core::interface::signatures::{
    SignatureMatch, permission_gap_only_at_type_parameters,
};
use crate::infer::core::interface::{ConformanceSite, ConformanceTraversal};
use crate::types::promotion;
use crate::types::promotion::MethodSelection;
use diagnostics::infer::{InterfaceMethodViolation, InterfaceViolation, MissingMethod};
use std::slice;
use syntax::go_names;
use syntax::program::{
    CheckedMethod, DefinitionBody, GoHint, InterfaceRequirement, Methods, is_go_import,
    supplying_requirement,
};
use syntax::types::{Symbol, Type, method_receiver_substitution, substitute, unqualified_name};

pub(super) fn blocked_by_type_parameter_permission(violations: &[InterfaceViolation]) -> bool {
    let mut methods = violations
        .iter()
        .flat_map(|violation| &violation.methods)
        .peekable();
    methods.peek().is_some()
        && methods.all(|method| {
            matches!(
                method,
                InterfaceMethodViolation::Incompatible {
                    through_type_parameter: true,
                    ..
                }
            )
        })
}

impl InferCtx<'_> {
    pub(super) fn check_interface_requirements(
        &mut self,
        check: &mut ConformanceTraversal<'_>,
        requirements: &[InterfaceRequirement],
        receiver_methods: &Methods,
    ) {
        let store = self.store;
        let ty = check.receiver;
        let span = check.span;
        let resolved_receiver = self.conformance_receiver(ty);
        let receiver_id = match &resolved_receiver {
            Type::Nominal { id, .. } => Some(id.clone()),
            _ => None,
        };
        let receiver_generics: Vec<String> = receiver_id
            .as_ref()
            .and_then(|id| {
                let generics = match &store.get_definition(id)?.body {
                    DefinitionBody::Struct { generics, .. }
                    | DefinitionBody::Enum { generics, .. }
                    | DefinitionBody::TypeAlias { generics, .. } => generics,
                    _ => return None,
                };
                Some(generics.iter().map(|g| g.name.to_string()).collect())
            })
            .unwrap_or_default();

        for requirement in requirements {
            let interface_qualified_id = &requirement.declaring_interface;
            let method_name = &requirement.name;
            let method_ty = &requirement.ty;
            let interface_is_public = store
                .get_definition(interface_qualified_id)
                .is_some_and(|d| d.visibility.is_public());
            let site = ConformanceSite {
                ty,
                receiver_methods,
                interface_qualified_id,
                interface_is_public,
                receiver_id: receiver_id.as_ref().map(|id| id.as_str()),
            };
            let selected = self.select_impl_method(&site, method_name);
            let (impl_method_name, symbol_method) = match selected {
                SelectedMethod::Found(name, method) => (name, method),
                SelectedMethod::UfcsOnly => {
                    if !receiver_generics.is_empty() {
                        let type_name = resolved_receiver
                            .display_name()
                            .map_or_else(|| resolved_receiver.to_string(), |name| name.to_string());
                        self.sink.push(
                            diagnostics::infer::specialized_impl_cannot_satisfy_interface(
                                &type_name,
                                unqualified_name(interface_qualified_id),
                                method_name,
                                &receiver_generics,
                                span,
                            ),
                        );
                        check.reported_violations += 1;
                    }
                    check.push_violation(
                        interface_qualified_id,
                        requirement.parent_of.as_ref(),
                        InterfaceMethodViolation::Missing(MissingMethod {
                            name: method_name.to_string(),
                            signature: method_ty.clone(),
                            private_candidate: None,
                            private_to_package: None,
                        }),
                    );
                    continue;
                }
                SelectedMethod::Missing => {
                    let private_candidate = self.private_method_hint(&site, method_name, method_ty);
                    check.push_violation(
                        interface_qualified_id,
                        requirement.parent_of.as_ref(),
                        InterfaceMethodViolation::Missing(MissingMethod {
                            name: method_name.to_string(),
                            signature: method_ty.clone(),
                            private_candidate,
                            private_to_package: None,
                        }),
                    );
                    continue;
                }
            };

            let signature =
                self.check_method_signature(&site, method_name, method_ty, &symbol_method);

            match signature {
                SignatureMatch::Matched => {
                    self.check_comma_ok_abi(
                        check,
                        interface_qualified_id,
                        method_name,
                        requirement.method.go_hints.contains(&GoHint::CommaOk),
                        impl_method_name.as_str(),
                    );
                    let matches_by_source_name = go_names::interface_matches_by_source_name(
                        interface_qualified_id,
                        interface_is_public,
                    );
                    self.mark_method_used_for_interface(
                        ty,
                        impl_method_name.as_str(),
                        matches_by_source_name,
                    );
                    let selected =
                        promotion::resolve_selector(store, &resolved_receiver, &impl_method_name);
                    let promotion::SelectorResolution::Found(member) = selected else {
                        if let Type::Parameter(parameter) = &resolved_receiver
                            && let Some(MethodSelection {
                                bound: Some(bound),
                                method,
                                ..
                            }) =
                                self.method_of_type(store, &resolved_receiver, &impl_method_name)
                            && let Some(bound_id) = bound.get_qualified_id()
                        {
                            let bounds: Vec<Type> = self
                                .scopes
                                .bounds_on_param(parameter)
                                .iter()
                                .map(|bound| store.unaliased(bound).into_type())
                                .collect();
                            let selected_requirement = supplying_requirement(
                                &bounds,
                                &impl_method_name,
                                Some(requirement),
                                |id| store.get_definition(id),
                            );
                            check.methods.push(CheckedMethod {
                                required_interface: interface_qualified_id.clone(),
                                required_name: method_name.clone(),
                                selected_owner: Symbol::from_raw(bound_id),
                                selected_name: impl_method_name.clone(),
                                selected_requirement,
                                pointer_receiver: symbol_method
                                    .unwrap_forall()
                                    .get_function_params()
                                    .and_then(|parameters| parameters.first())
                                    .is_some_and(|receiver| receiver.ty.is_ref()),
                                signature: symbol_method.clone(),
                                declared_signature: symbol_method.clone(),
                                instantiated_declared_signature: symbol_method
                                    .unwrap_forall()
                                    .clone(),
                                is_exported: method.visibility.is_public(),
                            });
                        } else if !matches!(resolved_receiver, Type::Parameter(_)) {
                            check.push_violation(
                                interface_qualified_id,
                                requirement.parent_of.as_ref(),
                                InterfaceMethodViolation::Missing(MissingMethod {
                                    name: method_name.to_string(),
                                    signature: method_ty.clone(),
                                    private_candidate: None,
                                    private_to_package: None,
                                }),
                            );
                        }
                        continue;
                    };
                    let promotion::MemberKind::Method(selected_method) = &member.kind else {
                        continue;
                    };
                    let owner = member.declaring_type;
                    let is_exported = selected_method.visibility.is_public();
                    if !is_exported
                        && let Some(hidden) = self.private_method_hidden_from_conversion(
                            &owner,
                            &impl_method_name,
                            interface_qualified_id,
                            &span,
                        )
                    {
                        check.push_violation(
                            interface_qualified_id,
                            requirement.parent_of.as_ref(),
                            InterfaceMethodViolation::Missing(MissingMethod {
                                name: method_name.to_string(),
                                signature: method_ty.clone(),
                                private_candidate: Some(impl_method_name.to_string()),
                                private_to_package: hidden.private_to_package,
                            }),
                        );
                        continue;
                    }
                    let declaring_instance = *member.declaring_instance;
                    let declared_signature = store
                        .get_method(&owner, &impl_method_name)
                        .map(|method| method.ty.clone())
                        .unwrap_or_else(|| symbol_method.clone());
                    let substitutions = declared_signature
                        .unwrap_forall()
                        .get_function_params()
                        .and_then(|parameters| parameters.first())
                        .and_then(|receiver| {
                            method_receiver_substitution(&receiver.ty, &declaring_instance)
                        })
                        .unwrap_or_default();
                    let instantiated_declared_signature =
                        substitute(declared_signature.unwrap_forall(), &substitutions);
                    let selected_requirement = store
                        .is_interface(&declaring_instance)
                        .then(|| {
                            supplying_requirement(
                                slice::from_ref(&declaring_instance),
                                &impl_method_name,
                                Some(requirement),
                                |id| store.get_definition(id),
                            )
                        })
                        .flatten();
                    check.methods.push(CheckedMethod {
                        required_interface: interface_qualified_id.clone(),
                        required_name: method_name.clone(),
                        selected_owner: owner.clone(),
                        selected_name: impl_method_name.clone(),
                        selected_requirement,
                        pointer_receiver: symbol_method
                            .unwrap_forall()
                            .get_function_params()
                            .and_then(|parameters| parameters.first())
                            .is_some_and(|receiver| receiver.ty.is_ref()),
                        signature: symbol_method.clone(),
                        declared_signature,
                        instantiated_declared_signature,
                        is_exported,
                    });
                }
                SignatureMatch::ReceiverMismatch => {
                    check.push_violation(
                        interface_qualified_id,
                        requirement.parent_of.as_ref(),
                        InterfaceMethodViolation::Missing(MissingMethod {
                            name: method_name.to_string(),
                            signature: method_ty.clone(),
                            private_candidate: None,
                            private_to_package: None,
                        }),
                    );
                }
                SignatureMatch::Incompatible { expected, actual } => {
                    let impl_span = site
                        .receiver_methods
                        .get(impl_method_name.as_str())
                        .and_then(|method| method.name_span);
                    let through_type_parameter = is_go_import(interface_qualified_id)
                        && permission_gap_only_at_type_parameters(
                            &requirement.method.ty,
                            &expected,
                            &actual,
                        );
                    check.push_violation(
                        interface_qualified_id,
                        requirement.parent_of.as_ref(),
                        InterfaceMethodViolation::Incompatible {
                            name: method_name.to_string(),
                            expected,
                            actual,
                            impl_span,
                            through_type_parameter,
                        },
                    );
                }
            }
        }
    }
}
