use crate::Planner;
use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::queries::reads_value_member;
use crate::lookup::facts::value_layout::{FunctionLayout, ValueLayout};
use crate::lookup::state::bindings::BindingValue;
use crate::lowering::abi::coercion_plan::{CoercionPlan, LayoutChange};
use crate::lowering::abi::go_result_wrapping::NilGuard;
use crate::lowering::abi::layout_change::OptionSlot;
use crate::lowering::definitions::interface_adapter::MethodUse;
use crate::lowering::expressions::access::dot_access_site::DotAccessSite;
use crate::lowering::planner::queries::PlannerQueries;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::Statement;
use crate::target::ir::local::GoIdentifier;
use crate::target::ir::values::{GoExpression, Stability};
use crate::target::names::go_name::{self, GoExport, MemberSpelling};
use crate::target::names::packages::PackageUse;
use crate::target::types::return_abi::CallableReturnAbi;
use syntax::ast::Expression;
use syntax::constant::evaluation;
use syntax::package_id::is_go_import;
use syntax::program::DefinitionBody;
use syntax::program::SlotOrigin;
use syntax::resolution::{CalleeName, DotAccessResolution, ReceiverCoercion};
use syntax::types::{Symbol, Type, TypeKind};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NullableField {
    WrapInOption,
    Raw,
}

impl Planner<'_> {
    pub(in crate::lowering) fn plan_dot_access(
        &mut self,
        dot_access: DotAccessSite<'_>,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        self.plan_dot_access_with(dot_access, ctx, NullableField::WrapInOption)
    }

    pub(in crate::lowering) fn plan_raw_nullable_field(
        &mut self,
        dot_access: DotAccessSite<'_>,
    ) -> ValuePlan {
        self.plan_dot_access_with(dot_access, ExpressionContext::value(), NullableField::Raw)
    }

    fn plan_dot_access_with(
        &mut self,
        site: DotAccessSite<'_>,
        ctx: ExpressionContext<'_>,
        nullable: NullableField,
    ) -> ValuePlan {
        let dot_access = site.expression;
        let expression = site.receiver;
        let resolution = site.resolution;

        let method_use = if ctx.is_callee() {
            MethodUse::Call
        } else {
            MethodUse::Value
        };
        let spelling = self.queries().member_spelling(dot_access, method_use);

        if let Some(plan) = self.plan_pre_receiver_dot(site, spelling, ctx) {
            return plan;
        }

        let expression_ty = expression.get_type();
        if let Some(component) = self.queries().tuple_component_read(expression, resolution) {
            return self.plan_tuple_component_read(site, component, nullable, ctx);
        }

        let (package, base_plan) = self.plan_member_base(site, &expression_ty, ctx);
        let stability =
            dot_member_stability(&self.facts, site, &expression_ty, base_plan.stability());

        let (mut setup, base) = base_plan.into_parts();
        if let Some(member_access) = self.queries().try_plan_tuple_member_dot(&base, site) {
            if let Some(wrapped) = self.try_plan_nullable_field_access(
                &mut setup,
                site,
                member_access.clone(),
                nullable,
                ctx,
            ) {
                return ValuePlan::computed(setup, wrapped);
            }
            return ValuePlan::computed(setup, member_access).with_stability(stability);
        }

        let selector = self.member_selector(site, package, base, &expression_ty, spelling);

        if let Some(wrapped) =
            self.try_plan_nullable_field_access(&mut setup, site, selector.clone(), nullable, ctx)
        {
            return ValuePlan::computed(setup, wrapped);
        }
        let expression =
            self.finish_member_selector(&mut setup, site, &expression_ty, selector, ctx);
        ValuePlan::computed(setup, expression).with_stability(stability)
    }

    fn finish_member_selector(
        &mut self,
        setup: &mut Vec<Statement>,
        site: DotAccessSite<'_>,
        expression_ty: &Type,
        selector: GoExpression,
        ctx: ExpressionContext<'_>,
    ) -> GoExpression {
        let expression = self.queries().append_cross_package_type_args(
            selector,
            site.expression,
            expression_ty,
            ctx,
        );
        let expression = if let Some(package) = expression_ty.as_import_namespace()
            && go_constant_exceeds_int(&self.facts, package, site.resolution, site.ty)
        {
            GoExpression::conversion(self.queries().go_type(site.ty), expression)
        } else {
            expression
        };

        match self
            .queries()
            .prelude_receiver_method_layouts(site.expression)
        {
            Some((source, target)) => {
                self.plan_function_layout_change(setup, expression, &source, &target)
            }
            None => expression,
        }
    }

    fn member_selector(
        &self,
        site: DotAccessSite<'_>,
        package: Option<PackageUse>,
        base: GoExpression,
        expression_ty: &Type,
        spelling: MemberSpelling,
    ) -> GoExpression {
        let field = self.facts.dot_member_go_name(
            site.receiver,
            expression_ty,
            site.member,
            site.resolution,
            spelling,
        );
        match package {
            Some(package) => GoExpression::qualified(package, field),
            None if site.resolution.is_field_read() => {
                self.facts.field_access(base, expression_ty, field)
            }
            None => GoExpression::selector(base, field),
        }
    }

    fn plan_pre_receiver_dot(
        &self,
        site: DotAccessSite<'_>,
        spelling: MemberSpelling,
        ctx: ExpressionContext<'_>,
    ) -> Option<ValuePlan> {
        let expression =
            self.queries()
                .try_plan_pre_receiver_dot(site.expression, spelling, ctx)?;
        let plan = ValuePlan::computed(Vec::new(), expression);
        if matches!(site.resolution, DotAccessResolution::EnumVariant { .. }) {
            return Some(plan.with_stability(Stability::Fixed));
        }
        Some(plan)
    }

    fn plan_member_base(
        &mut self,
        site: DotAccessSite<'_>,
        expression_ty: &Type,
        ctx: ExpressionContext<'_>,
    ) -> (Option<PackageUse>, ValuePlan) {
        let package = expression_ty
            .as_import_namespace()
            .map(|package| self.queries().package_use_for_package(package));
        let base_plan = match &package {
            Some(package) => ValuePlan::captured(
                Vec::new(),
                GoIdentifier::external(package.qualifier().to_string()),
            ),
            None => {
                let coercion = self.facts.dot_receiver_coercion(site.receiver, site.member);
                self.plan_coerced_expression(site.receiver, coercion, ctx)
            }
        };
        (package, base_plan)
    }

    fn plan_tuple_component_read(
        &mut self,
        site: DotAccessSite<'_>,
        component: GoIdentifier,
        nullable: NullableField,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        let mut setup = Vec::new();
        if let Some(wrapped) = self.try_plan_nullable_field_access(
            &mut setup,
            site,
            GoExpression::identifier(component.clone()),
            nullable,
            ctx,
        ) {
            return ValuePlan::computed(setup, wrapped);
        }
        ValuePlan::captured(Vec::new(), component)
    }

    fn try_plan_nullable_field_access(
        &mut self,
        setup: &mut Vec<Statement>,
        site: DotAccessSite<'_>,
        value: GoExpression,
        nullable: NullableField,
        ctx: ExpressionContext<'_>,
    ) -> Option<GoExpression> {
        if nullable == NullableField::Raw {
            return None;
        }
        let dot_access = site.expression;
        let expression = site.receiver;
        let result_ty = site.ty;

        let expression_ty = &expression.get_type();
        let callee = ctx.is_callee();
        let source_layout = self.facts.field_slot_layout(
            expression_ty,
            self.facts.checked(dot_access).field_selection(),
            site.slot(),
            result_ty,
        )?;

        let target_layout = self.facts.value_layout(result_ty, SlotOrigin::Lisette);
        if callee
            && let (
                ValueLayout::Function { layout: source, .. },
                ValueLayout::Function { layout: target, .. },
            ) = (&source_layout, &target_layout)
            && source.return_abi() == CallableReturnAbi::Value
            && target.return_abi() == CallableReturnAbi::Void
            && source.same_parameter_representation(target)
        {
            return None;
        }
        let coercion = CoercionPlan::change(&self.queries(), &source_layout, &target_layout);
        if coercion.is_identity() {
            return None;
        }
        let raw_var = self.hoist_temp(setup, "raw", value);
        let (coercion_setup, coerced) = coercion.lower(self, GoExpression::identifier(raw_var));
        setup.extend(coercion_setup);
        Some(coerced)
    }

    #[expect(clippy::wildcard_enum_match_arm)]
    fn plan_coerced_expression(
        &mut self,
        expression: &Expression,
        coercion: Option<ReceiverCoercion>,
        ctx: ExpressionContext<'_>,
    ) -> ValuePlan {
        let elided_deref = expression
            .deref_inner()
            .filter(|inner| !inner.get_type().points_to_ref());
        let (operand, had_explicit_deref) = if let Some(inner) = elided_deref {
            (self.plan_operand(inner, ctx), true)
        } else {
            (self.plan_operand(expression, ctx), false)
        };
        let receiver = elided_deref.unwrap_or(expression);
        let receiver_ty = receiver.get_type();
        let needs_deref = receiver_ty.is_ref()
            && receiver_ty
                .inner()
                .is_some_and(|inner| inner.is_type_parameter());
        operand.map_expression(|setup, base| {
            if needs_deref {
                return GoExpression::dereference(base);
            }
            if coercion != Some(ReceiverCoercion::AutoAddress) || had_explicit_deref {
                return base;
            }
            match expression {
                Expression::Call { .. } => {
                    GoExpression::identifier(self.hoist_temp(setup, "ref", base))
                }
                Expression::StructCall { .. } => GoExpression::address_of(base),
                _ => base,
            }
        })
    }
}

fn dot_member_stability(
    facts: &EmitFacts<'_>,
    site: DotAccessSite<'_>,
    expression_ty: &Type,
    base_stability: Stability,
) -> Stability {
    let expression = site.receiver;
    let resolution = site.resolution;

    if expression_ty.as_import_namespace().is_some() && package_member_is_fixed(facts, resolution) {
        Stability::Fixed
    } else if reads_value_member(resolution, expression, expression_ty) {
        base_stability
    } else {
        Stability::Observable
    }
}

fn go_constant_exceeds_int(
    facts: &EmitFacts<'_>,
    package: &str,
    resolution: &DotAccessResolution,
    ty: &Type,
) -> bool {
    if !is_go_import(package) {
        return false;
    }
    let Some(definition) = resolution.defined_name() else {
        return false;
    };
    facts
        .definition(definition)
        .const_value()
        .and_then(|constant| constant.value())
        .is_some_and(|value| evaluation::converts_go_constant(&value, ty))
}

fn package_member_is_fixed(facts: &EmitFacts<'_>, resolution: &DotAccessResolution) -> bool {
    let Some(definition) = resolution.defined_name() else {
        return false;
    };
    let definition = facts.definition(definition);
    matches!(definition.body, DefinitionBody::Value { .. }) && !definition.is_variable()
}

impl PlannerQueries<'_, '_> {
    fn prelude_receiver_method_layouts(
        &self,
        expression: &Expression,
    ) -> Option<(FunctionLayout, FunctionLayout)> {
        let Expression::DotAccess {
            expression: receiver,
            resolution: DotAccessResolution::InstanceMethod { .. },
            ..
        } = expression
        else {
            return None;
        };

        let callee = self.resolve_callable_value(expression)?;
        if !callee.is_prelude_dispatch {
            return None;
        }
        self.facts.prelude_receiver_method_layouts(
            &receiver.get_type(),
            callee.declared_type()?.body.as_function_type()?,
            callee
                .instantiated
                .as_function_type()
                .expect("a callee must have a function type"),
            callee.function_layout(self.facts),
        )
    }

    fn tuple_component_read(
        &self,
        expression: &Expression,
        resolution: &DotAccessResolution,
    ) -> Option<GoIdentifier> {
        let DotAccessResolution::TupleElement { index } = *resolution else {
            return None;
        };
        let Expression::Identifier {
            value, resolution, ..
        } = expression
        else {
            return None;
        };

        let Some(BindingValue::TupleComponents(tuple)) = self
            .scope
            .resolve_identifier_with_resolution(value, resolution)
        else {
            return None;
        };

        tuple.names.get(index).cloned()
    }

    pub(in crate::lowering) fn try_plan_tuple_member_dot(
        &self,
        base: &GoExpression,
        site: DotAccessSite<'_>,
    ) -> Option<GoExpression> {
        let expression_ty = &site.receiver.get_type();
        match *site.resolution {
            DotAccessResolution::TupleElement { index } => {
                let field = go_name::tuple_field(index).to_string();
                Some(self.facts.field_access(base.clone(), expression_ty, field))
            }
            DotAccessResolution::TupleStructField { index, is_newtype } => {
                if is_newtype && let Some(cast) = self.try_plan_newtype_cast(site, base) {
                    return Some(cast);
                }
                Some(self.facts.field_access(
                    base.clone(),
                    expression_ty,
                    go_name::tuple_struct_field(index),
                ))
            }
            DotAccessResolution::Unresolved
            | DotAccessResolution::BuiltinConstructor
            | DotAccessResolution::StructField { .. }
            | DotAccessResolution::PackageMember { .. }
            | DotAccessResolution::EnumVariant { .. }
            | DotAccessResolution::InstanceMethod { .. }
            | DotAccessResolution::InstanceMethodValue { .. }
            | DotAccessResolution::StaticMethod { .. } => None,
        }
    }

    pub(in crate::lowering) fn nullable_field_guard(
        &self,
        site: DotAccessSite<'_>,
    ) -> Option<NilGuard> {
        let subject = site.expression;
        let expression = site.receiver;
        let result_ty = site.ty;

        let expression_ty = expression.get_type();
        let source_layout = self.facts.field_slot_layout(
            &expression_ty,
            self.facts.checked(subject).field_selection(),
            site.slot(),
            result_ty,
        )?;

        let target_layout = self.facts.value_layout(result_ty, SlotOrigin::Lisette);
        let CoercionPlan::Layout(LayoutChange::WrapNilOption {
            slot: OptionSlot::Value,
            payload,
            ..
        }) = CoercionPlan::change(self, &source_layout, &target_layout)
        else {
            return None;
        };
        if payload.changes_layout() {
            return None;
        }
        self.layout_nil_guard(&source_layout)
    }

    fn append_cross_package_type_args(
        &self,
        base_access: GoExpression,
        dot_access: &Expression,
        expression_ty: &Type,
        ctx: ExpressionContext<'_>,
    ) -> GoExpression {
        if ctx.is_callee() || expression_ty.as_import_namespace().is_none() {
            return base_access;
        }
        GoExpression::instantiation(base_access, self.format_value_type_args(dot_access))
    }

    fn try_plan_newtype_cast(
        &self,
        site: DotAccessSite<'_>,
        base: &GoExpression,
    ) -> Option<GoExpression> {
        let expression_ty = &site.receiver.get_type();
        let field_ty = self.facts.newtype_field_type(expression_ty)?;
        let go_type = self
            .facts
            .field_slot_layout(
                expression_ty,
                self.facts.checked(site.expression).field_selection(),
                site.slot(),
                &field_ty,
            )
            .map_or_else(|| self.go_type(&field_ty), |layout| layout.go_type(self));
        let operand = if expression_ty.is_ref() {
            GoExpression::dereference(base.clone())
        } else {
            base.clone()
        };
        Some(GoExpression::conversion(go_type, operand))
    }

    fn try_plan_instance_method_value_dot(
        &self,
        member: &str,
        result_ty: &Type,
        export: GoExport,
        spelling: MemberSpelling,
    ) -> Option<GoExpression> {
        let receiver_param = &result_ty.as_function_type()?.params.first()?.ty;
        let go_method =
            self.facts
                .receiver_method_go_name(receiver_param, member, export, spelling);
        Some(self.method_expression(receiver_param, go_method))
    }

    fn try_plan_pre_receiver_dot(
        &self,
        dot_access: &Expression,
        spelling: MemberSpelling,
        ctx: ExpressionContext<'_>,
    ) -> Option<GoExpression> {
        let Expression::DotAccess {
            member,
            ty: result_ty,
            resolution,
            ..
        } = dot_access
        else {
            return None;
        };

        match resolution {
            DotAccessResolution::EnumVariant { definition, .. } => {
                self.try_plan_enum_variant_dot(definition, result_ty, ctx)
            }
            DotAccessResolution::StaticMethod { definition, .. } => {
                Some(self.plan_static_method_dot(dot_access, definition, ctx))
            }
            DotAccessResolution::InstanceMethodValue {
                method: Some(method),
                declared_on_owner: true,
                ..
            } => Some(self.plan_definition_identifier(
                dot_access,
                &CalleeName::Method(method.clone()),
                result_ty,
                ctx,
            )),
            DotAccessResolution::InstanceMethodValue { is_exported, .. } => {
                let export = if *is_exported {
                    GoExport::Exported
                } else {
                    GoExport::Unexported
                };
                self.try_plan_instance_method_value_dot(member, result_ty, export, spelling)
            }
            DotAccessResolution::Unresolved
            | DotAccessResolution::BuiltinConstructor
            | DotAccessResolution::StructField { .. }
            | DotAccessResolution::TupleStructField { .. }
            | DotAccessResolution::TupleElement { .. }
            | DotAccessResolution::PackageMember { .. }
            | DotAccessResolution::InstanceMethod { .. } => None,
        }
    }

    fn try_plan_enum_variant_dot(
        &self,
        definition: &str,
        result_ty: &Type,
        ctx: ExpressionContext<'_>,
    ) -> Option<GoExpression> {
        let make_fn = self.variant_make_reference(definition)?;

        match result_ty.kind() {
            TypeKind::Function(f) => {
                let TypeKind::Nominal {
                    params: return_type_arguments,
                    ..
                } = f.return_type.as_ref().kind()
                else {
                    return None;
                };

                let type_args = self.constructor_reference_type_arguments(
                    &f.params,
                    return_type_arguments,
                    ctx,
                );
                Some(GoExpression::instantiation(make_fn, type_args))
            }
            TypeKind::Nominal { .. } => {
                Some(self.unit_variant_value(definition, make_fn, result_ty, ctx))
            }
            TypeKind::Simple(_)
            | TypeKind::Compound { .. }
            | TypeKind::ImportNamespace(_)
            | TypeKind::Var { .. }
            | TypeKind::Uninferred
            | TypeKind::Parameter(_)
            | TypeKind::Never
            | TypeKind::Tuple(_)
            | TypeKind::Array { .. }
            | TypeKind::Error(_)
            | TypeKind::ReceiverPlaceholder => None,
        }
    }

    fn plan_static_method_dot(
        &self,
        dot_access: &Expression,
        definition: &Symbol,
        ctx: ExpressionContext<'_>,
    ) -> GoExpression {
        let function = self.definition_reference(definition);
        if ctx.is_callee() {
            return function;
        }
        GoExpression::instantiation(function, self.format_value_type_args(dot_access))
    }
}
