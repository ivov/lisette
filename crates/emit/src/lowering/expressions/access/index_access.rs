use crate::lookup::facts::emit_facts::{EmitFacts, IndexedForm, LiteralRange};
use crate::lookup::facts::queries::is_native_shape;
use crate::target::names::go_name::{GoExport, RANGE_END_FIELD, RANGE_START_FIELD};
use syntax::ast::Expression;
use syntax::resolution::NativeTypeKind;
use syntax::types::{RangeKind, Type};

use crate::Planner;
use crate::lookup::facts::queries::is_order_sensitive;
use crate::lowering::value_plans::context::ExpressionContext;
use crate::lowering::value_plans::value_plan::ValuePlan;
use crate::target::ir::bodies::Statement;
use crate::target::ir::go_expression::GoBinaryOperator;
use crate::target::ir::values::{CaptureBoundary, GoExpression};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RangeEnd {
    Exclusive,
    Inclusive,
}

impl RangeEnd {
    fn of(inclusive: bool) -> Self {
        if inclusive {
            Self::Inclusive
        } else {
            Self::Exclusive
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CapacityClip {
    Clip,
    Keep,
}

impl Planner<'_> {
    pub(in crate::lowering) fn plan_index_access(
        &mut self,
        expression: &Expression,
        index: &Expression,
    ) -> ValuePlan {
        let range_kind = match self.facts.indexed_form(index) {
            IndexedForm::LiteralRange(LiteralRange {
                start,
                end,
                inclusive,
            }) => {
                return self.plan_range_slice(
                    expression,
                    start,
                    end,
                    RangeEnd::of(inclusive),
                    CapacityClip::Clip,
                );
            }
            IndexedForm::StoredRange(range_kind) => Some(range_kind),
            IndexedForm::Element => None,
        };

        let mut base_operand = self.plan_base_with_deref(expression);

        if let Some(range_kind) = range_kind {
            let needs_cap = is_native_shape(&expression.get_type(), NativeTypeKind::Slice);
            if base_operand.effects().must_evaluate_once() {
                self.pin_to_temp(&mut base_operand, "base");
            }
            let index_operand = self.plan_or_capture(index, "range");
            let sequenced = self.sequence_value_array(
                [base_operand, index_operand],
                CaptureBoundary::SiblingSequence,
                "base",
            );
            let [base, range] = sequenced.values;
            let value = range_var_slice(
                &self.facts,
                base,
                &range,
                &index.get_type(),
                range_kind,
                needs_cap,
            );
            return ValuePlan::computed(sequenced.setup, value);
        }

        self.sequence_indexed_access(expression, base_operand, index, "base")
    }

    fn sequence_indexed_access(
        &mut self,
        base: &Expression,
        mut base_operand: ValuePlan,
        index: &Expression,
        prefix: &'static str,
    ) -> ValuePlan {
        let index_operand = self.plan_composite_value(index, ExpressionContext::value());
        let index_effects = index_operand.effects();
        let index_is_fixed = index_operand.can_delay() && !index_effects.runs_code();
        if base_operand.setup().is_empty()
            && is_order_sensitive(base)
            && ((base_operand.effects().runs_effectful_code() && !index_is_fixed)
                || index_effects.runs_effectful_code())
        {
            self.pin_to_temp(&mut base_operand, prefix);
        }
        let sequenced = self.sequence_value_array(
            [base_operand, index_operand],
            CaptureBoundary::SiblingSequence,
            prefix,
        );
        let [base, index] = sequenced.values;
        ValuePlan::computed(sequenced.setup, GoExpression::index(base, index))
    }

    pub(in crate::lowering) fn plan_copied_spread(&mut self, spread: &Expression) -> ValuePlan {
        if let Expression::IndexedAccess {
            expression, index, ..
        } = spread
            && let IndexedForm::LiteralRange(LiteralRange {
                start,
                end,
                inclusive,
            }) = self.facts.indexed_form(index)
        {
            return self.plan_range_slice(
                expression,
                start,
                end,
                RangeEnd::of(inclusive),
                CapacityClip::Keep,
            );
        }
        self.plan_operand(spread, ExpressionContext::value())
    }

    fn plan_base_with_deref(&mut self, expression: &Expression) -> ValuePlan {
        let Some(inner) = expression.deref_inner() else {
            return self.plan_operand(expression, ExpressionContext::value());
        };
        let mut operand = self
            .plan_operand(inner, ExpressionContext::value())
            .dereference();
        operand.make_observable();
        operand
    }

    fn plan_range_slice(
        &mut self,
        expression: &Expression,
        start: Option<&Expression>,
        end: Option<&Expression>,
        range_end: RangeEnd,
        capacity: CapacityClip,
    ) -> ValuePlan {
        let needs_cap = capacity == CapacityClip::Clip
            && is_native_shape(&expression.get_type(), NativeTypeKind::Slice);
        let base_operand = self.plan_base_with_deref(expression);

        let mut all_operands = vec![base_operand];
        if let Some(s) = start {
            all_operands.push(self.plan_operand(s, ExpressionContext::value()));
        }
        if let Some(e) = end {
            all_operands.push(self.plan_operand(e, ExpressionContext::value()));
        }
        let runs_effectful_code = all_operands
            .iter()
            .any(|operand| operand.effects().runs_effectful_code());
        let sequenced =
            self.sequence_values(all_operands, CaptureBoundary::SiblingSequence, "base");
        let mut setup = sequenced.setup;
        let mut values = sequenced.values.into_iter();
        let base = values.next().expect("slice access has a base");
        let start_value = start.map(|_| values.next().expect("slice access has a start"));
        let mut end_value = end.map(|_| values.next().expect("slice access has an end"));
        if range_end == RangeEnd::Inclusive
            && let Some(end_expression) = end_value.take()
        {
            end_value = Some(GoExpression::binary(
                end_expression,
                GoBinaryOperator::Addition,
                GoExpression::integer(1),
            ));
        }

        if !needs_cap {
            return ValuePlan::computed(
                setup,
                GoExpression::slice(base, start_value.as_ref(), end_value.as_ref(), None),
            );
        }

        let bounds = SliceBounds {
            base,
            start: start_value,
            end: end_value,
        };
        let source = SliceSource {
            expression,
            start,
            runs_effectful_code,
        };
        let value = self.capacity_clipped_slice(&mut setup, bounds, source);
        ValuePlan::computed(setup, value)
    }

    fn capacity_clipped_slice(
        &mut self,
        setup: &mut Vec<Statement>,
        bounds: SliceBounds,
        source: SliceSource<'_>,
    ) -> GoExpression {
        let SliceBounds {
            mut base,
            mut start,
            end,
        } = bounds;
        if !end
            .as_ref()
            .is_none_or(|end| end.effects().must_evaluate_once())
        {
            return GoExpression::slice(base, start.as_ref(), end.as_ref(), end.as_ref());
        }
        let base_expression = source.expression.deref_inner().unwrap_or(source.expression);
        if base.effects().must_evaluate_once()
            || (is_order_sensitive(base_expression) && source.runs_effectful_code)
        {
            base = GoExpression::identifier(self.hoist_temp(setup, "base", base));
        }
        let Some(end_expression) = end else {
            let length = GoExpression::identifier(self.hoist_temp(
                setup,
                "len",
                GoExpression::call(
                    GoExpression::external_name("len".to_string()),
                    vec![base.clone()],
                ),
            ));
            return GoExpression::slice(base, start.as_ref(), Some(&length), Some(&length));
        };

        if source.start.is_some_and(is_order_sensitive) {
            start = start.map(|start_expression| {
                GoExpression::identifier(self.hoist_temp(setup, "start", start_expression))
            });
        }
        let end_variable = GoExpression::identifier(self.hoist_temp(setup, "end", end_expression));
        GoExpression::slice(
            base,
            start.as_ref(),
            Some(&end_variable),
            Some(&end_variable),
        )
    }
}

struct SliceBounds {
    base: GoExpression,
    start: Option<GoExpression>,
    end: Option<GoExpression>,
}

struct SliceSource<'e> {
    expression: &'e Expression,
    start: Option<&'e Expression>,
    runs_effectful_code: bool,
}

pub(in crate::lowering) fn range_var_bounds(
    facts: &EmitFacts<'_>,
    range: &GoExpression,
    range_ty: &Type,
    range_kind: RangeKind,
) -> (Option<GoExpression>, Option<GoExpression>) {
    let field = |name: &str| {
        let go_field = facts.struct_field_go_name(range_ty, name, GoExport::Exported);
        GoExpression::selector(range.clone(), go_field)
    };
    let start = || field(RANGE_START_FIELD);
    let end = || field(RANGE_END_FIELD);
    let end_inclusive =
        || GoExpression::binary(end(), GoBinaryOperator::Addition, GoExpression::integer(1));
    match range_kind {
        RangeKind::Range => (Some(start()), Some(end())),
        RangeKind::RangeInclusive => (Some(start()), Some(end_inclusive())),
        RangeKind::RangeFrom => (Some(start()), None),
        RangeKind::RangeTo => (None, Some(end())),
        RangeKind::RangeToInclusive => (None, Some(end_inclusive())),
    }
}

fn range_var_slice(
    facts: &EmitFacts<'_>,
    base: GoExpression,
    range: &GoExpression,
    range_ty: &Type,
    range_kind: RangeKind,
    needs_cap: bool,
) -> GoExpression {
    let (start, end) = range_var_bounds(facts, range, range_ty, range_kind);
    if !needs_cap {
        return GoExpression::slice(base, start.as_ref(), end.as_ref(), None);
    }
    let bound = end.unwrap_or_else(|| {
        GoExpression::call(
            GoExpression::external_name("len".to_string()),
            vec![base.clone()],
        )
    });

    GoExpression::slice(base, start.as_ref(), Some(&bound), Some(&bound))
}
