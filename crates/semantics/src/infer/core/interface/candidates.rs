use crate::infer::core::context::InferCtx;
use crate::infer::core::interface::ConformanceSite;
use crate::infer::core::interface::signatures::SignatureMatch;
use crate::types::promotion;
use syntax::ast::Span;
use syntax::casing;
use syntax::go_names;
use syntax::go_names::ConformanceCandidate;
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};
use syntax::program::InterfaceRequirement;
use syntax::types::{Type, TypeKind, TypeScheme};

pub(super) enum SelectedMethod {
    Found(syntax::EcoString, TypeScheme),
    UfcsOnly,
    Missing,
}

pub(super) struct HiddenPrivateMethod {
    pub(super) private_to_package: Option<String>,
}

impl InferCtx<'_> {
    pub(super) fn conformance_candidate(
        &self,
        receiver: &Type,
        method: &str,
    ) -> ConformanceCandidate {
        let resolved = self.conformance_receiver(receiver);
        self.own_candidate(&resolved, method)
            .or_else(|| self.promoted_candidate(&resolved, method))
            .or_else(|| self.bound_candidate(&resolved, method))
            .unwrap_or(ConformanceCandidate::Unresolved)
    }

    fn own_candidate(&self, resolved: &Type, method: &str) -> Option<ConformanceCandidate> {
        let id = resolved.get_qualified_id()?;
        if self.store.get_interface(id).is_some() {
            self.store.get_method_for_type(resolved, method)?;
        } else {
            self.store.get_method(id, method)?;
        }
        Some(ConformanceCandidate::Resolved {
            depth: 0,
            owner: id.into(),
            shadowed: self.store.is_ufcs_method(id, method),
        })
    }

    fn promoted_candidate(&self, resolved: &Type, method: &str) -> Option<ConformanceCandidate> {
        let store = self.store;
        resolved.get_qualified_id()?;
        let promotion::SelectorResolution::Found(member) =
            promotion::resolve_selector(store, resolved, method)
        else {
            return None;
        };
        let promotion::MemberKind::Method(promoted) = &member.kind else {
            return None;
        };
        let selector = if promoted.visibility.is_public() {
            casing::snake_to_camel(method)
        } else {
            go_names::unexported_method_go_name(method)
        };
        let shadowed = promotion::field_selector_depth(store, resolved, &selector)
            .is_some_and(|field_depth| field_depth <= member.depth);
        Some(ConformanceCandidate::Resolved {
            depth: member.depth,
            owner: member.declaring_type.as_eco().clone(),
            shadowed,
        })
    }

    fn bound_candidate(&self, resolved: &Type, method: &str) -> Option<ConformanceCandidate> {
        let TypeKind::Parameter(name) = resolved.kind() else {
            return None;
        };
        self.method_of_type(self.store, resolved, method)?;
        Some(ConformanceCandidate::Resolved {
            depth: 0,
            owner: self.qualify_name(name).as_eco().clone(),
            shadowed: false,
        })
    }

    pub(super) fn select_impl_method(
        &self,
        site: &ConformanceSite<'_>,
        method_name: &str,
    ) -> SelectedMethod {
        let selected = go_names::conformance_method(
            site.receiver_methods,
            site.interface_qualified_id,
            site.interface_is_public,
            method_name,
            &|name| self.conformance_candidate(site.ty, name),
        );

        let ufcs_probe = match &selected {
            Some((name, _)) => name.as_str(),
            None => method_name,
        };
        if site
            .receiver_id
            .is_some_and(|id| self.store.is_ufcs_method(id, ufcs_probe))
        {
            return SelectedMethod::UfcsOnly;
        }
        match selected {
            Some((name, method)) => SelectedMethod::Found(name.clone(), method.clone()),
            None => SelectedMethod::Missing,
        }
    }

    pub(super) fn private_method_hint(
        &mut self,
        site: &ConformanceSite<'_>,
        method_name: &str,
        method_ty: &Type,
    ) -> Option<String> {
        let (impl_name, impl_method) = go_names::conformance_method_if_public(
            site.receiver_methods,
            site.interface_qualified_id,
            site.interface_is_public,
            method_name,
            &|name| self.conformance_candidate(site.ty, name),
        )?;

        let impl_name = impl_name.to_string();
        let impl_method = impl_method.clone();
        let signature = self.check_method_signature(site, method_name, method_ty, &impl_method);
        matches!(signature, SignatureMatch::Matched).then_some(impl_name)
    }

    pub(super) fn private_method_hidden_from_conversion(
        &self,
        owner: &str,
        method_name: &str,
        interface_id: &str,
        span: &Span,
    ) -> Option<HiddenPrivateMethod> {
        let store = self.store;
        let method_package = store.package_for_qualified_name(owner)?;
        if is_go_import(method_package) || method_package == PRELUDE_PACKAGE_ID {
            return None;
        }
        if store.package_for_qualified_name(interface_id) == Some(method_package) {
            return None;
        }
        let conversion_package = store
            .get_file(span.file_id)
            .map_or_else(|| self.cursor.package_id(), |file| file.package_id.as_str());
        if conversion_package != method_package {
            return Some(HiddenPrivateMethod {
                private_to_package: Some(method_package.to_string()),
            });
        }
        (!store.go_method_policy().exports_method(method_name)).then_some(HiddenPrivateMethod {
            private_to_package: None,
        })
    }

    pub(super) fn link_implementing_method(
        &mut self,
        ty: &Type,
        impl_method_name: &str,
        requirement: &InterfaceRequirement,
    ) {
        let Some(interface_span) = requirement.method.name_span else {
            return;
        };
        let ConformanceCandidate::Resolved { owner, .. } =
            self.conformance_candidate(ty, impl_method_name)
        else {
            return;
        };
        if let Some(impl_span) = self
            .store
            .get_method(&owner, impl_method_name)
            .and_then(|method| method.name_span)
        {
            self.facts.link_methods(impl_span, interface_span);
        }
    }

    pub(super) fn mark_method_used_for_interface(
        &mut self,
        ty: &Type,
        impl_method_name: &str,
        matches_by_source_name: bool,
    ) {
        let store = self.store;
        if let TypeKind::Nominal { id, .. } = self.conformance_receiver(ty).into_kind()
            && let Some(package) = store.package_for_qualified_name(id.as_str())
            && let Some(type_name) = id.as_str().get(package.len() + 1..)
            && !type_name.contains('.')
        {
            let writer_package_id = self.cursor.package_id().to_string();
            self.facts.mark_method_used_for_interface(
                writer_package_id,
                package.to_string(),
                impl_method_name.to_string(),
                type_name.to_string(),
                matches_by_source_name,
            );
        }
    }
}
