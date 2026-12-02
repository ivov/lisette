use crate::input::loader;
use ecow::EcoString;
use rustc_hash::FxHashMap;
use syntax::ast::{
    Annotation, Expression, Generic, Pattern, Span, Visibility as SyntacticVisibility,
};
use syntax::display::annotation_to_string;
use syntax::program::MethodOrigin;
use syntax::program::ValueKind;
use syntax::program::{
    Definition, DefinitionBody, Interface, Method, Visibility, interface_requirements,
};
use syntax::program::{GoHint, PRELUDE_PACKAGE_ID};
use syntax::types::{Bound, Symbol, Type, type_args_match_params, unqualified_name};
use syntax::walk::{Visit, Walk};

use crate::declare::{
    Declarer, extract_attribute_flags, extract_go_hints, extract_go_superseded_by,
    wrap_with_impl_generics,
};
use crate::model::store::Store;
use crate::task::resolved_generic_bounds;
use crate::task::state::InterfaceConflictObligation;
use std::mem;

struct ImplReceiver<'a> {
    package_id: &'a str,
    qualified_name: &'a str,
    type_name: &'a str,
    receiver_ty: &'a Type,
}

struct MethodName<'a> {
    source: &'a str,
    key: &'a str,
}

struct ResolvedImplReceiver {
    receiver_ty: Type,
    qualified_name: Symbol,
    package_id: String,
    generics: Vec<Generic>,
    impl_bounds: Vec<Bound>,
}

impl Declarer<'_> {
    fn try_declare_instance_method(
        &mut self,
        store: &mut Store,
        receiver: &ImplReceiver<'_>,
        fn_name: &str,
        fn_name_span: Span,
        method: Method,
    ) -> bool {
        let package = store
            .edit_package(receiver.package_id)
            .expect("current package must exist in store");

        let Some(definition) = package.definitions.get_mut(receiver.qualified_name) else {
            return false;
        };

        if let DefinitionBody::Struct { fields, .. } = &definition.body
            && fields.iter().any(|f| f.name == fn_name)
        {
            self.sink.push(diagnostics::infer::method_shadows_field(
                receiver.type_name,
                fn_name,
                fn_name_span,
            ));
        }

        if let DefinitionBody::Enum { variants, .. } = &definition.body {
            for variant in variants {
                if variant.fields.is_struct() && variant.fields.iter().any(|f| f.name == fn_name) {
                    self.sink.push(diagnostics::infer::method_shadows_field(
                        receiver.type_name,
                        fn_name,
                        fn_name_span,
                    ));
                    break;
                }
            }
        }

        if let Some(methods) = definition.methods_mut() {
            methods.insert(fn_name.into(), method);
        }

        true
    }

    fn check_duplicate_method(
        &self,
        store: &Store,
        receiver: &ImplReceiver<'_>,
        name: MethodName<'_>,
        fn_name_span: Span,
        impl_generics_empty: bool,
    ) {
        let package_qualified_name =
            Symbol::from_parts(receiver.package_id, receiver.type_name).with_segment(name.source);

        let package = store
            .get_package(receiver.package_id)
            .expect("current package must exist in store");

        let qualified_exists = package
            .definitions
            .contains_key(package_qualified_name.as_str());
        let instance_exists = package
            .definitions
            .get(receiver.qualified_name)
            .and_then(Definition::methods)
            .is_some_and(|methods| methods.contains_key(name.key));
        if !(qualified_exists || instance_exists) {
            return;
        }

        let is_cross_specialization = impl_generics_empty
            && matches!(
                package.definitions.get(receiver.qualified_name).map(|d| &d.body),
                Some(DefinitionBody::Struct { generics: struct_generics, .. })
                    if !struct_generics.is_empty()
            );

        if is_cross_specialization {
            let struct_generic_names: Vec<String> = match package
                .definitions
                .get(receiver.qualified_name)
                .map(|d| &d.body)
            {
                Some(DefinitionBody::Struct { generics: g, .. }) => {
                    g.iter().map(|g| g.name.to_string()).collect()
                }
                _ => vec![],
            };
            self.sink.push(
                diagnostics::infer::duplicate_method_across_specialized_impls(
                    name.source,
                    receiver.type_name,
                    &struct_generic_names,
                    fn_name_span,
                ),
            );
        } else {
            self.sink.push(diagnostics::infer::duplicate_impl_item(
                name.source,
                receiver.type_name,
                fn_name_span,
            ));
        }
    }

    pub(super) fn declare_impl_methods(
        &mut self,
        store: &mut Store,
        annotation: &Annotation,
        generics: &mut [Generic],
        functions: &mut [Expression],
        span: &Span,
    ) {
        let static_methods = self.with_scope(|this| {
            this.declare_impl_methods_inside_new_scope(store, annotation, generics, functions, span)
        });

        let scope = self.scopes.current_mut();
        for (name, ty) in static_methods {
            scope.insert_value(name, ty);
        }
    }

    fn declare_impl_methods_inside_new_scope(
        &mut self,
        store: &mut Store,
        annotation: &Annotation,
        generics: &mut [Generic],
        functions: &mut [Expression],
        span: &Span,
    ) -> Vec<(String, Type)> {
        let Some(resolved) = self.resolve_impl_receiver(store, annotation, generics, span) else {
            return Vec::new();
        };
        let type_name = resolved.qualified_name.last_segment();
        let receiver = ImplReceiver {
            package_id: &resolved.package_id,
            qualified_name: resolved.qualified_name.as_str(),
            type_name,
            receiver_ty: &resolved.receiver_ty,
        };

        self.scopes
            .set_impl_receiver_type(resolved.receiver_ty.clone());

        let mut static_methods: Vec<(String, Type)> = Vec::new();
        for function in functions {
            if let Some(entry) = self.declare_impl_method(
                store,
                &receiver,
                function,
                &resolved.generics,
                &resolved.impl_bounds,
            ) {
                static_methods.push(entry);
            }
        }

        static_methods
    }

    fn reject_writable_impl_target(&mut self, annotation: &Annotation) {
        if let Annotation::Constructor {
            writable: true,
            mut_span,
            span,
            ..
        } = annotation
        {
            let labelled = mut_span.map_or(*span, |mut_span| mut_span.merge(*span));
            let written = annotation_to_string(annotation);
            self.sink.push(diagnostics::infer::mut_on_impl_target(
                written.strip_prefix("mut ").unwrap_or(&written),
                labelled,
            ));
        }
    }

    fn resolve_impl_receiver(
        &mut self,
        store: &mut Store,
        annotation: &Annotation,
        generics: &mut [Generic],
        span: &Span,
    ) -> Option<ResolvedImplReceiver> {
        self.put_type_parameters_in_scope(generics);
        self.convert_generic_bounds(&*store, generics, span);
        let impl_bounds = resolved_generic_bounds(generics);

        self.recover_undeclared_impl_type_parameters(annotation);
        self.reject_writable_impl_target(annotation);
        let receiver_ty = self
            .convert_receiver_to_type(&*store, annotation, span)
            .shallow_demoted();
        let type_name = &receiver_ty.display_name()?.to_string();
        let Some(receiver_qualified_name) = receiver_ty.get_qualified_name() else {
            self.sink.push(diagnostics::infer::impl_on_foreign_type(
                type_name,
                PRELUDE_PACKAGE_ID,
                *span,
            ));
            return None;
        };
        let package_id = self.cursor.package_id().to_string();
        let in_typedef_file = self.in_typedef_file(&*store);

        if !in_typedef_file
            && let Some(type_package) = store.package_for_qualified_name(&receiver_qualified_name)
            && type_package != package_id
        {
            self.sink.push(diagnostics::infer::impl_on_foreign_type(
                type_name,
                loader::import_display_name(type_package),
                *span,
            ));
            return None;
        }

        if self.current_file_is_test(store)
            && let Some(package) = store.get_package(&package_id)
            && let Some(definition) = package.definitions.get(&receiver_qualified_name)
            && !store.is_test_definition(definition)
        {
            self.sink
                .push(diagnostics::infer::test_impl_on_production_type(
                    type_name,
                    annotation.get_span(),
                ));
            return None;
        }

        match store
            .get_definition(&receiver_qualified_name)
            .map(|definition| &definition.body)
        {
            Some(DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. }) => {}
            Some(DefinitionBody::TypeAlias { .. }) | None if in_typedef_file => {}
            Some(DefinitionBody::TypeAlias { .. }) => {
                self.sink.push(diagnostics::infer::impl_on_type_alias(
                    type_name,
                    annotation.get_span(),
                ));
                return None;
            }
            Some(DefinitionBody::Interface { .. }) => {
                self.sink.push(diagnostics::infer::impl_on_interface(
                    type_name,
                    annotation.get_span(),
                ));
                return None;
            }
            Some(DefinitionBody::Value { .. }) | None => return None,
        }

        if self.receiver_parameters_are_impl_generics(&receiver_ty, generics) {
            let receiver_bounds =
                self.put_receiver_type_bounds_in_scope(&*store, &receiver_qualified_name, generics);
            self.check_strengthened_impl_bounds(
                &*store,
                &receiver_qualified_name,
                generics,
                &impl_bounds,
                &receiver_bounds,
            );
        }

        Some(ResolvedImplReceiver {
            receiver_ty,
            qualified_name: receiver_qualified_name,
            package_id,
            generics: generics.to_vec(),
            impl_bounds,
        })
    }

    fn declare_impl_method(
        &mut self,
        store: &mut Store,
        receiver: &ImplReceiver<'_>,
        function: &mut Expression,
        generics: &[Generic],
        impl_bounds: &[Bound],
    ) -> Option<(String, Type)> {
        let in_typedef_file = self.in_typedef_file(&*store);
        let Expression::Function {
            attributes: fn_attrs,
            doc: fn_doc,
            visibility,
            name: fn_name,
            name_span: fn_name_span,
            generics: fn_generics,
            params: fn_params,
            return_annotation,
            span: fn_span,
            body: fn_body,
            ..
        } = function
        else {
            unreachable!("impl item must be a function")
        };
        if fn_body.definition().is_none() && !self.in_typedef_file(&*store) {
            self.sink.push(diagnostics::infer::bodyless_impl_method(
                fn_name,
                *fn_name_span,
            ));
        }
        let fn_doc = fn_doc.clone();
        let fn_visibility = if *visibility == SyntacticVisibility::Public || in_typedef_file {
            Visibility::Public
        } else {
            Visibility::Private
        };
        let mut fn_ty = self.convert_function_signature(
            &*store,
            fn_generics,
            fn_params,
            return_annotation,
            fn_span,
        );
        let qualified_name = format!("{}.{}", receiver.type_name, fn_name);
        let package_qualified_name = Symbol::from_parts(receiver.package_id, &qualified_name);
        let is_instance_method = fn_params.first().is_some_and(|p| {
            matches!(p.pattern, Pattern::Identifier { ref identifier, .. } if identifier == "self")
        });

        let has_unannotated_self = fn_params.first().is_some_and(|p| p.annotation.is_none());

        if is_instance_method && has_unannotated_self {
            fn_ty = fn_ty.with_replaced_first_param(receiver.receiver_ty);
        }

        let method_ty = wrap_with_impl_generics(&fn_ty, generics, impl_bounds);

        let go_hints = extract_go_hints(fn_attrs);
        let method_key: EcoString = if is_instance_method && go_hints.contains(&GoHint::Unexported)
        {
            super::seal_method_key(fn_attrs, receiver.package_id, fn_name)
        } else {
            fn_name.clone()
        };

        self.check_duplicate_method(
            &*store,
            receiver,
            MethodName {
                source: fn_name,
                key: &method_key,
            },
            *fn_name_span,
            generics.is_empty(),
        );

        let mut static_entry = None;
        if is_instance_method {
            let method = Method {
                source_name: fn_name.clone(),
                ty: method_ty.clone(),
                visibility: fn_visibility,
                origin: MethodOrigin::Declared,
                name_span: Some(*fn_name_span),
                doc: fn_doc.clone(),
                allowed_lints: extract_attribute_flags(fn_attrs, "allow"),
                go_hints: go_hints.clone(),
                superseded_by: extract_go_superseded_by(fn_attrs),
            };
            if !self.try_declare_instance_method(
                store,
                receiver,
                &method_key,
                *fn_name_span,
                method,
            ) {
                return None;
            }
        } else {
            static_entry = Some((qualified_name, method_ty.clone()));
        }

        if !is_instance_method {
            let package = store
                .edit_package(receiver.package_id)
                .expect("current package must exist in store");
            package.definitions.insert(
                package_qualified_name,
                Definition {
                    visibility: fn_visibility,
                    ty: method_ty,
                    name_span: Some(*fn_name_span),
                    doc: fn_doc,
                    body: DefinitionBody::Value {
                        kind: ValueKind::Runtime,
                        allowed_lints: extract_attribute_flags(fn_attrs, "allow"),
                        go_hints,
                        go_name: None,
                        go_type_param_recipe: None,
                        go_type_terms: Vec::new(),
                        superseded_by: extract_go_superseded_by(fn_attrs),
                        impl_receiver: Some(receiver.receiver_ty.clone()),
                    },
                },
            );
        }

        static_entry
    }

    pub(super) fn declare_interface(&mut self, store: &mut Store, expression: &mut Expression) {
        let Expression::Interface {
            attributes,
            name: interface_name,
            name_span,
            generics,
            parents,
            method_signatures: fn_expressions,
            span,
            doc,
            ..
        } = expression
        else {
            unreachable!("declare_interface called with non-Interface expression");
        };
        let package_id = self.cursor.package_id().to_string();
        let qualified_name = self.qualify_name(interface_name);
        let visibility = self
            .current_package(&*store)
            .definitions
            .get(qualified_name.as_str())
            .map(|definition| definition.visibility)
            .unwrap_or(Visibility::Private);
        let (generics, new_parents, methods) = self.with_scope(|this| {
            this.put_type_parameters_in_scope(generics);
            this.convert_generic_bounds(&*store, generics, span);

            let new_parents = parents
                .iter()
                .map(|parent| this.convert_to_type(&*store, &parent.annotation, &parent.span))
                .collect();

            let mut self_receiver_spans = Vec::new();
            let methods = fn_expressions
                .iter_mut()
                .map(|fe| {
                    let Expression::Function {
                        attributes: fn_attrs,
                        doc: fn_doc,
                        name: method_name,
                        name_span: method_name_span,
                        generics: method_generics,
                        params: method_params,
                        return_annotation,
                        span: method_span,
                        ..
                    } = fe
                    else {
                        unreachable!("interface item must be a function signature")
                    };
                    let fn_doc = fn_doc.clone();
                    let fn_ty = this.convert_function_signature(
                        &*store,
                        method_generics,
                        method_params,
                        return_annotation,
                        method_span,
                    );
                    let fn_ty = match &fn_ty {
                        Type::Forall { body, .. } => body.as_ref().clone(),
                        _ => fn_ty,
                    };

                    let self_receiver_span = method_params.first().and_then(|p| match &p.pattern {
                        Pattern::Identifier {
                            identifier, span, ..
                        } if identifier == "self" => Some(*span),
                        _ => None,
                    });
                    if let Some(self_span) = self_receiver_span {
                        self_receiver_spans.push(self_span);
                    }
                    let fn_ty = if self_receiver_span.is_some() {
                        match fn_ty {
                            Type::Function(f) => f.without_receiver(),
                            other => other,
                        }
                    } else {
                        fn_ty
                    };

                    let go_hints = extract_go_hints(fn_attrs);
                    let key = if go_hints.contains(&GoHint::Unexported) {
                        super::seal_method_key(fn_attrs, &package_id, method_name)
                    } else {
                        method_name.clone()
                    };
                    (
                        key,
                        Method {
                            source_name: method_name.clone(),
                            ty: fn_ty,
                            visibility,
                            origin: MethodOrigin::Declared,
                            name_span: Some(*method_name_span),
                            doc: fn_doc,
                            allowed_lints: extract_attribute_flags(fn_attrs, "allow"),
                            go_hints,
                            superseded_by: extract_go_superseded_by(fn_attrs),
                        },
                    )
                })
                .collect();

            for self_span in self_receiver_spans {
                this.sink
                    .push(diagnostics::infer::self_in_interface_method(self_span));
            }
            (generics.clone(), new_parents, methods)
        });

        let interface_ty = store
            .get_type(&qualified_name)
            .expect("interface type scheme must exist")
            .clone();

        let interface = Interface {
            generics,
            parents: new_parents,
            methods,
            attributes: super::collect_interface_attributes(attributes),
        };

        let inserted = self.define_package_item(
            store,
            super::PackageItem {
                kind: super::PackageItemKind::Interface,
                name: interface_name,
                name_span: *name_span,
            },
            qualified_name.clone(),
            Definition {
                visibility,
                ty: interface_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::Interface {
                    definition: interface,
                },
            },
        );

        if inserted {
            self.check_interface_embedding(&*store, &qualified_name, interface_name, name_span);
        }
    }

    fn check_interface_embedding(
        &mut self,
        store: &Store,
        qualified_name: &str,
        interface_name: &str,
        span: &Span,
    ) {
        let interface = match store.get_interface(qualified_name) {
            Some(iface) => iface,
            None => return,
        };

        for parent_ty in &interface.parents {
            if let Some(parent_id) = parent_ty.get_qualified_id()
                && parent_id == qualified_name
            {
                self.sink.push(diagnostics::infer::interface_self_embedding(
                    interface_name,
                    *span,
                ));
                return;
            }
        }

        let mut walk = Walk::default();
        walk.enter(qualified_name);

        for parent_ty in &interface.parents {
            if let Some(parent_id) = parent_ty.get_qualified_id()
                && let Some(cycle) = self.detect_interface_cycle(store, parent_id, &mut walk)
            {
                self.sink
                    .push(diagnostics::infer::interface_embedding_cycle(&cycle, *span));
                return;
            }
        }

        if interface.parents.is_empty() {
            return;
        }

        self.pending
            .interface_conflict_obligations
            .push(InterfaceConflictObligation {
                qualified_name: qualified_name.to_string(),
                name: interface_name.into(),
                span: *span,
            });
    }

    fn embeds_a_cycle(&self, store: &Store, qualified_name: &str) -> bool {
        let Some(interface) = store.get_interface(qualified_name) else {
            return false;
        };
        let mut walk = Walk::default();
        walk.enter(qualified_name);

        interface.parents.iter().any(|parent_ty| {
            parent_ty.get_qualified_id().is_some_and(|parent_id| {
                parent_id == qualified_name
                    || self
                        .detect_interface_cycle(store, parent_id, &mut walk)
                        .is_some()
            })
        })
    }

    pub(super) fn check_interface_conflict_obligations(&mut self, store: &Store) {
        for obligation in mem::take(&mut self.pending.interface_conflict_obligations) {
            let Some(interface_ty) = store.get_type(&obligation.qualified_name) else {
                continue;
            };
            if self.embeds_a_cycle(store, &obligation.qualified_name) {
                continue;
            }
            let mut seen: FxHashMap<String, (Type, String)> = FxHashMap::default();
            for requirement in interface_requirements(interface_ty, |id| store.get_definition(id)) {
                let source = unqualified_name(&requirement.declaring_interface);
                let ty =
                    store.normalized_annotation_type(&requirement.ty, &mut FxHashMap::default());
                if let Some((existing_ty, existing_source)) = seen.get(requirement.name.as_str()) {
                    if existing_ty != &ty {
                        self.sink
                            .push(diagnostics::infer::interface_method_conflict(
                                &obligation.name,
                                &requirement.name,
                                existing_source,
                                source,
                                obligation.span,
                            ));
                    }
                } else {
                    seen.insert(requirement.name.to_string(), (ty, source.to_string()));
                }
            }
        }
    }

    fn detect_interface_cycle<'s>(
        &self,
        store: &'s Store,
        current_id: &'s str,
        walk: &mut Walk<&'s str>,
    ) -> Option<Vec<String>> {
        match walk.enter(current_id) {
            Visit::First => {}
            Visit::OnPath(cycle) => {
                return Some(
                    cycle
                        .iter()
                        .chain([&current_id])
                        .map(|id| unqualified_name(id).to_string())
                        .collect(),
                );
            }
            Visit::Done => return None,
        }

        let cycle = store.get_interface(current_id).and_then(|interface| {
            interface.parents.iter().find_map(|parent_ty| {
                parent_ty
                    .get_qualified_id()
                    .and_then(|parent_id| self.detect_interface_cycle(store, parent_id, walk))
            })
        });
        walk.leave();
        cycle
    }

    pub(crate) fn receiver_parameters_are_impl_generics(
        &self,
        receiver_ty: &Type,
        generics: &[Generic],
    ) -> bool {
        let params = match receiver_ty {
            Type::Nominal { params, .. } => params,
            _ => return false,
        };

        type_args_match_params(params, generics.iter().map(|generic| &generic.name))
    }
}
