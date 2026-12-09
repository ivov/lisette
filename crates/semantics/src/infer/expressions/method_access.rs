use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use diagnostics::infer;
use diagnostics::resolve;
use std::sync::Arc;

use crate::task::EnvResolve;
use syntax::ast::{BindingId, Expression, Span};
use syntax::package_id::PRELUDE_PACKAGE_ID;
use syntax::program::{
    CallOperation, Definition, DefinitionBody, InterfaceRequirement, interface_requirements,
    method_lookup_key,
};
use syntax::resolution::{DotAccessResolution, MethodName, ReceiverCoercion};
use syntax::types::{
    FunctionParameter, SubstitutionMap, Symbol, Type, TypeKind, TypeScheme, parameter_grants_write,
    substitute, unqualified_name,
};

use crate::infer::core::context::InferCtx;
use crate::task::internal_error::report_internal_error;
use crate::types::promotion::{self, MethodSelection, SelectorResolution};

use crate::infer::expressions::dot_access::DotAccess;

impl InferCtx<'_> {
    pub(super) fn as_instance_method(&mut self, arguments: &DotAccess) -> Option<Expression> {
        let store = self.store;

        let (selected, is_exported, resolved_definition) = if arguments.deref_ty.is_array() {
            let selected =
                self.method_of_type(store, &arguments.deref_ty, arguments.member_name)?;
            let resolved_definition =
                self.resolve_instance_method_name(&arguments.deref_ty, arguments.member_name);
            if let Some(method) = resolved_definition.as_ref() {
                self.record_method_use(method, arguments.member_span);
            }
            (selected, true, resolved_definition)
        } else {
            if !can_own_instance_methods(&arguments.deref_ty) {
                return None;
            }

            let selected =
                self.method_of_type(store, &arguments.deref_ty, arguments.member_name)?;

            if self.is_type_level_receiver(arguments.expression)
                && self.method_is_promoted(&arguments.deref_ty, arguments.member_name)
            {
                return self.as_promoted_method_value(arguments, &selected);
            }

            let resolved_definition = self.resolve_and_check_instance_method(
                &arguments.deref_ty,
                &selected.method.ty,
                arguments,
                None,
            );

            let is_exported = selected.method.visibility.is_public()
                || matches!(arguments.deref_ty.strip_refs().into_kind(), TypeKind::Nominal { id, .. }
                    if self.method_is_exported(&id, arguments.member_name));
            (selected, is_exported, resolved_definition)
        };

        let (mut method_ty, instantiation) = self.instantiate_selected_method(&selected);

        if !method_ty.is_function() {
            return None;
        }

        if let Some(expression) = self.as_method_value(
            arguments,
            &mut method_ty,
            is_exported,
            resolved_definition.clone(),
            &instantiation,
        ) {
            return Some(expression);
        }

        let TypeKind::Function(f) = method_ty.kind_mut() else {
            unreachable!();
        };

        let f = Arc::make_mut(f);
        let receiver_ty = f.remove_receiver();
        let actual_ty = arguments.expression_ty;

        let receiver = receiver_ty.resolve_in(&self.env);
        if parameter_grants_write(&receiver) {
            match self.written_through_receiver_binding(&receiver, actual_ty, arguments) {
                Some(binding_id) => self.facts.mark_written_through(binding_id),
                None => self.mark_place_root_mutated(arguments.expression),
            }
        }

        let receiver_coercion = self.unify_receiver_with_coercion(
            &receiver_ty,
            actual_ty,
            arguments.expression,
            arguments.member_name,
            arguments.span,
        );

        self.unify_member_expectation(arguments, &method_ty);

        self.record_receiver_coercion(arguments.expression, receiver_coercion);
        let dot_access = arguments.build_dot_access(
            method_ty,
            DotAccessResolution::InstanceMethod {
                is_exported,
                receiver_coercion,
                method: resolved_definition,
                instantiation: instantiation.clone(),
            },
        );

        let operation = match selected.bound {
            Some(bound) => match self.interface_requirement(&bound, arguments.member_name) {
                Some(requirement) => CallOperation::BoundMethod {
                    bound,
                    requirement: Box::new(requirement),
                },
                None => {
                    report_internal_error(
                        &self.sink,
                        Some(arguments.span),
                        "a bound method has no requirement in its bound",
                    );
                    CallOperation::Function
                }
            },
            None => CallOperation::Function,
        };

        self.record_callee(&dot_access, operation, instantiation);
        Some(dot_access)
    }

    fn interface_requirement(&self, interface: &Type, name: &str) -> Option<InterfaceRequirement> {
        interface_requirements(interface, |id| self.store.get_definition(id))
            .into_iter()
            .rfind(|requirement| requirement.name == name)
    }

    fn interface_method_name(&self, interface: &Type, name: &str) -> Option<MethodName> {
        let requirement = self.interface_requirement(interface, name)?;
        Some(MethodName::new(requirement.declaring_interface, name))
    }

    fn written_through_receiver_binding(
        &self,
        receiver: &Type,
        actual_ty: &Type,
        args: &DotAccess,
    ) -> Option<BindingId> {
        if !receiver.is_ref()
            || !actual_ty.resolve_in(&self.env).is_ref()
            || self.method_is_promoted(&args.deref_ty, args.member_name)
        {
            return None;
        }
        let Expression::Identifier { value, .. } = args.expression.unwrap_parens() else {
            return None;
        };
        self.scopes.lookup_binding_id(value)
    }

    fn instantiate_selected_method(
        &mut self,
        selected: &MethodSelection,
    ) -> (Type, SubstitutionMap) {
        let (method_ty, mut instantiation) = self.instantiate(&selected.method.ty);
        for (name, argument) in selected.declaring_type_arguments.iter() {
            instantiation.insert(name.clone(), argument.clone());
        }
        (method_ty, instantiation)
    }

    fn as_promoted_method_value(
        &mut self,
        args: &DotAccess,
        selected: &MethodSelection,
    ) -> Option<Expression> {
        let SelectorResolution::Found(member) =
            promotion::resolve_selector(self.store, &args.deref_ty, args.member_name)
        else {
            return None;
        };

        let resolved_definition = MethodName::new(member.declaring_type.clone(), args.member_name);
        self.resolve_and_check_instance_method(
            &args.deref_ty,
            &selected.method.ty,
            args,
            Some(resolved_definition.clone()),
        );

        let (method_ty, instantiation) = self.instantiate_selected_method(selected);
        let TypeKind::Function(_) = method_ty.kind() else {
            return None;
        };
        let is_exported = self.method_is_exported(&member.declaring_type, args.member_name);
        if !is_exported {
            self.sink.push(infer::private_method_expression(*args.span));
        }

        self.unify_member_expectation(args, &method_ty);
        Some(args.build_dot_access(
            method_ty,
            DotAccessResolution::InstanceMethodValue {
                is_exported,
                method: Some(resolved_definition),
                declared_on_owner: false,
                instantiation,
            },
        ))
    }

    fn resolve_and_check_instance_method(
        &mut self,
        deref_ty: &Type,
        method_ty: &TypeScheme,
        args: &DotAccess,
        resolved_definition: Option<MethodName>,
    ) -> Option<MethodName> {
        let store = self.store;
        let resolved_definition = resolved_definition
            .or_else(|| self.resolve_instance_method_name(deref_ty, args.member_name));
        if let Some(method_key) = resolved_definition.as_ref() {
            let declaring = method_key.owner.as_str();
            self.record_method_use(method_key, args.member_span);

            if deref_ty.is_nominal()
                && self.is_other_lisette_package_type(declaring)
                && store
                    .get_method(declaring, args.member_name)
                    .is_some_and(|method| !method.visibility.is_public())
            {
                self.sink.push(resolve::private_method_access(
                    args.member_name,
                    declaring,
                    store
                        .package_for_qualified_name(declaring)
                        .unwrap_or(declaring),
                    *args.span,
                ));
            }
        }

        let is_go_method = resolved_definition.as_ref().is_some_and(MethodName::is_go);
        if !self.is_callee_context()
            && !is_go_method
            && !self.is_type_level_receiver(args.expression)
            && (matches!(deref_ty.kind(), TypeKind::Nominal { id, .. }
                    if self.store.is_ufcs_method(id.as_str(), args.member_name))
                || matches!(deref_ty.clone().into_kind(), TypeKind::Nominal { id, .. }
                    if self.store.is_ufcs_method(id.as_str(), args.member_name))
                || (method_ty.is_generic()
                    && method_ty.vars.len() > self.get_receiver_generics_count(deref_ty)))
        {
            self.sink
                .push(infer::taking_value_of_ufcs_method(*args.span));
        }

        resolved_definition
    }

    fn record_method_use(&mut self, method: &MethodName, member_span: Span) {
        if let Some(definition_span) = self
            .store
            .get_method(&method.owner, &method.name)
            .and_then(|method| method.name_span)
        {
            self.facts.add_usage(member_span, definition_span);
        }
    }

    fn resolve_instance_method_name(
        &self,
        receiver_type: &Type,
        method_name: &str,
    ) -> Option<MethodName> {
        let store = self.store;
        if receiver_type.is_type_parameter() {
            let bound = self
                .method_of_type(store, receiver_type, method_name)?
                .bound?;
            return self.interface_method_name(&bound, method_name);
        }
        if let TypeKind::Nominal { id, .. } = receiver_type.kind() {
            let direct = MethodName::new(id.clone(), method_name);
            if store.get_method(id, method_name).is_some() {
                return Some(direct);
            }
            if promotion::has_direct_embed(store, receiver_type)
                && let SelectorResolution::Found(member) =
                    promotion::resolve_selector(store, receiver_type, method_name)
            {
                let promoted = MethodName::new(member.declaring_type.clone(), method_name);
                if store
                    .get_method(&member.declaring_type, method_name)
                    .is_some()
                {
                    return Some(promoted);
                }
            }
        }

        let owner = method_lookup_key(&receiver_type.strip_refs())?;
        if store.get_interface(&owner).is_some() {
            return self.interface_method_name(&receiver_type.strip_refs(), method_name);
        }
        let resolved_definition = MethodName::new(owner.clone(), method_name);
        store
            .get_method(&owner, method_name)
            .is_some()
            .then_some(resolved_definition)
    }

    fn as_method_value(
        &mut self,
        args: &DotAccess,
        method_ty: &mut Type,
        is_exported: bool,
        resolved_definition: Option<MethodName>,
        instantiation: &SubstitutionMap,
    ) -> Option<Expression> {
        if !self.is_type_level_receiver(args.expression) {
            return None;
        }
        let TypeKind::Function(f) = method_ty.kind_mut() else {
            return None;
        };

        if f.params
            .first()
            .is_some_and(|receiver| receiver.ty.is_receiver_placeholder())
        {
            Arc::make_mut(f).params[0] = FunctionParameter::new(args.deref_ty.clone());
        }

        let receiver_ty = f.params[0].ty.resolve_in(&self.env);
        let receiver_stripped = receiver_ty.strip_refs().shallow_demoted();
        let expression_stripped = args.expression_ty.resolve_in(&self.env).strip_refs();
        self.unify(&receiver_stripped, &expression_stripped, args.span);

        self.unify_member_expectation(args, method_ty);

        let declared_on_owner = resolved_definition.as_ref().is_some_and(|method| {
            matches!(args.deref_ty.kind(), TypeKind::Nominal { id, .. } if *id == method.owner)
                && self.store.get_interface(&method.owner).is_none()
        });
        Some(args.build_dot_access(
            method_ty.clone(),
            DotAccessResolution::InstanceMethodValue {
                is_exported,
                method: resolved_definition,
                declared_on_owner,
                instantiation: instantiation.clone(),
            },
        ))
    }

    fn unify_receiver_with_coercion(
        &mut self,
        receiver_ty: &Type,
        actual_ty: &Type,
        receiver_expression: &Expression,
        method_name: &str,
        span: &Span,
    ) -> Option<ReceiverCoercion> {
        let receiver_ty = receiver_ty.resolve_in(&self.env);
        let actual_ty = actual_ty.resolve_in(&self.env);
        let receiver_is_ref = receiver_ty.is_ref();
        let actual_is_ref = actual_ty.is_ref();

        let mut coercion = None;
        let mut reported_mutation = false;

        match (receiver_is_ref, actual_is_ref) {
            (true, false) => {
                if let Some(kind) = self.access(receiver_expression).borrow_error {
                    self.sink.push(infer::cannot_auto_address_receiver(
                        kind,
                        method_name,
                        &receiver_ty,
                        &actual_ty,
                        *span,
                    ));
                } else if let Some(slot) = &self.access(receiver_expression).converted_slot {
                    self.sink.push(infer::converted_go_slot_reference(
                        slot.kind.noun(),
                        &slot.name,
                        receiver_expression.get_span(),
                    ));
                } else {
                    coercion = Some(ReceiverCoercion::AutoAddress);
                    if receiver_ty.is_writable() {
                        reported_mutation =
                            self.check_auto_address_mutation(receiver_expression, span);
                    }
                }
                if let Some(inner) = receiver_ty.inner() {
                    let inner = if reported_mutation {
                        inner.demoted()
                    } else {
                        inner
                    };
                    let expectation = Expectation {
                        role: ExpectationRole::Receiver,
                        span: *span,
                        expected_ty: inner.clone(),
                        write_context: inner
                            .is_writable()
                            .then(|| self.initializer_write_context(receiver_expression))
                            .flatten(),
                    };

                    self.with_expectation(expectation, |s| s.unify(&inner, &actual_ty, span));
                }
            }
            (false, true) => {
                coercion = Some(ReceiverCoercion::AutoDeref);
                if let Some(inner) = actual_ty.inner() {
                    self.unify(&receiver_ty, &inner, span);
                }
            }
            (true, true) => {
                let expectation = Expectation {
                    role: ExpectationRole::Receiver,
                    span: *span,
                    expected_ty: receiver_ty.clone(),
                    write_context: receiver_ty
                        .is_writable()
                        .then(|| self.initializer_write_context(receiver_expression))
                        .flatten(),
                };

                self.with_expectation(expectation, |s| s.unify(&receiver_ty, &actual_ty, span));
            }
            (false, false) => {
                self.unify(&receiver_ty, &actual_ty, span);
            }
        }

        coercion
    }

    fn check_auto_address_mutation(
        &mut self,
        receiver_expression: &Expression,
        span: &Span,
    ) -> bool {
        if let Some((binding_id, _)) = self.binding_for_place(receiver_expression) {
            self.facts.mark_alias_mutated(binding_id);
        }
        self.check_place_writable(receiver_expression, *span, false)
    }

    fn get_receiver_generics_count(&self, receiver_ty: &Type) -> usize {
        let store = self.store;
        let lookup_id: Symbol = match receiver_ty.clone().into_kind() {
            TypeKind::Nominal { id, .. } => id,
            TypeKind::Compound { kind, .. } => {
                Symbol::from_parts(PRELUDE_PACKAGE_ID, kind.leaf_name())
            }
            _ => return 0,
        };

        match store.get_definition(&lookup_id).map(|d| &d.body) {
            Some(DefinitionBody::Struct { generics, .. }) => generics.len(),
            Some(DefinitionBody::TypeAlias { generics, .. }) => generics.len(),
            Some(DefinitionBody::Enum { generics, .. }) => generics.len(),
            _ => 0,
        }
    }

    pub(super) fn as_static_method(&mut self, arguments: &DotAccess) -> Option<Expression> {
        let store = self.store;
        let owner_ty = arguments.deref_ty.clone();
        if let TypeKind::Nominal { id, .. } = owner_ty.kind()
            && let Some(def) = store.get_definition(id)
            && matches!(def.body, DefinitionBody::Enum { .. })
            && !self.is_type_level_receiver(arguments.expression)
        {
            return None;
        }
        if owner_ty.is_array() {
            return None;
        }
        let id = method_lookup_key(&owner_ty)?;

        if self
            .method_of_type(store, &arguments.deref_ty, arguments.member_name)
            .is_some()
        {
            return None;
        }

        let method_qualified_name = id.with_segment(arguments.member_name);
        let method_definition = store.get_definition(&method_qualified_name)?;

        let Definition {
            ty: method_ty,
            name_span,
            visibility,
            body: DefinitionBody::Value { impl_receiver, .. },
            ..
        } = method_definition
        else {
            return None;
        };

        let method_ty = method_ty.clone();
        let impl_receiver = impl_receiver.clone();
        let name_span = *name_span;
        let is_public = visibility.is_public();
        let type_simple_name = unqualified_name(&id);

        if !self.is_type_level_receiver(arguments.expression) {
            self.sink.push(infer::static_method_on_instance(
                arguments.member_name,
                type_simple_name,
                arguments.member_span,
            ));
        }

        if self.is_other_lisette_package_type(&id) && !is_public {
            self.sink.push(resolve::private_method_access(
                arguments.member_name,
                type_simple_name,
                store.package_for_qualified_name(&id).unwrap_or(&id),
                *arguments.span,
            ));
        }

        if let Some(definition_span) = name_span {
            self.record_member_use(arguments, definition_span);
        }

        if let Some(written_owner) = arguments.expression.unwrap_parens().as_dotted_path() {
            let owner = self
                .lookup_qualified_name(store, &written_owner)
                .map_or_else(|| id.to_string(), |owner| owner.to_string());
            let owner_span = arguments.expression.unwrap_parens().get_span();
            self.track_name_usage(store, &owner, &written_owner, owner_span);
        }

        let (method_ty, instantiation) = self.instantiate(&method_ty);

        if let Some(impl_receiver) = impl_receiver {
            let receiver_ty = substitute(&impl_receiver, &instantiation);
            let owner = self.resolve_type_owner(self.store, arguments.expression);
            if owner.is_some_and(|owner| owner.fixes_arguments) {
                self.unify(&receiver_ty, &owner_ty, arguments.span);
            } else {
                let _ = self.unify_speculatively(|this| {
                    this.try_unify(&receiver_ty, &owner_ty, arguments.span)
                });
            }
        }

        self.unify_member_expectation(arguments, &method_ty);

        let is_exported = is_public || self.other_package(&id).is_some();
        Some(arguments.build_dot_access(
            method_ty,
            DotAccessResolution::StaticMethod {
                is_exported,
                definition: method_qualified_name,
                instantiation,
            },
        ))
    }
}

fn can_own_instance_methods(ty: &Type) -> bool {
    matches!(
        ty.kind(),
        TypeKind::Nominal { .. }
            | TypeKind::Parameter(_)
            | TypeKind::Compound { .. }
            | TypeKind::Simple(_)
    )
}
