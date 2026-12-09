use crate::lowering::planner::queries::PlannerQueries;
use crate::target::names::go_name;
use syntax::program::GoOptionRepresentation;
use syntax::program::{Adaptation, SlotOrigin};
use syntax::types::Type;

use crate::Planner;
use crate::lowering::abi::layout_change::OptionSlot;
use crate::lowering::definitions::interface_adapter::AdapterPlan;
use crate::target::ir::bodies::{
    LoopHeader, LoopKind, LoopPlan, LoweredBlock, LoweredStatement, Statement, assign, declare,
};
use crate::target::ir::go_expression::CompositeLayout;
use crate::target::ir::prelude::{option_variant, prelude_call};
use crate::target::ir::values::GoExpression;
use crate::target::types::go_type::GoType;

use crate::lookup::facts::value_layout::{FunctionLayout, ValueLayout};

#[derive(Debug, Clone)]
pub(in crate::lowering) enum CoercionPlan {
    Identity,
    WrapAsInterface(AdapterPlan),
    WrapNewtype {
        ty: Type,
    },
    WrapSome {
        payload_type: Type,
        payload: Box<CoercionPlan>,
    },
    Layout(LayoutChange),
    RebuildArray {
        array_type: Type,
        element: Box<CoercionPlan>,
    },
    RebuildTuple {
        slot_types: Vec<Type>,
        elements: Vec<CoercionPlan>,
    },
    Then(Box<CoercionPlan>, Box<CoercionPlan>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::lowering) enum LayoutChangeDirection {
    ToGo,
    FromGo,
}

#[derive(Debug, Clone)]
pub(in crate::lowering) enum LayoutChange {
    Identity,
    Conversion {
        target: Box<ValueLayout>,
    },
    UnwrapNilOption {
        slot: OptionSlot,
        target_payload: Box<ValueLayout>,
        payload: Box<LayoutChange>,
    },
    WrapNilOption {
        slot: OptionSlot,
        target: Box<ValueLayout>,
        target_payload: Box<ValueLayout>,
        payload: Box<LayoutChange>,
    },
    Reference {
        pointee: Box<LayoutChange>,
    },
    Function {
        source: Box<FunctionLayout>,
        target: Box<FunctionLayout>,
    },
    NilablePayload {
        target: Box<ValueLayout>,
        slot: OptionSlot,
        payload: Box<LayoutChange>,
    },
    Immutable {
        target: Box<ValueLayout>,
        container: ImmutableContainer,
        elements: Vec<LayoutChange>,
    },
    Aggregate(AggregateLayoutChange),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::lowering) enum ImmutableContainer {
    Tuple,
    Option,
    Result,
    Partial,
}

impl ImmutableContainer {
    fn of_fallible(fallible_type: &Type) -> Self {
        if fallible_type.is_partial() {
            Self::Partial
        } else {
            Self::Result
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::lowering) struct AggregateLayoutChange {
    pub(in crate::lowering) source: Box<ValueLayout>,
    pub(in crate::lowering) target: Box<ValueLayout>,
    pub(in crate::lowering) key: Option<Box<LayoutChange>>,
    pub(in crate::lowering) element: Box<LayoutChange>,
}

impl LayoutChange {
    pub(in crate::lowering) fn is_identity(&self) -> bool {
        matches!(self, Self::Identity)
    }

    pub(in crate::lowering) fn changes_layout(&self) -> bool {
        !self.is_identity()
    }

    pub(in crate::lowering) fn direction(&self) -> Option<LayoutChangeDirection> {
        match self {
            Self::UnwrapNilOption { .. } => Some(LayoutChangeDirection::ToGo),
            Self::WrapNilOption { .. } => Some(LayoutChangeDirection::FromGo),
            Self::Reference { pointee } => pointee.direction(),
            Self::NilablePayload { payload, .. } => payload.direction(),
            Self::Identity | Self::Conversion { .. } | Self::Function { .. } => None,
            Self::Immutable { elements, .. } => elements.iter().find_map(LayoutChange::direction),
            Self::Aggregate(AggregateLayoutChange { key, element, .. }) => key
                .as_deref()
                .and_then(LayoutChange::direction)
                .or_else(|| element.direction()),
        }
    }
}

impl CoercionPlan {
    pub(in crate::lowering) fn adapted(
        planner: &PlannerQueries<'_, '_>,
        adaptation: &Adaptation,
        from: &Type,
        to: &Type,
        slot: Option<&ValueLayout>,
    ) -> Self {
        match adaptation {
            Adaptation::Interface(conversion) => {
                match (planner.interface_adapter(conversion), slot) {
                    (Some(adapter), _) => Self::WrapAsInterface(adapter),
                    (None, Some(_)) => Self::Identity,
                    (None, None) => Self::internal(planner, from, to),
                }
            }
            Adaptation::Newtype => Self::WrapNewtype { ty: to.clone() },
            Adaptation::NamedGoFunction => Self::Layout(LayoutChange::Conversion {
                target: Box::new(planner.facts.value_layout(to, SlotOrigin::Lisette)),
            }),
            Adaptation::ImplicitSome { payload } => {
                let payload_type = to.ok_type();
                let payload = Self::adapted(planner, payload, from, &payload_type, None);
                let layout = slot
                    .cloned()
                    .unwrap_or_else(|| planner.facts.value_layout(to, SlotOrigin::Lisette));
                if matches!(
                    layout.underlying(),
                    ValueLayout::Option {
                        representation: GoOptionRepresentation::Tagged,
                        ..
                    }
                ) {
                    Self::WrapSome {
                        payload_type,
                        payload: Box::new(payload),
                    }
                } else {
                    payload
                }
            }
            Adaptation::Tuple(elements) => Self::adapted_tuple(planner, elements, from, to),
            Adaptation::Array(element) => match (from.array_parts(), to.array_parts()) {
                (Some((_, source)), Some((_, slot))) => Self::RebuildArray {
                    array_type: to.clone(),
                    element: Box::new(Self::adapted_element(planner, element, source, slot)),
                },
                _ => panic!("internal error: an array adaptation does not fit `{from}` to `{to}`"),
            },
            Adaptation::Identity | Adaptation::Delegated { .. } | Adaptation::Receiver(_) => {
                Self::internal(planner, from, to)
            }
        }
    }

    pub(in crate::lowering) fn into_go_slot(
        planner: &PlannerQueries<'_, '_>,
        adaptation: &Adaptation,
        (from, to): (&Type, &Type),
        (source, target): (&ValueLayout, &ValueLayout),
    ) -> Self {
        let change = Self::change(planner, source, target);
        change.then(Self::adapted(planner, adaptation, from, to, Some(target)))
    }

    pub(in crate::lowering) fn then(self, second: Self) -> Self {
        match (self.is_identity(), second.is_identity()) {
            (true, _) => second,
            (_, true) => self,
            _ => Self::Then(Box::new(self), Box::new(second)),
        }
    }

    pub(in crate::lowering) fn layout(change: LayoutChange) -> Self {
        if change.is_identity() {
            Self::Identity
        } else {
            Self::Layout(change)
        }
    }

    fn adapted_tuple(
        planner: &PlannerQueries<'_, '_>,
        elements: &[Adaptation],
        from: &Type,
        to: &Type,
    ) -> Self {
        match (from.tuple_elements(), to.tuple_elements()) {
            (Some(sources), Some(slots)) => Self::RebuildTuple {
                elements: elements
                    .iter()
                    .zip(sources.iter().zip(slots))
                    .map(|(element, (from, to))| Self::adapted_element(planner, element, from, to))
                    .collect(),
                slot_types: slots.to_vec(),
            },
            _ => panic!("internal error: a tuple adaptation does not fit `{from}` to `{to}`"),
        }
    }

    fn adapted_element(
        planner: &PlannerQueries<'_, '_>,
        adaptation: &Adaptation,
        from: &Type,
        to: &Type,
    ) -> Self {
        match adaptation {
            Adaptation::Identity => planner
                .widening_element_plan(from, to)
                .unwrap_or(Self::Identity),
            Adaptation::Delegated { .. }
            | Adaptation::Interface(_)
            | Adaptation::ImplicitSome { .. }
            | Adaptation::Newtype
            | Adaptation::NamedGoFunction
            | Adaptation::Tuple(_)
            | Adaptation::Array(_)
            | Adaptation::Receiver(_) => Self::adapted(planner, adaptation, from, to, None),
        }
    }

    pub(in crate::lowering) fn internal(
        planner: &PlannerQueries<'_, '_>,
        from: &Type,
        to: &Type,
    ) -> Self {
        if from.same_spelling_as(to) {
            Self::Identity
        } else if planner.facts.is_interface(to) || to.is_unknown() {
            if planner.facts.resolve_to_function_type(from).is_some() {
                Self::change(
                    planner,
                    &planner.facts.value_layout(from, SlotOrigin::Lisette),
                    &planner.facts.value_layout(to, SlotOrigin::Lisette),
                )
            } else {
                Self::Identity
            }
        } else if let Some(rebuild) = planner.aggregate_rebuild(from, to) {
            rebuild
        } else {
            Self::Identity
        }
    }

    pub(in crate::lowering) fn change(
        planner: &PlannerQueries<'_, '_>,
        source: &ValueLayout,
        target: &ValueLayout,
    ) -> Self {
        Self::layout(planner.resolve_layout_change(source, target))
    }

    pub(in crate::lowering) fn is_identity(&self) -> bool {
        matches!(self, Self::Identity)
    }

    pub(in crate::lowering) fn changes_layout(&self) -> bool {
        !self.is_identity()
    }

    pub(in crate::lowering) fn lower(
        self,
        planner: &mut Planner<'_>,
        value: GoExpression,
    ) -> (Vec<Statement>, GoExpression) {
        let mut statements = Vec::new();
        let value = match self {
            Self::Identity => value,
            Self::WrapAsInterface(plan) => {
                let adapter_type = planner.ensure_adapter_type(plan);
                GoExpression::struct_literal(
                    adapter_type,
                    vec![("inner".to_string(), value)],
                    CompositeLayout::Inline { padded: false },
                )
            }
            Self::WrapNewtype { ty } => {
                let type_name = planner.queries().go_type(&ty);
                GoExpression::conversion(type_name, value)
            }
            Self::WrapSome {
                payload_type,
                payload,
            } => {
                let (payload_setup, payload) = payload.lower(planner, value);
                statements.extend(payload_setup);
                let type_arguments = Some(GoType::type_argument(
                    &planner.queries().go_type(&payload_type),
                ));
                prelude_call(
                    option_variant("Some").constructor,
                    type_arguments,
                    vec![payload],
                )
            }
            Self::Layout(change) => planner.plan_layout_change(&mut statements, value, &change),
            Self::RebuildArray {
                array_type,
                element,
            } => planner.plan_array_rebuild(&mut statements, value, &array_type, *element),
            Self::RebuildTuple {
                slot_types,
                elements,
            } => planner.plan_tuple_rebuild(&mut statements, value, &slot_types, elements),
            Self::Then(first, then) => {
                let (first_setup, value) = first.lower(planner, value);
                statements.extend(first_setup);
                let (then_setup, value) = then.lower(planner, value);
                statements.extend(then_setup);
                value
            }
        };

        (statements, value)
    }
}

impl Planner<'_> {
    fn plan_array_rebuild(
        &mut self,
        statements: &mut Vec<Statement>,
        value: GoExpression,
        array_type: &Type,
        element: CoercionPlan,
    ) -> GoExpression {
        let source = self.stable_source(statements, "src", value);
        let go_type = self.queries().go_type(array_type);
        let output = self.fresh_declared("boxed");
        statements.push(declare(output.clone(), go_type));

        let index = self.fresh_declared("i");
        let element_read =
            GoExpression::index(source.clone(), GoExpression::identifier(index.clone()));
        let (mut body, coerced) = element.lower(self, element_read);
        body.push(assign(
            GoExpression::index(
                GoExpression::identifier(output.clone()),
                GoExpression::identifier(index.clone()),
            ),
            coerced,
        ));
        statements.push(
            LoweredStatement::Loop(LoopPlan {
                kind: LoopKind::Generated { label: None },
                header: LoopHeader::Range {
                    key: Some(index),
                    value: None,
                    iterable: source,
                },
                body: LoweredBlock { statements: body },
            })
            .into(),
        );
        GoExpression::identifier(output)
    }

    fn plan_tuple_rebuild(
        &mut self,
        statements: &mut Vec<Statement>,
        value: GoExpression,
        slot_types: &[Type],
        elements: Vec<CoercionPlan>,
    ) -> GoExpression {
        let source = self.stable_source(statements, "tup", value);

        let mut arguments = Vec::with_capacity(elements.len());
        for (index, element) in elements.into_iter().enumerate() {
            let slot_read =
                GoExpression::selector(source.clone(), go_name::tuple_field(index).to_string());
            let (element_setup, coerced) = element.lower(self, slot_read);
            statements.extend(element_setup);
            arguments.push(coerced);
        }
        GoExpression::pure_call(
            self.queries()
                .make_tuple_callee(slot_types, slot_types.len()),
            arguments,
        )
    }
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn resolve_layout_change(
        &self,
        source: &ValueLayout,
        target: &ValueLayout,
    ) -> LayoutChange {
        if source.same_representation(target) {
            return LayoutChange::Identity;
        }

        use ValueLayout::{Function, Named, Plain};

        if let (
            Function {
                layout: source_layout,
                ..
            },
            Function {
                layout: target_layout,
                ..
            },
        ) = (source.underlying(), target.underlying())
            && source_layout.same_representation(target_layout)
        {
            if source.function_name().is_none() || target.function_name().is_none() {
                return LayoutChange::Identity;
            }
            return LayoutChange::Conversion {
                target: Box::new(target.clone()),
            };
        }

        match (source, target) {
            (Plain(source_type), _) if source_type.is_never() => LayoutChange::Identity,
            (ValueLayout::Option { .. }, ValueLayout::Option { .. }) => {
                self.option_layout_change(source, target)
            }
            (
                Named {
                    underlying: source_underlying,
                    ..
                },
                target,
            ) => self.resolve_layout_change(source_underlying, target),
            (
                source,
                Named {
                    underlying: target_underlying,
                    ..
                },
            ) => self.resolve_layout_change(source, target_underlying),
            (
                Function {
                    function_type,
                    layout,
                },
                Plain(slot),
            ) if self.facts.accepts_any_value(slot) => {
                self.any_slot_layout_change(function_type, layout)
            }
            _ => self.container_layout_change(source, target),
        }
    }

    fn container_layout_change(&self, source: &ValueLayout, target: &ValueLayout) -> LayoutChange {
        use ValueLayout::{Array, Fallible, Function, Map, Reference, Slice, Tuple};
        match (source, target) {
            (
                Fallible {
                    payload: source_payload,
                    error: source_error,
                    ..
                },
                Fallible {
                    fallible_type,
                    payload: target_payload,
                    error: target_error,
                    ..
                },
            ) => self.immutable_layout_change(
                target,
                ImmutableContainer::of_fallible(fallible_type),
                [source_payload, source_error]
                    .into_iter()
                    .zip([target_payload, target_error])
                    .map(|(source, target)| (source.as_ref(), target.as_ref())),
            ),
            (
                Tuple {
                    elements: source_elements,
                    ..
                },
                Tuple {
                    elements: target_elements,
                    ..
                },
            ) => self.tuple_layout_change(target, source_elements, target_elements),
            (Function { layout: source, .. }, Function { layout: target, .. }) => {
                LayoutChange::Function {
                    source: Box::new(source.clone()),
                    target: Box::new(target.clone()),
                }
            }
            (
                Reference {
                    pointee: source_pointee,
                    ..
                },
                Reference {
                    pointee: target_pointee,
                    ..
                },
            ) => self.reference_layout_change(source_pointee, target_pointee, target),
            (
                Slice {
                    element: source_element,
                    ..
                },
                Slice {
                    element: target_element,
                    ..
                },
            )
            | (
                Array {
                    element: source_element,
                    ..
                },
                Array {
                    element: target_element,
                    ..
                },
            ) => self.aggregate_layout_change(
                source,
                target,
                None,
                (source_element.as_ref(), target_element.as_ref()),
            ),
            (
                Map {
                    key: source_key,
                    value: source_value,
                    ..
                },
                Map {
                    key: target_key,
                    value: target_value,
                    ..
                },
            ) => self.aggregate_layout_change(
                source,
                target,
                Some((source_key.as_ref(), target_key.as_ref())),
                (source_value.as_ref(), target_value.as_ref()),
            ),
            (_, ValueLayout::Plain(target_type))
                if self.facts.is_interface(target_type) || target_type.is_unknown() =>
            {
                LayoutChange::Identity
            }
            _ if source.go_type(self) == target.go_type(self) => LayoutChange::Identity,
            _ => panic!("internal error: no layout rule changes {source:?} into {target:?}"),
        }
    }

    fn any_slot_layout_change(
        &self,
        function_type: &Type,
        source: &FunctionLayout,
    ) -> LayoutChange {
        let layout = self.facts.box_layouts(function_type).map_or_else(
            || self.facts.value_layout(function_type, SlotOrigin::Lisette),
            |layouts| layouts.go,
        );
        let ValueLayout::Function { layout: stored, .. } = layout.underlying() else {
            panic!("internal error: a function type has the layout {layout:?}")
        };
        if source.same_representation(stored) {
            LayoutChange::Identity
        } else {
            LayoutChange::Function {
                source: Box::new(source.clone()),
                target: Box::new(stored.clone()),
            }
        }
    }

    fn option_layout_change(&self, source: &ValueLayout, target: &ValueLayout) -> LayoutChange {
        use GoOptionRepresentation::{Nullable, Pointer, Tagged};
        let (
            ValueLayout::Option {
                representation: source_representation,
                payload: source_payload,
                ..
            },
            ValueLayout::Option {
                representation: target_representation,
                payload: target_payload,
                ..
            },
        ) = (source, target)
        else {
            panic!("internal error: no option layout rule changes {source:?} into {target:?}");
        };
        let payload = Box::new(self.resolve_layout_change(source_payload, target_payload));
        let slot = |representation| match representation {
            Nullable => OptionSlot::Value,
            Pointer => OptionSlot::Pointer,
            Tagged => unreachable!("a tagged Option has no nil slot"),
        };
        match (*source_representation, *target_representation) {
            (Tagged, Tagged) => LayoutChange::Immutable {
                target: Box::new(target.clone()),
                container: ImmutableContainer::Option,
                elements: vec![*payload],
            },
            (Tagged, nil) => LayoutChange::UnwrapNilOption {
                slot: slot(nil),
                target_payload: target_payload.clone(),
                payload,
            },
            (nil, Tagged) => LayoutChange::WrapNilOption {
                slot: slot(nil),
                target: Box::new(target.clone()),
                target_payload: target_payload.clone(),
                payload,
            },
            (source_nil, target_nil) if source_nil == target_nil => LayoutChange::NilablePayload {
                target: Box::new(target.clone()),
                slot: slot(target_nil),
                payload,
            },
            _ => panic!("internal error: no option layout rule changes {source:?} into {target:?}"),
        }
    }

    fn tuple_layout_change(
        &self,
        target: &ValueLayout,
        source_elements: &[ValueLayout],
        target_elements: &[ValueLayout],
    ) -> LayoutChange {
        assert_eq!(
            source_elements.len(),
            target_elements.len(),
            "tuple layout change preserves arity"
        );
        self.immutable_layout_change(
            target,
            ImmutableContainer::Tuple,
            source_elements.iter().zip(target_elements),
        )
    }

    fn immutable_layout_change<'l>(
        &self,
        target: &ValueLayout,
        container: ImmutableContainer,
        pairs: impl Iterator<Item = (&'l ValueLayout, &'l ValueLayout)>,
    ) -> LayoutChange {
        LayoutChange::Immutable {
            target: Box::new(target.clone()),
            container,
            elements: pairs
                .map(|(source, target)| self.resolve_layout_change(source, target))
                .collect(),
        }
    }

    fn reference_layout_change(
        &self,
        source_pointee: &ValueLayout,
        target_pointee: &ValueLayout,
        target: &ValueLayout,
    ) -> LayoutChange {
        use ValueLayout::Function;

        if let (
            Function { layout: source, .. },
            Function {
                layout: target_layout,
                ..
            },
        ) = (source_pointee.underlying(), target_pointee.underlying())
            && source.same_representation(target_layout)
        {
            return LayoutChange::Conversion {
                target: Box::new(target.clone()),
            };
        }
        let pointee = self.resolve_layout_change(source_pointee, target_pointee);
        if pointee.is_identity() {
            LayoutChange::Identity
        } else {
            LayoutChange::Reference {
                pointee: Box::new(pointee),
            }
        }
    }

    fn aggregate_layout_change(
        &self,
        source: &ValueLayout,
        target: &ValueLayout,
        key_layouts: Option<(&ValueLayout, &ValueLayout)>,
        element_layouts: (&ValueLayout, &ValueLayout),
    ) -> LayoutChange {
        let (source_element, target_element) = element_layouts;

        let key = key_layouts
            .map(|(source, target)| Box::new(self.resolve_layout_change(source, target)));
        let element = self.resolve_layout_change(source_element, target_element);
        if element.is_identity() && key.as_deref().is_none_or(LayoutChange::is_identity) {
            LayoutChange::Identity
        } else {
            LayoutChange::Aggregate(AggregateLayoutChange {
                source: Box::new(source.clone()),
                target: Box::new(target.clone()),
                key,
                element: Box::new(element),
            })
        }
    }

    fn aggregate_rebuild(&self, from: &Type, to: &Type) -> Option<CoercionPlan> {
        if let (Some((from_length, from_element)), Some((to_length, to_element))) =
            (from.array_parts(), to.array_parts())
        {
            if from_length != to_length {
                return None;
            }
            let element = self.widening_element_plan(from_element, to_element)?;
            return Some(CoercionPlan::RebuildArray {
                array_type: to.clone(),
                element: Box::new(element),
            });
        }
        let (Some(from_elements), Some(to_elements)) = (from.tuple_elements(), to.tuple_elements())
        else {
            return None;
        };

        if from_elements.len() != to_elements.len() {
            return None;
        }
        let elements: Vec<Option<CoercionPlan>> = from_elements
            .iter()
            .zip(to_elements)
            .map(|(from, to)| self.widening_element_plan(from, to))
            .collect();
        if elements.iter().all(Option::is_none) {
            return None;
        }
        Some(CoercionPlan::RebuildTuple {
            elements: elements
                .into_iter()
                .map(|element| element.unwrap_or(CoercionPlan::Identity))
                .collect(),
            slot_types: to_elements.to_vec(),
        })
    }

    fn widening_element_plan(&self, from: &Type, to: &Type) -> Option<CoercionPlan> {
        let change = self.function_type_slot_layout_change(from, to);
        let plan = if change.is_identity() {
            CoercionPlan::internal(self, from, to)
        } else {
            change
        };
        (!from.same_spelling_as(to) && plan.changes_layout()).then_some(plan)
    }
}
