use crate::task::EnvResolve;
use ecow::EcoString;
use syntax::ast::{
    Expression, ExpressionId, IdentifierResolution, Span, StructFields, StructKind, UnaryOperator,
    tuple_field_name,
};
use syntax::go_names;
use syntax::program::{
    Definition, DefinitionBody, DotAccessResolution, FieldKey, NativeTypeKind, PRELUDE_PACKAGE_ID,
    go_import_default_name, is_go_import,
};
use syntax::types::{SubstitutionMap, Symbol, Type, substitute};

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::calls::phantom_type_params;
use crate::infer::expressions::primitives::{ReferenceKind, into_reference_operand};
use crate::input::loader;
use crate::model::store::Store;
use crate::types::promotion::{self, MemberKind, Resolution};

enum DotAccessBase {
    Module,
    Type,
    Value,
}

pub(super) struct DotAccessResolutionArgs<'a> {
    pub(super) id: ExpressionId,
    pub(super) expression: &'a Expression,
    pub(super) expression_ty: &'a Type,
    /// `expression_ty.strip_refs()`, precomputed once per dot-access
    /// resolution so each `as_*` resolver doesn't recompute it.
    pub(super) deref_ty: Type,
    pub(super) member_name: &'a str,
    pub(super) span: &'a Span,
    pub(super) expected_ty: &'a Type,
}

impl DotAccessResolutionArgs<'_> {
    pub(super) fn build_dot_access(&self, ty: Type, resolution: DotAccessResolution) -> Expression {
        Expression::DotAccess {
            id: self.id,
            expression: self.expression.clone().into(),
            member: self.member_name.into(),
            ty,
            span: *self.span,
            resolution,
        }
    }
}

impl InferCtx<'_> {
    pub(super) fn normalize_aliased_ref(&self, ty: Type) -> Type {
        if !ty.is_ref() && self.store.is_reference(&ty) {
            self.store.unaliased(&ty).into_type()
        } else {
            ty
        }
    }

    pub(super) fn unify_member_expectation(
        &mut self,
        args: &DotAccessResolutionArgs<'_>,
        method_ty: &Type,
    ) {
        if !self.is_callee_context()
            && NativeTypeKind::from_type(&self.store.receiver_shape(args.expression_ty)).is_some()
        {
            let reported = self
                .sink
                .delay_error("a native method value has no diagnostic");
            self.unify(args.expected_ty, &Type::Error(reported), args.span);
        } else {
            self.unify(args.expected_ty, method_ty, args.span);
        }
    }

    pub(super) fn infer_dot_access(
        &mut self,
        expression: Box<Expression>,
        member: EcoString,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let expression_ty = self.new_type_var();
        let new_expression = if expression.is_reference_receiver()
            || (self.is_callee_context() && expression.is_fresh_reference())
        {
            let (operand, reference_span) = into_reference_operand(*expression);
            let checked = self.check_reference(operand, reference_span);
            if let ReferenceKind::Fresh(_) = checked.kind
                && !self.is_type_level_receiver(&checked.operand)
            {
                let operand_ty = checked.operand_ty.clone();
                let (receiver, witnesses) =
                    self.selecting_witnesses(|this| this.finish_reference_value(checked));
                self.unify(&expression_ty, &operand_ty, &reference_span);
                self.record_value_use(&receiver, &expression_ty, witnesses);
                receiver
            } else {
                self.finish_reference_recorded(checked, reference_span, &expression_ty)
            }
        } else {
            self.with_dot_access_base(true, |state| {
                state.infer_expression(*expression, &expression_ty)
            })
        };
        let resolved_expression_ty =
            self.normalize_aliased_ref(expression_ty.resolve_in(&self.env));

        let deref_ty = resolved_expression_ty.strip_refs();

        let args = DotAccessResolutionArgs {
            id: self.fresh_expression_id(),
            expression: &new_expression,
            expression_ty: &resolved_expression_ty,
            deref_ty,
            member_name: &member,
            span: &span,
            expected_ty,
        };

        if let Type::Error(reported) = args.deref_ty {
            self.unify(expected_ty, &Type::Error(reported), &span);
            return args.build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved);
        }

        if resolved_expression_ty.is_variable() {
            let reported = self
                .sink
                .report(diagnostics::infer::unresolved_receiver_type(&member, span));
            self.unify(expected_ty, &Type::Error(reported), &span);
            return args.build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved);
        }

        let resolved = match self.dot_access_base(&args) {
            DotAccessBase::Module => self.as_package_member(&args),
            DotAccessBase::Type => self
                .as_struct_field(&args)
                .or_else(|| self.as_promoted_field(&args))
                .or_else(|| self.as_tuple_element(&args))
                .or_else(|| self.as_enum_variant(&args))
                .or_else(|| self.as_instance_method(&args))
                .or_else(|| self.as_static_method(&args)),
            DotAccessBase::Value => {
                if self.enum_has_variant(&args) {
                    let enum_name = args
                        .deref_ty
                        .display_name()
                        .map(|name| name.to_string())
                        .unwrap_or_default();
                    let reported = self.sink.report(diagnostics::infer::variant_through_value(
                        &enum_name, &member, span,
                    ));
                    self.unify(expected_ty, &Type::Error(reported), &span);
                    return args
                        .build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved);
                }
                let calls_method_that_shadows_field =
                    self.is_callee_context() && self.method_shadows_struct_field(&args);
                calls_method_that_shadows_field
                    .then(|| self.as_instance_method(&args))
                    .flatten()
                    .or_else(|| self.as_struct_field(&args))
                    .or_else(|| self.as_promoted_field(&args))
                    .or_else(|| self.as_tuple_element(&args))
                    .or_else(|| self.as_instance_method(&args))
                    .or_else(|| self.as_static_method(&args))
            }
        };

        if let Some(expression) = resolved {
            if matches!(&expression, Expression::DotAccess { resolution, .. } if resolution.is_field_read())
                && self.is_type_level_receiver(args.expression)
            {
                self.sink.push(diagnostics::infer::type_used_as_value(
                    &args.expression.as_dotted_path().unwrap_or_default(),
                    args.expression.get_span(),
                ));
            }
            let extra_refs = resolved_expression_ty.ref_depth().saturating_sub(1);
            if extra_refs > 0
                && matches!(&expression, Expression::DotAccess { resolution, .. } if resolution.is_field_read())
            {
                self.sink
                    .push(diagnostics::infer::field_read_through_nested_ref(
                        args.expression.as_dotted_path().as_deref(),
                        extra_refs,
                        &member,
                        span,
                    ));
            }
            if matches!(member.as_str(), "append" | "reserve")
                && resolved_expression_ty.is_ref()
                && args.deref_ty.is_slice()
            {
                self.sink
                    .push(diagnostics::infer::ref_slice_growth(&member, span));
            }
            if matches!(member.as_str(), "equals" | "contains") && self.is_callee_context() {
                self.gate_container_equals(&args.deref_ty, args.expression.get_span());
            }
            if !self.is_callee_context()
                && matches!(
                    expression.get_type().resolve_in(&self.env),
                    Type::Function(_) | Type::Forall { .. }
                )
                && NativeTypeKind::from_type(&self.store.receiver_shape(&resolved_expression_ty))
                    .is_some()
            {
                let reported = self.sink.report(diagnostics::infer::native_method_value(
                    &member,
                    diagnostics::infer::NativeMethodForm::Instance,
                    span,
                ));
                if let Type::Var { id, .. } = expected_ty {
                    self.env.bind(*id, Type::Error(reported));
                }
                return args
                    .build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved);
            }
            return self.normalize_receiver(expression);
        }

        if promotion::has_direct_embed(self.store, &args.deref_ty)
            && let Resolution::Ambiguous { sources } =
                promotion::resolve_selector(self.store, &args.deref_ty, &member)
        {
            let names: Vec<String> = sources
                .iter()
                .map(|s| s.last_segment().to_string())
                .collect();
            let reported = self.sink.report(diagnostics::infer::ambiguous_selector(
                &args.deref_ty,
                &member,
                &names,
                span,
            ));
            self.unify(expected_ty, &Type::Error(reported), &span);
            return args.build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved);
        }

        let display_ty = self.store.unaliased(&resolved_expression_ty).into_type();
        if let Type::Tuple(elements) = &display_ty
            && display_ty.is_value_and_bool()
            && self.has_member(&Type::option_of(elements[0].clone()), &member)
        {
            let reported = self
                .sink
                .report(diagnostics::infer::option_member_on_value_and_bool(
                    &display_ty,
                    &member,
                    span,
                ));
            return args.build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved);
        }
        let available_members = self.get_available_member_names(&resolved_expression_ty);
        let unwrap_hint = self.compute_unwrap_hint(&display_ty, &member);
        let reported = self.sink.report(diagnostics::infer::member_not_found(
            &display_ty,
            &member,
            span,
            if available_members.is_empty() {
                None
            } else {
                Some(&available_members)
            },
            unwrap_hint,
            self.is_callee_context(),
        ));

        args.build_dot_access(Type::Error(reported), DotAccessResolution::Unresolved)
    }

    fn dot_access_base(&self, args: &DotAccessResolutionArgs) -> DotAccessBase {
        if args.deref_ty.as_import_namespace().is_some() {
            DotAccessBase::Module
        } else if self.is_type_level_receiver(args.expression) {
            DotAccessBase::Type
        } else {
            DotAccessBase::Value
        }
    }

    fn enum_has_variant(&self, args: &DotAccessResolutionArgs) -> bool {
        let Type::Nominal { id, .. } = self.store.unaliased(&args.deref_ty).into_type() else {
            return false;
        };
        self.store
            .variant_of(id.as_str(), args.member_name)
            .is_some()
    }

    fn normalize_receiver(&self, expression: Expression) -> Expression {
        let Expression::DotAccess {
            id,
            expression: receiver,
            member,
            ty,
            span,
            resolution,
        } = expression
        else {
            return expression;
        };
        let receiver = match *receiver {
            Expression::Unary {
                operator: UnaryOperator::Deref,
                expression: operand,
                ..
            } if matches!(
                resolution,
                DotAccessResolution::StructField { .. }
                    | DotAccessResolution::TupleStructField { .. }
            ) && self.is_single_reference(&operand.get_type()) =>
            {
                operand
            }
            Expression::Reference {
                expression: operand,
                ..
            } if !resolution.reads_receiver() => operand,
            receiver => receiver.into(),
        };
        Expression::DotAccess {
            id,
            expression: receiver,
            member,
            ty,
            span,
            resolution,
        }
    }

    fn is_single_reference(&self, ty: &Type) -> bool {
        let ty = self.normalize_aliased_ref(ty.resolve_in(&self.env));
        ty.is_ref()
            && !ty.inner().is_some_and(|inner| {
                self.normalize_aliased_ref(inner.resolve_in(&self.env))
                    .is_ref()
            })
    }

    /// Whether a type's owning package is foreign (not current, prelude, or Go stdlib).
    /// Used to gate cross-package visibility checks on methods.
    pub(super) fn is_foreign_type(&self, type_id: &str) -> bool {
        let store = self.store;
        let type_package = store.package_for_qualified_name(type_id).unwrap_or(type_id);
        type_package != self.cursor.package_id()
            && type_package != PRELUDE_PACKAGE_ID
            && !is_go_import(type_package)
    }

    /// As the base of a member access, a type names itself, not its constructor.
    pub(super) fn type_named_as_base(&self, definition: &Definition) -> Option<Type> {
        (self.is_dot_access_base() && definition.is_type_definition())
            .then(|| definition.ty.clone())
    }

    pub(super) fn is_type_level_receiver(&self, expression: &Expression) -> bool {
        let store = self.store;
        let names_a_type = |definition: &Definition| {
            definition.is_type_definition()
                || matches!(definition.body, DefinitionBody::Interface { .. })
        };
        match expression {
            Expression::Identifier {
                resolution: IdentifierResolution::Definition { name: qname, .. },
                ..
            } => store.get_definition(qname).is_some_and(names_a_type),
            Expression::DotAccess {
                expression: inner,
                member,
                ..
            } => {
                let inner_ty = inner.get_type().shallow_resolve_in(&self.env);
                let Some(package_id) = inner_ty.as_import_namespace() else {
                    return false;
                };
                let qualified = Symbol::from_parts(package_id, member.as_str());
                store.get_definition(&qualified).is_some_and(names_a_type)
            }
            _ => false,
        }
    }

    pub(super) fn method_is_promoted(&self, deref_ty: &Type, member: &str) -> bool {
        let Type::Nominal { id, .. } = deref_ty.strip_refs() else {
            return false;
        };
        promotion::has_direct_embed(self.store, deref_ty)
            && !self
                .store
                .get_own_methods(id.as_str())
                .is_some_and(|methods| methods.contains_key(member))
    }

    fn get_available_member_names(&mut self, ty: &Type) -> Vec<String> {
        let store = self.store;
        let deref_ty = ty.strip_refs();
        let mut names = Vec::new();

        if let Type::Nominal { id, .. } = &deref_ty
            && let Some(fields) = store.fields_of(id)
        {
            names.extend(fields.iter().map(|f| f.name.to_string()));
        }

        let methods = self.get_all_methods(store, &deref_ty);
        names.extend(methods.keys().map(|k| k.to_string()));

        names
    }

    fn compute_unwrap_hint(
        &mut self,
        ty: &Type,
        member: &str,
    ) -> Option<diagnostics::infer::UnwrapHint> {
        let wrapper = if ty.is_option() {
            diagnostics::infer::UnwrapWrapper::Option
        } else if ty.is_result() {
            diagnostics::infer::UnwrapWrapper::Result
        } else {
            return None;
        };

        let inner = ty.inner()?.strip_refs();
        if self.has_member(&inner, member) {
            Some(diagnostics::infer::UnwrapHint {
                wrapper,
                inner_ty: inner,
            })
        } else {
            None
        }
    }

    fn has_member(&mut self, ty: &Type, member: &str) -> bool {
        let store = self.store;
        let deref_ty = ty.strip_refs();

        if let Type::Nominal { id, .. } = &deref_ty
            && let Some(fields) = store.fields_of(id)
            && fields.iter().any(|f| f.name == member)
        {
            return true;
        }

        self.method_of_type(store, &deref_ty, member).is_some()
    }

    fn method_shadows_struct_field(&self, args: &DotAccessResolutionArgs) -> bool {
        let store = self.store;
        let resolved = store.unaliased(&args.deref_ty).into_type();
        let Type::Nominal { id, .. } = &resolved else {
            return false;
        };
        let Some(Definition {
            body: DefinitionBody::Struct { fields, .. },
            ..
        }) = store.get_definition(id)
        else {
            return false;
        };
        fields.iter().any(|field| field.name == args.member_name)
            && store.get_method(id, args.member_name).is_some()
    }

    fn as_struct_field(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let store = self.store;
        let Type::Nominal {
            id: qualified_name, ..
        } = &args.deref_ty
        else {
            return None;
        };
        let resolved_struct_ty = store.unaliased(&args.deref_ty).into_type();
        let Type::Nominal {
            id: struct_name, ..
        } = &resolved_struct_ty
        else {
            return None;
        };
        let struct_name = struct_name.clone();

        let Some(Definition {
            ty: struct_type,
            body:
                DefinitionBody::Struct {
                    fields: struct_fields,
                    generics,
                    ..
                },
            ..
        }) = store.get_definition(&struct_name)
        else {
            return None;
        };

        let struct_kind = struct_fields.kind();
        let struct_type = struct_type.clone();
        let is_newtype =
            struct_kind == StructKind::Tuple && struct_fields.len() == 1 && generics.is_empty();

        let field_name = if struct_kind == StructKind::Tuple {
            if let Ok(index) = args.member_name.parse::<usize>() {
                tuple_field_name(index).to_string()
            } else {
                args.member_name.to_string()
            }
        } else {
            args.member_name.to_string()
        };

        let (index, field) = struct_fields
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == field_name)?;

        self.mark_component_grant(args.expression, args.expression_ty, &field.ty);
        let field_type = self.granted_field_type(&struct_name, &field.ty, args.expression_ty);
        let field_is_pub = field.visibility.is_public();

        self.facts.add_usage(*args.span, field.name_span);

        let struct_package = store
            .package_for_qualified_name(&struct_name)
            .unwrap_or(&struct_name);
        let is_cross_package = struct_package != self.cursor.package_id();

        if is_cross_package && !field_is_pub {
            self.sink.push(diagnostics::infer::private_field_access(
                args.member_name,
                qualified_name,
                struct_package,
                *args.span,
            ));
        }

        let (struct_ty, map) = self.instantiate(&struct_type);
        let field_ty = substitute(&field_type, &map);
        self.record_field_selection(FieldKey::Access(args.id), &field.ty, &struct_ty);

        self.unify(&args.deref_ty.shallow_demoted(), &struct_ty, args.span);
        self.unify(args.expected_ty, &field_ty, args.span);

        let is_exported = field_is_pub || is_cross_package;
        let resolution = if struct_kind == StructKind::Tuple {
            DotAccessResolution::TupleStructField { index, is_newtype }
        } else {
            DotAccessResolution::StructField {
                is_exported,
                declaring_type: None,
            }
        };

        Some(args.build_dot_access(field_ty, resolution))
    }

    fn as_promoted_field(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let store = self.store;
        let Type::Nominal {
            id: qualified_name, ..
        } = &args.deref_ty
        else {
            return None;
        };
        if !promotion::has_direct_embed(store, &args.deref_ty) {
            return None;
        }

        let Resolution::Found(member) =
            promotion::resolve_selector(store, &args.deref_ty, args.member_name)
        else {
            return None;
        };
        let MemberKind::Field {
            ty: field_ty,
            visibility,
        } = member.kind
        else {
            return None;
        };
        self.mark_component_grant(args.expression, args.expression_ty, &field_ty);
        let member_field_ty = field_ty.clone();
        let field_ty =
            self.granted_field_type(&member.declaring_type, &field_ty, args.expression_ty);

        let declared_field = store
            .fields_of(member.declaring_type.as_str())
            .and_then(|fields| fields.iter().find(|f| f.name == args.member_name));
        self.record_field_selection(
            FieldKey::Access(args.id),
            declared_field.map_or(&member_field_ty, |field| &field.ty),
            &member.declaring_instance,
        );
        if let Some(field) = declared_field {
            self.facts.add_usage(*args.span, field.name_span);
        }

        // Go names the field where it is declared, not at the receiver.
        let emits_exported_name = match declared_field {
            Some(field) => {
                let forces_export = store
                    .get_definition(&member.declaring_type)
                    .is_some_and(Definition::is_serialized);
                go_names::struct_field_is_exported(field, forces_export)
            }
            None => visibility.is_public(),
        };

        let declaring_package = store
            .package_for_qualified_name(member.declaring_type.as_str())
            .unwrap_or_else(|| member.declaring_type.as_str());
        let is_cross_package = declaring_package != self.cursor.package_id();
        if is_cross_package && !visibility.is_public() {
            self.sink.push(diagnostics::infer::private_field_access(
                args.member_name,
                qualified_name.as_str(),
                declaring_package,
                *args.span,
            ));
        }

        self.unify(args.expected_ty, &field_ty, args.span);

        Some(args.build_dot_access(
            field_ty,
            DotAccessResolution::StructField {
                is_exported: emits_exported_name || is_cross_package,
                declaring_type: Some(member.declaring_type),
            },
        ))
    }

    fn as_tuple_element(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let index: usize = args.member_name.parse().ok()?;

        let peeled = self.store.unaliased(&args.deref_ty).into_type();
        let Type::Tuple(elements) = &peeled else {
            return None;
        };

        if index >= elements.len() {
            return None;
        }

        let element_ty = elements[index].clone();
        self.unify(args.expected_ty, &element_ty, args.span);

        Some(args.build_dot_access(element_ty, DotAccessResolution::TupleElement { index }))
    }

    fn as_package_member(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let store = self.store;
        let type_name = args.deref_ty.namespace_name()?;
        let namespace_id = args.deref_ty.as_import_namespace();

        // Look up by type-derived name first (works for non-aliased imports).
        // For aliased imports (e.g. `import u "utils"`), the map key is "u" but
        // the type name is "utils", so fall back to matching by import package id.
        let package_id = self
            .imports
            .namespace(type_name)
            .filter(|package_id| {
                namespace_id.is_none_or(|namespace_id| *package_id == namespace_id)
            })
            .or_else(|| {
                let package_id = namespace_id?;
                self.imports
                    .namespaces()
                    .find(|imported_package_id| *imported_package_id == package_id)
            })?;
        let package_id = package_id.to_string();
        let display_package = loader::import_display_name(type_name);
        let package_ty = Type::ImportNamespace(package_id.clone().into());

        let resolved_definition = Symbol::from_parts(&package_id, args.member_name);
        let Some(definition) = store
            .get_package(&package_id)
            .and_then(|package| package.definitions.get(resolved_definition.as_str()))
            .filter(|definition| {
                definition.visibility.is_public() && !store.is_test_definition(definition)
            })
        else {
            let reported = if store.uninferred_package_may_export(&package_id, args.member_name) {
                let reported = self
                    .sink
                    .delay_error("a member of a package that was not inferred has no diagnostic");
                self.unify(args.expected_ty, &Type::Error(reported), args.span);
                reported
            } else if let Some(reason) = store.unsupported_go_symbol(&package_id, args.member_name)
            {
                self.sink.report(diagnostics::infer::unsupported_go_symbol(
                    args.member_name,
                    go_import_default_name(&package_id),
                    reason,
                    *args.span,
                ))
            } else {
                self.sink
                    .report(diagnostics::infer::function_or_value_not_found_in_package(
                        args.member_name,
                        display_package,
                        *args.span,
                    ))
            };
            return Some(args.build_dot_access(
                Type::Error(reported),
                DotAccessResolution::PackageMember {
                    definition: None,
                    instantiation: SubstitutionMap::default(),
                },
            ));
        };
        let member_type = self
            .type_named_as_base(definition)
            .unwrap_or_else(|| self.resolve_definition_value_type(store, definition));

        if let Some(definition_span) = self.get_definition_name_span(store, &resolved_definition) {
            self.facts.add_usage(*args.span, definition_span);
        }

        self.check_package_member_in_value_position(
            store,
            &resolved_definition,
            &member_type,
            display_package,
            args,
        );

        let (package_ty, _) = self.instantiate(&package_ty);
        let (member_ty, instantiation) = self.instantiate(&member_type);

        let expected = args.expected_ty.resolve_in(&self.env);
        if !self.is_callee_context()
            && !self.is_dot_access_base()
            && (expected.is_variable() || expected.is_unknown())
        {
            self.function_values_without_context.insert(*args.span);
        }

        self.unify(&args.deref_ty, &package_ty, args.span);
        self.unify(args.expected_ty, &member_ty, args.span);

        Some(args.build_dot_access(
            member_ty,
            DotAccessResolution::PackageMember {
                definition: Some(resolved_definition),
                instantiation,
            },
        ))
    }

    /// Rejects package members used in value position rather than called or used as a type.
    fn check_package_member_in_value_position(
        &mut self,
        store: &Store,
        resolved_definition: &Symbol,
        member_type: &Type,
        display_package: &str,
        args: &DotAccessResolutionArgs,
    ) {
        if self.is_callee_context() || self.is_dot_access_base() {
            return;
        }
        let display_name = format!("{}.{}", display_package, args.member_name);

        if let Some(definition) = store.get_definition(resolved_definition) {
            match &definition.body {
                DefinitionBody::Struct {
                    fields: StructFields::Tuple(_),
                    ..
                } => {
                    self.sink.push(diagnostics::infer::native_constructor_value(
                        &display_name,
                        *args.span,
                    ));
                }
                DefinitionBody::Struct {
                    fields: StructFields::Record(_),
                    ..
                } => {
                    self.sink.push(diagnostics::infer::record_struct_value(
                        &display_name,
                        *args.span,
                    ));
                }
                DefinitionBody::Enum { .. } => {
                    if !self.is_let_binding_rhs() {
                        self.sink
                            .push(diagnostics::infer::namespace_alias_used_as_value(
                                *args.span,
                            ));
                    }
                }
                DefinitionBody::TypeAlias { .. } => {
                    let diagnostic = match store.deep_struct_kind(definition.ty.unwrap_forall()) {
                        Some(StructKind::Record) => {
                            diagnostics::infer::record_struct_value(&display_name, *args.span)
                        }
                        Some(StructKind::Tuple) => {
                            diagnostics::infer::native_constructor_value(&display_name, *args.span)
                        }
                        None => diagnostics::infer::type_used_as_value(&display_name, *args.span),
                    };
                    self.sink.push(diagnostic);
                }
                DefinitionBody::Interface { .. } => {
                    self.sink.push(diagnostics::infer::type_used_as_value(
                        &display_name,
                        *args.span,
                    ));
                }
                _ => {}
            }
        }

        let phantom = phantom_type_params(member_type);
        if !phantom.is_empty() {
            self.sink
                .push(diagnostics::infer::uninferable_generic_reference(
                    &display_name,
                    &phantom,
                    *args.span,
                ));
        }
    }

    fn as_enum_variant(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let store = self.store;
        let Type::Nominal { id, .. } = store.unaliased(&args.deref_ty).into_type() else {
            return None;
        };

        let definition = store.get_definition(&id)?;

        let is_enum_variant = match &definition.body {
            DefinitionBody::Enum { variants, .. } => variants.contains_name(args.member_name),
            _ => return None,
        };

        if !is_enum_variant {
            return None;
        }

        let variant_qualified_name = id.with_segment(args.member_name);
        let variant_definition = store.get_definition(&variant_qualified_name)?;

        let Definition {
            ty: variant_ty,
            visibility,
            name_span,
            body: DefinitionBody::Value { .. },
            ..
        } = variant_definition
        else {
            return None;
        };

        let is_foreign = self.is_foreign_type(&id);
        if is_foreign && !visibility.is_public() {
            return None;
        }

        let name_span = *name_span;
        let variant_ty = variant_ty.clone();
        if let Some(definition_span) = name_span {
            self.facts.add_usage(*args.span, definition_span);
        }

        let (variant_ty, instantiation) = self.instantiate(&variant_ty);
        self.unify(args.expected_ty, &variant_ty, args.span);
        Some(args.build_dot_access(
            variant_ty,
            DotAccessResolution::EnumVariant {
                definition: variant_qualified_name,
                instantiation,
            },
        ))
    }
}
