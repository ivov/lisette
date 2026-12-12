use crate::lookup::facts::emit_facts::EmitFacts;
use crate::lookup::facts::emit_facts::is_prelude_nominal;
use crate::lookup::facts::member_slot::MemberSlot;
use crate::lowering::expressions::zero_values::ZeroSpelling;
use crate::lowering::planner::queries::PlannerQueries;
use crate::target::names::go_name::GoExport;
use rustc_hash::FxHashSet;

use syntax::ast::{Expression, StructCallResolution, StructFieldAssignment, StructSpread};
use syntax::types::{Symbol, Type, TypeKind, unqualified_name};

use crate::Planner;
use crate::lookup::facts::value_layout::ValueLayout;
use crate::lowering::abi::slot_conversion::{SlotConversion, SlotTarget};
use crate::lowering::statements::assignments::GoStorageValue;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::{Statement, assign};
use crate::target::ir::go_expression::Position;
use crate::target::ir::go_expression::{CompositeKey, CompositeLayout};
use crate::target::ir::prelude::{PreludeVariant, prelude_constructor};
use crate::target::ir::values::{CaptureBoundary, GoExpression, Stability};
use crate::target::types::go_type::GoType;
use syntax::program::{CheckedExpression, CheckedStructLiteral, SlotOrigin};

struct StructCallContext<'a> {
    ty: &'a Type,
    checked: CheckedExpression<'a, 'a>,
    go_type: GoType,
    enum_ctx: Option<EnumCallContext>,
    layout: CompositeLayout,
}

struct EnumCallContext {
    enum_id: Symbol,
    variant_name: String,
    tag_constant: GoExpression,
    pointer_fields: FxHashSet<String>,
}

struct PlannedStructFields {
    setup: Vec<Statement>,
    fields: Vec<StructCallField>,
    positions: Vec<(String, Position)>,
    stability: Stability,
}

struct KeptField<'f> {
    assignment: &'f StructFieldAssignment,
    field_ty: Type,
    layout: Option<ValueLayout>,
}

struct StructCallField {
    name: String,
    value: GoExpression,
    has_observable_evaluation: bool,
}

impl StructCallField {
    fn into_pair(self) -> (String, GoExpression) {
        (self.name, self.value)
    }
}

impl Planner<'_> {
    pub(in crate::lowering) fn plan_struct_call(
        &mut self,
        expression: &Expression,
        resolution: &StructCallResolution,
        field_assignments: &[StructFieldAssignment],
        spread: &StructSpread,
        ty: &Type,
    ) -> ValuePlan {
        let checked = self.facts.checked(expression);
        let ctx = self.analyze_struct_call(resolution, ty, checked, field_assignments);

        let is_go_struct = self.facts.is_go_abi_type(ty);
        let PlannedStructFields {
            mut setup,
            fields,
            positions,
            stability: fields_stability,
        } = self.planned_struct_fields(field_assignments, spread, ty, &ctx);

        let built_from_fields = !matches!(spread, StructSpread::From(_));
        let value = match spread {
            StructSpread::From(base) => self.plan_struct_spread(&mut setup, base, fields),
            StructSpread::Autofill { .. } if self.facts.newtype_field_type(ty).is_some() => {
                self.lisette_zero(ty)
            }
            StructSpread::Autofill { .. } | StructSpread::None => {
                let mut field_pairs = fields.into_iter().map(StructCallField::into_pair).collect();
                if !spread.is_none() {
                    self.append_autofills(&mut field_pairs, &ctx, is_go_struct);
                }
                match &ctx.enum_ctx {
                    Some(enum_ctx) => GoExpression::enum_variant(
                        ctx.go_type.clone(),
                        self.facts.enum_form(&enum_ctx.enum_id),
                        enum_ctx.tag_constant.clone(),
                        field_pairs,
                        ctx.layout,
                    ),
                    None => {
                        GoExpression::struct_literal(ctx.go_type.clone(), field_pairs, ctx.layout)
                    }
                }
            }
        };

        let value = value.position_elements(|_, element| match &element.key {
            Some(CompositeKey::Field(key)) => positions
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, position)| position.clone()),
            _ => None,
        });

        if built_from_fields {
            return ValuePlan::new(setup, value, fields_stability);
        }
        ValuePlan::computed(setup, value)
    }

    fn planned_struct_fields(
        &mut self,
        field_assignments: &[StructFieldAssignment],
        spread: &StructSpread,
        ty: &Type,
        ctx: &StructCallContext<'_>,
    ) -> PlannedStructFields {
        let kept_fields = self.kept_struct_fields(field_assignments, spread, ty, ctx);
        let (operands, conversions): (Vec<ValuePlan>, Vec<SlotConversion>) = kept_fields
            .iter()
            .map(|kept| self.plan_struct_field_operand(kept, ctx))
            .unzip();

        let field_evaluations: Vec<bool> = operands
            .iter()
            .map(|value| value.must_evaluate_now())
            .collect();
        let sequenced = self.sequence_values(operands, CaptureBoundary::SiblingSequence, "field");
        let mut setup = sequenced.setup;

        let mut fields = Vec::with_capacity(kept_fields.len());
        let mut positions = Vec::new();
        for (((kept, has_observable_evaluation), value), conversion) in kept_fields
            .into_iter()
            .zip(field_evaluations)
            .zip(sequenced.values)
            .zip(conversions)
        {
            let field_name = self
                .queries()
                .resolve_struct_call_field_name(&kept.assignment.name, ctx);
            if let Some(position) = self.facts.source_position(&kept.assignment.name_span) {
                positions.push((field_name.clone(), position));
            }
            let value = conversion.apply(self, &mut setup, value);
            let value = self.wrap_recursive_enum_field(&mut setup, value, kept.assignment, ctx);
            fields.push(StructCallField {
                name: field_name,
                value,
                has_observable_evaluation,
            });
        }

        PlannedStructFields {
            setup,
            fields,
            positions,
            stability: sequenced.stability,
        }
    }

    fn kept_struct_fields<'f>(
        &self,
        field_assignments: &'f [StructFieldAssignment],
        spread: &StructSpread,
        ty: &Type,
        ctx: &StructCallContext<'_>,
    ) -> Vec<KeptField<'f>> {
        let is_go_struct = self.facts.is_go_abi_type(ty);
        field_assignments
            .iter()
            .filter_map(|assignment| {
                let field_ty = self
                    .facts
                    .checked(&assignment.value)
                    .value_use()
                    .slot
                    .clone();
                if omits_none_field(
                    &self.facts,
                    assignment,
                    &field_ty,
                    ctx,
                    spread,
                    is_go_struct,
                ) {
                    return None;
                }
                let layout = self.facts.field_slot_layout(
                    ty,
                    Some(ctx.checked.literal_field(&assignment.name)),
                    MemberSlot::Named(&assignment.name),
                    &field_ty,
                );

                Some(KeptField {
                    assignment,
                    field_ty,
                    layout,
                })
            })
            .collect()
    }

    fn plan_struct_field_operand(
        &mut self,
        kept: &KeptField<'_>,
        ctx: &StructCallContext<'_>,
    ) -> (ValuePlan, SlotConversion) {
        let mut value = kept.assignment.value.as_ref();
        if let Some(layout) = &kept.layout {
            match self.go_storage_value(value, &kept.field_ty, layout) {
                GoStorageValue::Planned(plan) => return (*plan, SlotConversion::identity()),
                GoStorageValue::Value(storage) => value = storage,
            }
        }
        let declared = &ctx.checked.literal_field(&kept.assignment.name).declared_ty;
        let (function_target, _) = self.facts.function_slot(&kept.field_ty, Some(declared));
        let field_ctx = ExpressionContext::value()
            .with_generic_result_slot(Some(declared), Some(&kept.field_ty))
            .with_function_slot(&function_target, SlotOrigin::Lisette);
        let target = SlotTarget::go_or_layout(kept.layout.as_ref(), &kept.field_ty);
        self.plan_into_slot_deferred(value, field_ctx, target)
    }

    fn plan_struct_spread(
        &mut self,
        setup: &mut Vec<Statement>,
        base: &Expression,
        fields: Vec<StructCallField>,
    ) -> GoExpression {
        let base_operand = self.plan_operand(base, ExpressionContext::value());
        let field_pairs = if base_operand.setup().is_empty() && base_operand.can_delay() {
            fields.into_iter().map(StructCallField::into_pair).collect()
        } else {
            self.hoist_observable_fields(setup, fields)
        };
        let (spread_setup, value) = self.plan_struct_update(base_operand, &field_pairs);

        setup.extend(spread_setup);
        value
    }

    fn append_autofills(
        &mut self,
        field_pairs: &mut Vec<(String, GoExpression)>,
        ctx: &StructCallContext<'_>,
        is_go_struct: bool,
    ) {
        for (field_name, field_ty) in &ctx.checked.struct_literal().unset_fields {
            let zero = if is_go_struct {
                let selection = ctx.checked.literal_field(field_name);
                match self
                    .queries()
                    .go_field_map_zero(ctx.ty, selection, field_name, field_ty)
                {
                    Some(zero) => zero,
                    None => continue,
                }
            } else {
                let Some(zero) = self.lisette_zero_expression(field_ty, ZeroSpelling::OmitGoZero)
                else {
                    continue;
                };
                zero
            };

            let go_field_name = self
                .queries()
                .resolve_struct_call_field_name(field_name, ctx);
            field_pairs.push((go_field_name, zero));
        }
    }

    fn wrap_recursive_enum_field(
        &mut self,
        statements: &mut Vec<Statement>,
        value: GoExpression,
        field: &StructFieldAssignment,
        ctx: &StructCallContext<'_>,
    ) -> GoExpression {
        let needs_pointer = ctx
            .enum_ctx
            .as_ref()
            .is_some_and(|e| e.pointer_fields.contains(field.name.as_str()));
        if !needs_pointer {
            return value;
        }
        let temp = self.hoist_temp(statements, "ptr", value);
        GoExpression::address_of(GoExpression::identifier(temp))
    }

    fn analyze_struct_call<'t>(
        &self,
        resolution: &StructCallResolution,
        ty: &'t Type,
        checked: CheckedExpression<'t, 't>,
        field_assignments: &[StructFieldAssignment],
    ) -> StructCallContext<'t> {
        let go_type = self.compute_struct_call_go_type(resolution, ty, checked.struct_literal());

        let enum_ctx = self.facts.as_enum(ty).and_then(|id| {
            let variant_name = resolution.variant_name()?;
            Some(self.queries().compute_enum_call_context(variant_name, &id))
        });

        let fields_on_several_lines = field_assignments
            .first()
            .zip(field_assignments.last())
            .is_some_and(|(first, last)| {
                self.facts
                    .line_break_between(&first.name_span, &last.name_span)
            });
        let layout = if fields_on_several_lines {
            CompositeLayout::MultiLine { indented: false }
        } else {
            CompositeLayout::ByWidth
        };

        StructCallContext {
            ty,
            checked,
            go_type,
            enum_ctx,
            layout,
        }
    }

    fn compute_struct_call_go_type(
        &self,
        resolution: &StructCallResolution,
        ty: &Type,
        literal: &CheckedStructLiteral,
    ) -> GoType {
        if let TypeKind::Nominal { id, .. } = ty.kind()
            && self.facts.definition(id).is_anon_struct()
        {
            return self.queries().go_type(ty);
        }

        if !is_prelude_nominal(ty)
            && let StructCallResolution::Struct { owner, .. }
            | StructCallResolution::Variant { owner, .. } = resolution
            && let Some(package) = self.facts.package_for_qualified_name(owner.symbol())
            && !self.facts.is_current_package(package)
        {
            let type_args: Vec<GoType> = if let TypeKind::Nominal { params, .. } = ty.kind()
                && !literal.via_alias
            {
                params
                    .iter()
                    .map(|param| self.queries().go_type(param))
                    .collect()
            } else {
                Vec::new()
            };

            let member = self
                .facts
                .type_member_go_name(package, unqualified_name(owner.symbol()));
            let package = self.queries().package_use_for_package(package);
            return GoType::named(&member, &type_args, Some(package));
        }

        self.queries().go_type(ty)
    }

    fn hoist_observable_fields(
        &mut self,
        statements: &mut Vec<Statement>,
        fields: Vec<StructCallField>,
    ) -> Vec<(String, GoExpression)> {
        fields
            .into_iter()
            .map(|field| {
                let has_observable_evaluation = field.has_observable_evaluation;
                let (name, value) = field.into_pair();
                if has_observable_evaluation {
                    let temp = self.hoist_temp(statements, "field", value);
                    (name, GoExpression::identifier(temp))
                } else {
                    (name, value)
                }
            })
            .collect()
    }

    fn plan_struct_update(
        &mut self,
        base_operand: ValuePlan,
        fields: &[(String, GoExpression)],
    ) -> (Vec<Statement>, GoExpression) {
        if fields.is_empty() {
            return base_operand.into_parts();
        }

        let (mut statements, base_value) = base_operand.into_parts();
        let temp = self.hoist_temp(&mut statements, "copy", base_value);
        if let Some(id) = temp.id() {
            self.scope.mark_struct_update_copy(id);
        }

        for (name, value) in fields {
            statements.push(assign(
                GoExpression::selector(GoExpression::identifier(temp.clone()), name.clone()),
                value.clone(),
            ));
        }

        (statements, GoExpression::identifier(temp))
    }
}

fn omits_none_field(
    facts: &EmitFacts<'_>,
    field: &StructFieldAssignment,
    field_ty: &Type,
    ctx: &StructCallContext<'_>,
    spread: &StructSpread,
    is_go_struct: bool,
) -> bool {
    !is_go_struct
        && ctx.enum_ctx.is_none()
        && matches!(spread, StructSpread::None | StructSpread::Autofill { .. })
        && prelude_constructor(&field.value) == Some(PreludeVariant::None)
        && facts.go_zero_is_lisette_zero(field_ty)
}

impl PlannerQueries<'_, '_> {
    fn resolve_struct_call_field_name(
        &self,
        field_name: &str,
        ctx: &StructCallContext<'_>,
    ) -> String {
        if let Some(ref enum_ctx) = ctx.enum_ctx {
            self.facts
                .enum_layout(&enum_ctx.enum_id)
                .struct_field_name(&enum_ctx.variant_name, field_name)
        } else {
            self.facts
                .struct_field_go_name(ctx.ty, field_name, GoExport::Unexported)
        }
    }

    fn compute_enum_call_context(&self, variant_name: &str, enum_id: &Symbol) -> EnumCallContext {
        let tag_constant = self.resolve_variant(variant_name, enum_id);
        let variant_name = variant_name.to_string();

        let pointer_fields = self
            .facts
            .enum_layout(enum_id)
            .variant(&variant_name)
            .fields
            .iter()
            .filter(|f| f.is_recursive())
            .map(|f| f.source_name.clone())
            .collect();

        EnumCallContext {
            enum_id: enum_id.clone(),
            variant_name,
            tag_constant,
            pointer_fields,
        }
    }
}
