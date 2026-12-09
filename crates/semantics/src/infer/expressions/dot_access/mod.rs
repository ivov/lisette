use crate::infer::expressions::primitives::references::{ReferenceKind, into_reference_operand};
use crate::task::EnvResolve;
use diagnostics::infer;
use ecow::EcoString;
use syntax::ast::{Expression, ExpressionId, IdentifierResolution, Span, UnaryOperator};
use syntax::package_id::{PRELUDE_PACKAGE_ID, is_go_import};
use syntax::program::{Definition, DefinitionBody};
use syntax::resolution::{DotAccessResolution, NativeTypeKind};
use syntax::types::{Symbol, Type, TypeKind, TypeScheme};

use crate::infer::core::context::InferCtx;
use crate::types::promotion::{self, SelectorResolution};

mod members;

enum DotAccessBase {
    Module,
    Type,
    Value,
}

pub(super) struct DotAccess<'a> {
    id: ExpressionId,
    pub(super) expression: &'a Expression,
    pub(super) expression_ty: &'a Type,
    pub(super) deref_ty: Type,
    pub(super) member_name: &'a str,
    pub(super) span: &'a Span,
    pub(super) member_span: Span,
    expected_ty: &'a Type,
    expects_unknown_value: bool,
}

impl DotAccess<'_> {
    pub(super) fn build_dot_access(&self, ty: Type, resolution: DotAccessResolution) -> Expression {
        Expression::DotAccess {
            id: self.id,
            expression: self.expression.clone().into(),
            member: self.member_name.into(),
            ty,
            span: *self.span,
            member_span: self.member_span,
            resolution,
        }
    }
}

impl<'a> InferCtx<'a> {
    pub(super) fn record_member_use(&mut self, args: &DotAccess<'_>, definition_span: Span) {
        self.facts.add_usage(args.member_span, definition_span);
    }

    pub(super) fn unify_member_expectation(&mut self, args: &DotAccess<'_>, method_ty: &Type) {
        if !self.is_callee_context()
            && !self.is_type_level_receiver(args.expression)
            && NativeTypeKind::from_type(&args.expression_ty.receiver_shape()).is_some()
        {
            let reported = self
                .sink
                .delay_error("a native method value has no diagnostic");
            self.unify(args.expected_ty, &Type::error(reported), args.span);
        } else {
            self.unify(args.expected_ty, method_ty, args.span);
        }
    }

    pub(super) fn infer_dot_access(
        &mut self,
        expression: Box<Expression>,
        member: EcoString,
        span: Span,
        member_span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let expression_ty = self.new_type_var();
        let new_expression = self.infer_dot_access_receiver(expression, &expression_ty);
        let resolved_expression_ty = expression_ty.resolve_in(&self.env);

        let deref_ty = resolved_expression_ty.strip_refs();
        let expects_unknown_value =
            !self.is_callee_context() && !self.is_assignment_target_context() && {
                let expected = expected_ty.resolve_in(&self.env);
                expected.is_variable() || expected.is_unknown()
            };

        let args = DotAccess {
            id: self.fresh_expression_id(),
            expression: &new_expression,
            expression_ty: &resolved_expression_ty,
            deref_ty,
            member_name: &member,
            span: &span,
            member_span,
            expected_ty,
            expects_unknown_value,
        };

        if let TypeKind::Error(reported) = args.deref_ty.kind() {
            self.unify(expected_ty, &Type::error(*reported), &span);
            return args.build_dot_access(Type::error(*reported), DotAccessResolution::Unresolved);
        }

        if resolved_expression_ty.is_variable() {
            let reported = self
                .sink
                .report(infer::unresolved_receiver_type(&member, span));
            self.unify(expected_ty, &Type::error(reported), &span);
            return args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved);
        }

        let resolved = match self.dot_access_base(&args) {
            DotAccessBase::Module => self.as_package_member(&args),
            DotAccessBase::Type => self
                .as_enum_variant(&args)
                .or_else(|| self.as_instance_method(&args))
                .or_else(|| self.as_static_method(&args))
                .or_else(|| self.as_struct_field(&args))
                .or_else(|| self.as_promoted_field(&args))
                .or_else(|| self.as_tuple_element(&args)),
            DotAccessBase::Value => {
                if let Some(rejected) = self.reject_variant_through_value(&args) {
                    return rejected;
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
            return self.finish_resolved_member(&args, expression);
        }
        self.report_unresolved_member(&args)
    }

    fn infer_dot_access_receiver(
        &mut self,
        expression: Box<Expression>,
        expression_ty: &Type,
    ) -> Expression {
        if !(expression.is_reference_receiver()
            || (self.is_callee_context() && expression.is_fresh_reference()))
        {
            return self
                .with_dot_access_base(|state| state.infer_expression(*expression, expression_ty));
        }
        let (operand, reference_span) = into_reference_operand(*expression);
        let checked = self.check_reference(operand, reference_span);
        if let ReferenceKind::Fresh(_) = checked.kind
            && !self.is_type_level_receiver(&checked.operand)
        {
            let operand_ty = checked.operand_ty.clone();
            let (receiver, witnesses) =
                self.selecting_witnesses(|this| this.take_reference_operand(checked));
            self.unify(expression_ty, &operand_ty, &reference_span);
            self.record_value_use(&receiver, expression_ty, witnesses);
            receiver
        } else {
            self.finish_reference_recorded(checked, reference_span, expression_ty)
        }
    }

    fn reject_variant_through_value(&mut self, args: &DotAccess<'_>) -> Option<Expression> {
        if !self.enum_has_variant(args) {
            return None;
        }
        let enum_name = args
            .deref_ty
            .display_name()
            .map(|name| name.to_string())
            .unwrap_or_default();
        let reported = self.sink.report(infer::variant_through_value(
            &enum_name,
            args.member_name,
            *args.span,
        ));
        self.unify(args.expected_ty, &Type::error(reported), args.span);
        Some(args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved))
    }

    fn finish_resolved_member(
        &mut self,
        args: &DotAccess<'_>,
        expression: Expression,
    ) -> Expression {
        self.require_unadapted_value(args.expression);
        let member = args.member_name;
        let span = *args.span;
        if matches!(&expression, Expression::DotAccess { resolution, .. } if resolution.is_field_read())
            && self.is_type_level_receiver(args.expression)
        {
            self.sink.push(infer::type_used_as_value(
                &args.expression.as_dotted_path().unwrap_or_default(),
                args.expression.get_span(),
            ));
        }
        let extra_refs = args.expression_ty.ref_depth().saturating_sub(1);
        if extra_refs > 0
            && matches!(&expression, Expression::DotAccess { resolution, .. } if resolution.is_field_read())
        {
            self.sink.push(infer::field_through_nested_ref(
                args.expression.as_dotted_path().as_deref(),
                extra_refs,
                member,
                span,
            ));
        }
        if matches!(member, "append" | "reserve")
            && args.expression_ty.is_ref()
            && args.deref_ty.is_slice()
        {
            self.sink.push(infer::ref_slice_growth(member, span));
        }
        if matches!(member, "equals" | "contains") && self.is_callee_context() {
            self.check_container_equatable(&args.deref_ty, args.expression.get_span());
        }
        if let Expression::DotAccess { resolution, .. } = &expression
            && resolution.is_type_member()
        {
            self.check_type_member_value(args, &expression);
            return self.normalize_receiver(expression);
        }
        if !self.is_callee_context()
            && expression.get_type().resolve_in(&self.env).is_function()
            && NativeTypeKind::from_type(&args.expression_ty.receiver_shape()).is_some()
        {
            let reported = self.sink.report(infer::native_method_value(
                member,
                infer::NativeMethodForm::Instance,
                span,
            ));
            if let TypeKind::Var { id, .. } = args.expected_ty.kind() {
                self.env.bind(*id, Type::error(reported));
            }
            return args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved);
        }
        self.normalize_receiver(expression)
    }

    fn check_type_member_value(&mut self, args: &DotAccess<'_>, expression: &Expression) {
        let Expression::DotAccess { resolution, ty, .. } = expression else {
            return;
        };
        let store = self.store;
        if !self.skips_value_reference_checks()
            && let Some(declared) = resolution
                .callee_name()
                .and_then(|name| store.callee_type(&name))
            && let Some(instantiation) = resolution.instantiation()
        {
            self.check_type_member_reference(
                declared,
                instantiation,
                (args.expression, args.member_name),
                *args.span,
            );
        }
        if args.expects_unknown_value {
            self.record_function_value_obligations(args.member_name, ty, *args.span);
        }
        if let DotAccessResolution::EnumVariant { definition, .. } = resolution
            && let Some((enum_id, _)) = definition.as_str().rsplit_once('.')
        {
            let resolved = ty.resolve_in(&self.env);
            let constructed = resolved.get_function_ret().unwrap_or(&resolved);
            self.record_construction_obligations(enum_id, constructed, None, *args.span);
        }
    }

    fn report_unresolved_member(&mut self, args: &DotAccess<'_>) -> Expression {
        let member = args.member_name;
        let span = *args.span;
        if promotion::has_direct_embed(self.store, &args.deref_ty)
            && let SelectorResolution::Ambiguous { sources } =
                promotion::resolve_selector(self.store, &args.deref_ty, member)
        {
            let names: Vec<String> = sources
                .iter()
                .map(|s| s.last_segment().to_string())
                .collect();
            let reported = self.sink.report(infer::ambiguous_selector(
                &args.deref_ty,
                member,
                &names,
                span,
            ));

            self.unify(args.expected_ty, &Type::error(reported), &span);
            return args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved);
        }

        if let Some((path, embedded_ty)) =
            promotion::unpromoted_method_path(self.store, &args.deref_ty, member)
            && self.receiver_accepts(&embedded_ty, member, span)
        {
            let reported = self.sink.report(infer::method_not_promoted(
                &args.deref_ty,
                member,
                &embedded_ty,
                &path.join("."),
                span,
            ));
            self.unify(args.expected_ty, &Type::error(reported), &span);
            return args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved);
        }

        let display_ty = args.expression_ty;
        if let TypeKind::Tuple(elements) = display_ty.kind()
            && display_ty.is_value_and_bool()
            && self.has_member(&Type::option_of(elements[0].clone()), member)
        {
            let reported = self.sink.report(infer::option_member_on_value_and_bool(
                display_ty, member, span,
            ));
            return args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved);
        }
        let available_members = self.get_available_member_names(args.expression_ty);
        let unwrap_hint = self.compute_unwrap_hint(display_ty, member);
        let reported = self.sink.report(infer::member_not_found(
            display_ty,
            member,
            span,
            if available_members.is_empty() {
                None
            } else {
                Some(&available_members)
            },
            unwrap_hint,
            self.is_callee_context(),
        ));

        args.build_dot_access(Type::error(reported), DotAccessResolution::Unresolved)
    }

    fn dot_access_base(&self, args: &DotAccess) -> DotAccessBase {
        if args.deref_ty.as_import_namespace().is_some() {
            DotAccessBase::Module
        } else if self.is_type_level_receiver(args.expression) {
            DotAccessBase::Type
        } else {
            DotAccessBase::Value
        }
    }

    fn enum_has_variant(&self, args: &DotAccess) -> bool {
        let TypeKind::Nominal { id, .. } = args.deref_ty.clone().into_kind() else {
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
            member_span,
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
            member_span,
            resolution,
        }
    }

    fn is_single_reference(&self, ty: &Type) -> bool {
        let ty = &ty.resolve_in(&self.env);
        ty.is_ref()
            && !ty
                .inner()
                .is_some_and(|inner| inner.resolve_in(&self.env).is_ref())
    }

    pub(super) fn other_package<'n>(&self, qualified_name: &'n str) -> Option<&'n str>
    where
        'a: 'n,
    {
        let package = self
            .store
            .package_for_qualified_name(qualified_name)
            .unwrap_or(qualified_name);
        (package != self.cursor.package_id()).then_some(package)
    }

    pub(super) fn is_other_lisette_package_type(&self, type_id: &str) -> bool {
        self.other_package(type_id)
            .is_some_and(|package| package != PRELUDE_PACKAGE_ID && !is_go_import(package))
    }

    pub(super) fn method_is_exported(&self, owner: &str, member_name: &str) -> bool {
        self.other_package(owner).is_some()
            || self
                .store
                .get_method(owner, member_name)
                .is_some_and(|method| method.visibility.is_public())
    }

    pub(super) fn type_named_as_base(&self, definition: &Definition) -> Option<TypeScheme> {
        (self.is_dot_access_base() && definition.is_type_definition())
            .then(|| definition.ty.clone())
    }

    pub(crate) fn is_type_level_receiver(&self, expression: &Expression) -> bool {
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
        let TypeKind::Nominal { id, .. } = deref_ty.strip_refs().into_kind() else {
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

        if let TypeKind::Nominal { id, .. } = deref_ty.kind()
            && let Some(fields) = store.fields_of(id)
        {
            names.extend(fields.iter().map(|f| f.name.to_string()));
        }

        let methods = self.get_all_methods(store, &deref_ty);
        names.extend(methods.keys().map(|k| k.to_string()));

        names
    }

    fn compute_unwrap_hint(&mut self, ty: &Type, member: &str) -> Option<infer::UnwrapHint> {
        let wrapper = if ty.is_option() {
            infer::UnwrapWrapper::Option
        } else if ty.is_result() {
            infer::UnwrapWrapper::Result
        } else {
            return None;
        };

        let inner = ty.inner()?.strip_refs();
        if self.has_member(&inner, member) {
            Some(infer::UnwrapHint {
                wrapper,
                inner_ty: inner,
            })
        } else {
            None
        }
    }

    fn receiver_accepts(&mut self, ty: &Type, member: &str, span: Span) -> bool {
        let Some(method) = self.store.get_method_for_type(ty, member) else {
            return false;
        };
        self.with_rollback(|this| {
            let (method_ty, _) = this.instantiate(&method.ty);
            let TypeKind::Function(function) = method_ty.kind() else {
                return false;
            };
            function.params.first().is_some_and(|receiver| {
                this.try_unify(&receiver.ty.strip_refs(), ty, &span).is_ok()
            })
        })
    }

    fn has_member(&mut self, ty: &Type, member: &str) -> bool {
        let store = self.store;
        let deref_ty = ty.strip_refs();

        if let TypeKind::Nominal { id, .. } = deref_ty.kind()
            && let Some(fields) = store.fields_of(id)
            && fields.iter().any(|f| f.name == member)
        {
            return true;
        }

        self.method_of_type(store, &deref_ty, member).is_some()
    }

    fn method_shadows_struct_field(&self, args: &DotAccess) -> bool {
        let store = self.store;
        let resolved = args.deref_ty.clone();
        let TypeKind::Nominal { id, .. } = resolved.kind() else {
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
}
