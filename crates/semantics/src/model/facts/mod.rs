use crate::model::facts::interface_satisfactions::InterfaceSatisfactions;
use crate::model::facts::obligations::{
    EmptyCollectionObligation, EmptySliceLiteralObligation, GenericBoundObligation,
    GenericCallObligation, PackageObligations, SliceMakeObligation, ValueUseObligation,
    ValueUseObligations,
};
use syntax::collections::DenseMap;
use syntax::program::{
    BindingMutation, CallOperation, CheckedBodiesBuilder, CheckedCallee, CheckedStructLiteral,
    ConformanceIndex, ConformanceWitness, Definition, EqualityRecipe, FieldKey, FieldSelection,
    OperandConversion, PatternPositions, ReceiverCoercion, ValueUseKey,
};
mod usages;
pub(crate) use usages::UsageFacts;
pub use usages::UsageIndex;

use rustc_hash::{FxHashMap, FxHashSet};
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syntax::EcoString;
use syntax::ast::{BindingId, BindingKind, DeadCodeCause, Expression, ExpressionId, Span};
use syntax::types::{IterableKind, RangeKind, Type};

use crate::model::store::Store;

pub(crate) mod interface_satisfactions;
pub(crate) mod obligations;

#[derive(Debug, Default)]
pub(crate) struct BindingIdAllocator {
    next: AtomicU32,
}

impl BindingIdAllocator {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn reserve(&self) -> BindingId {
        BindingId::new(self.next.fetch_add(1, Ordering::Relaxed))
    }

    fn snapshot(&self) -> BindingId {
        BindingId::new(self.next.load(Ordering::Relaxed))
    }
}

pub(crate) struct FactParts {
    pub(crate) bindings: DenseMap<BindingId, BindingFact>,
    pub(crate) usages: UsageFacts,
    pub(crate) checked_bodies: CheckedBodiesBuilder,
    pub(crate) selections: Selections,
    pub(crate) dead_code: Vec<DeadCodeFact>,
    pub(crate) overused_references: Vec<OverusedReferenceFact>,
    pub(crate) always_failing_try_blocks: Vec<Span>,
    pub(crate) expression_only_fstrings: Vec<ExpressionOnlyFstringFact>,
    pub(crate) redundant_pipeline_placeholders: Vec<Span>,
    pub(crate) unprefixed_fstrings: Vec<UnprefixedFstringFact>,
    pub(crate) interface_satisfied_methods:
        FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>>,
    pub(crate) suggested_names: FxHashMap<String, FxHashSet<String>>,
    pub(crate) pattern_error_spans: FxHashSet<Span>,
    pub(crate) pattern_positions: PatternPositions,
    pub(crate) rejected_binary_spans: FxHashSet<Span>,
    pub(crate) function_spans: Vec<Span>,
    pub(crate) files_with_unspellable_types: FxHashSet<u32>,
    pub(crate) lambdas_in_go_function_slots: FxHashSet<ExpressionId>,
}

#[derive(Debug)]
pub struct Facts {
    allocator: Arc<BindingIdAllocator>,

    bindings: DenseMap<BindingId, BindingFact>,
    usages: UsageFacts,
    conformances: ConformanceIndex,
    checked_bodies: CheckedBodiesBuilder,
    selections: Selections,

    value_uses: ValueUseObligations,

    dead_code: Vec<DeadCodeFact>,
    overused_references: Vec<OverusedReferenceFact>,
    always_failing_try_blocks: Vec<Span>,
    expression_only_fstrings: Vec<ExpressionOnlyFstringFact>,
    redundant_pipeline_placeholders: Vec<Span>,
    unprefixed_fstrings: Vec<UnprefixedFstringFact>,
    interface_satisfied_methods: FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>>,

    suggested_names: FxHashMap<String, FxHashSet<String>>,

    package_obligations: PackageObligations,

    pattern_error_spans: FxHashSet<Span>,

    pattern_scrutinees: Vec<(Span, Type)>,
    pattern_positions: PatternPositions,

    rejected_binary_spans: FxHashSet<Span>,

    function_spans: Vec<Span>,

    files_with_unspellable_types: FxHashSet<u32>,

    lambdas_in_go_function_slots: FxHashSet<ExpressionId>,
}

impl Facts {
    pub(crate) fn new(allocator: Arc<BindingIdAllocator>) -> Self {
        Self {
            allocator,
            bindings: Default::default(),
            dead_code: Vec::new(),
            overused_references: Vec::new(),
            always_failing_try_blocks: Vec::new(),
            expression_only_fstrings: Vec::new(),
            redundant_pipeline_placeholders: Vec::new(),
            unprefixed_fstrings: Vec::new(),
            package_obligations: PackageObligations::default(),
            pattern_error_spans: FxHashSet::default(),
            pattern_scrutinees: Vec::new(),
            pattern_positions: PatternPositions::default(),
            rejected_binary_spans: FxHashSet::default(),
            function_spans: Vec::new(),
            files_with_unspellable_types: FxHashSet::default(),
            lambdas_in_go_function_slots: FxHashSet::default(),
            usages: UsageFacts::default(),
            conformances: ConformanceIndex::default(),
            checked_bodies: CheckedBodiesBuilder::default(),
            selections: Selections::default(),
            value_uses: ValueUseObligations::default(),
            interface_satisfied_methods: FxHashMap::default(),
            suggested_names: FxHashMap::default(),
        }
    }

    pub(crate) fn allocator(&self) -> Arc<BindingIdAllocator> {
        self.allocator.clone()
    }

    pub(crate) fn package_obligations(&self) -> &PackageObligations {
        &self.package_obligations
    }

    pub(crate) fn add_binding(
        &mut self,
        name: String,
        span: Span,
        kind: BindingKind,
        origin: BindingOrigin,
        shadows: Option<Span>,
    ) -> BindingId {
        let id = self.allocator.reserve();
        self.bindings.insert(
            id,
            BindingFact {
                name,
                span,
                kind,
                used: false,
                mutation: None,
                origin,
                shadows,
                hides: None,
            },
        );
        id
    }

    pub(crate) fn record_hidden_binding(&mut self, id: BindingId, hidden: BindingId) {
        if let Some(fact) = self.bindings.get_mut(&id) {
            fact.hides = Some(hidden);
        }
    }

    pub(crate) fn binding_span(&self, id: BindingId) -> Option<Span> {
        self.bindings.get(&id).map(|fact| fact.span)
    }

    pub(crate) fn mark_used(&mut self, id: BindingId) {
        if let Some(fact) = self.bindings.get_mut(&id) {
            fact.used = true;
        }
    }

    pub(crate) fn mark_mutated_directly(&mut self, id: BindingId) {
        if let Some(fact) = self.bindings.get_mut(&id) {
            fact.mutation = Some(fact.mutation.map_or(BindingMutation::Direct, |mutation| {
                mutation.merged_with(BindingMutation::Direct)
            }));
        }
    }

    pub(crate) fn mark_written_through(&mut self, id: BindingId) {
        if let Some(fact) = self.bindings.get_mut(&id) {
            fact.mutation = Some(
                fact.mutation
                    .map_or(BindingMutation::ThroughReference, |mutation| {
                        mutation.merged_with(BindingMutation::ThroughReference)
                    }),
            );
        }
    }

    pub(crate) fn mark_alias_mutated(&mut self, id: BindingId) {
        if let Some(fact) = self.bindings.get_mut(&id) {
            fact.mutation = Some(
                fact.mutation
                    .map_or(BindingMutation::ThroughAlias, |mutation| {
                        mutation.merged_with(BindingMutation::ThroughAlias)
                    }),
            );
        }
    }

    pub(crate) fn add_function_span(&mut self, span: Span) {
        self.function_spans.push(span);
    }

    pub(crate) fn binding_checkpoint(&self) -> BindingId {
        self.allocator.snapshot()
    }

    pub(crate) fn remove_bindings_from(&mut self, checkpoint: BindingId) {
        self.bindings.retain(|id, _| *id < checkpoint);
    }

    pub(crate) fn add_dead_code(&mut self, span: Span, cause: DeadCodeCause) {
        self.dead_code.push(DeadCodeFact { span, cause });
    }

    pub(crate) fn add_overused_reference(&mut self, span: Span, name: Option<String>) {
        self.overused_references
            .push(OverusedReferenceFact { span, name });
    }

    pub(crate) fn add_always_failing_try_block(&mut self, span: Span) {
        self.always_failing_try_blocks.push(span);
    }

    pub(crate) fn add_expression_only_fstring(&mut self, span: Span, needs_parens: bool) {
        self.expression_only_fstrings
            .push(ExpressionOnlyFstringFact { span, needs_parens });
    }

    pub(crate) fn add_redundant_pipeline_placeholder(&mut self, span: Span) {
        self.redundant_pipeline_placeholders.push(span);
    }

    pub(crate) fn add_unprefixed_fstring(&mut self, span: Span, first_hole_name: String) {
        self.unprefixed_fstrings.push(UnprefixedFstringFact {
            span,
            first_hole_name,
        });
    }

    pub(crate) fn add_usage(&mut self, usage_span: Span, definition_span: Span) {
        self.usages.insert(Usage {
            usage_span,
            definition_span,
        });
    }

    pub(crate) fn link_methods(&mut self, implementing: Span, required: Span) {
        self.usages.link_methods(implementing, required);
    }

    pub(crate) fn add_suggested_name(&mut self, package_id: String, name: String) {
        self.suggested_names
            .entry(package_id)
            .or_default()
            .insert(name);
    }

    pub(crate) fn copy_bindings(&mut self, from: &Facts, ids: impl IntoIterator<Item = BindingId>) {
        self.bindings.extend(
            ids.into_iter()
                .filter_map(|id| from.bindings.get(&id).map(|fact| (id, fact.clone()))),
        );
    }

    pub(crate) fn binding(&self, id: BindingId) -> Option<&BindingFact> {
        self.bindings.get(&id)
    }

    pub(crate) fn into_parts(self) -> FactParts {
        FactParts {
            bindings: self.bindings,
            usages: self.usages,
            checked_bodies: self.checked_bodies,
            selections: self.selections,
            dead_code: self.dead_code,
            overused_references: self.overused_references,
            always_failing_try_blocks: self.always_failing_try_blocks,
            expression_only_fstrings: self.expression_only_fstrings,
            redundant_pipeline_placeholders: self.redundant_pipeline_placeholders,
            unprefixed_fstrings: self.unprefixed_fstrings,
            interface_satisfied_methods: self.interface_satisfied_methods,
            suggested_names: self.suggested_names,
            pattern_error_spans: self.pattern_error_spans,
            pattern_positions: self.pattern_positions,
            rejected_binary_spans: self.rejected_binary_spans,
            function_spans: self.function_spans,
            files_with_unspellable_types: self.files_with_unspellable_types,
            lambdas_in_go_function_slots: self.lambdas_in_go_function_slots,
        }
    }

    pub(crate) fn mark_file_with_unspellable_types(&mut self, file_id: u32) {
        self.files_with_unspellable_types.insert(file_id);
    }

    pub(crate) fn files_with_unspellable_types(&self) -> &FxHashSet<u32> {
        &self.files_with_unspellable_types
    }

    pub(crate) fn add_rejected_binary_span(&mut self, span: Span) {
        self.rejected_binary_spans.insert(span);
    }

    pub(crate) fn add_pattern_error_span(&mut self, span: Span) {
        self.pattern_error_spans.insert(span);
    }

    pub(crate) fn add_pattern_scrutinee(&mut self, pattern: Span, scrutinee: Type) {
        self.pattern_scrutinees.push((pattern, scrutinee));
    }

    pub(crate) fn add_interface_pattern_positions(
        &mut self,
        mut resolve: impl FnMut(&mut Type),
        store: &Store,
    ) {
        for (pattern, mut scrutinee) in mem::take(&mut self.pattern_scrutinees) {
            resolve(&mut scrutinee);
            if let Some(interface) = store.interface_of(&scrutinee) {
                self.pattern_positions.insert_interface(pattern, interface);
            }
        }
    }

    pub(crate) fn add_generic_call_obligation(&mut self, obligation: GenericCallObligation) {
        self.package_obligations.generic_calls.push(obligation);
    }

    pub(crate) fn add_generic_bound_obligation(&mut self, obligation: GenericBoundObligation) {
        self.package_obligations.generic_bounds.push(obligation);
    }

    pub(crate) fn take_generic_bound_obligations(&mut self) -> Vec<GenericBoundObligation> {
        mem::take(&mut self.package_obligations.generic_bounds)
    }

    pub(crate) fn add_empty_collection_obligation(
        &mut self,
        obligation: EmptyCollectionObligation,
    ) {
        self.package_obligations.empty_collections.push(obligation);
    }

    pub(crate) fn add_empty_slice_literal_obligation(
        &mut self,
        obligation: EmptySliceLiteralObligation,
    ) {
        self.package_obligations
            .empty_slice_literals
            .push(obligation);
    }

    pub(crate) fn add_slice_make_obligation(&mut self, obligation: SliceMakeObligation) {
        self.package_obligations.slice_makes.push(obligation);
    }

    pub(crate) fn walk_obligation_types_mut(&mut self, visitor: impl FnMut(&mut Type)) {
        self.package_obligations.walk_types_mut(visitor);
    }

    pub(crate) fn add_conformance<'d>(
        &mut self,
        witness: ConformanceWitness,
        lookup: impl Fn(&str) -> Option<&'d Definition>,
    ) {
        self.conformances.insert(witness, lookup);
    }

    pub(crate) fn conformances(&self) -> &ConformanceIndex {
        &self.conformances
    }

    pub(crate) fn walk_conformance_types_mut<'d>(
        &mut self,
        visitor: impl FnMut(&mut Type),
        lookup: impl Fn(&str) -> Option<&'d Definition>,
    ) {
        self.conformances.visit_types_mut(visitor, lookup);
    }

    pub(crate) fn add_range_kind(&mut self, range: ExpressionId, kind: RangeKind) {
        self.checked_bodies.insert_range_kind(range, kind);
    }

    pub(crate) fn add_iterable_kind(&mut self, for_loop: ExpressionId, kind: IterableKind) {
        self.checked_bodies.insert_iterable_kind(for_loop, kind);
    }

    pub(crate) fn add_receiver_generics(
        &mut self,
        impl_block: ExpressionId,
        generics: Vec<(EcoString, Vec<Type>)>,
    ) {
        self.checked_bodies
            .insert_receiver_generics(impl_block, generics);
    }

    pub(crate) fn merge_checked_bodies(&mut self, bodies: CheckedBodiesBuilder) {
        self.checked_bodies.merge(bodies);
    }

    pub(crate) fn add_selected_equality(
        &mut self,
        expression: ExpressionId,
        recipe: EqualityRecipe,
    ) {
        self.selections.equalities.insert(expression, recipe);
    }

    pub(crate) fn add_selected_operation(
        &mut self,
        callee: ExpressionId,
        operation: CallOperation,
    ) {
        self.selections.operations.insert(callee, operation);
    }

    pub(crate) fn add_lambdas_in_go_function_slots(
        &mut self,
        lambdas: impl IntoIterator<Item = ExpressionId>,
    ) {
        self.lambdas_in_go_function_slots.extend(lambdas);
    }

    pub(crate) fn add_value_use(&mut self, obligation: ValueUseObligation) {
        self.value_uses.uses.push(obligation);
    }

    pub(crate) fn add_callee(&mut self, key: ValueUseKey, callee: CheckedCallee) {
        self.value_uses.callees.push((key, callee));
    }

    pub(crate) fn add_receiver_coercion(&mut self, key: ValueUseKey, coercion: ReceiverCoercion) {
        self.value_uses.receiver_coercions.push((key, coercion));
    }

    pub(crate) fn add_field_selection(&mut self, key: FieldKey, selection: FieldSelection) {
        self.value_uses.field_selections.push((key, selection));
    }

    pub(crate) fn add_implicit_unit(&mut self, if_let: ExpressionId, unit: ExpressionId) {
        self.value_uses.implicit_units.push((if_let, unit));
    }

    pub(crate) fn add_operand_conversion(
        &mut self,
        binary: ExpressionId,
        conversion: OperandConversion,
    ) {
        self.value_uses
            .operand_conversions
            .push((binary, conversion));
    }

    pub(crate) fn add_struct_literal(
        &mut self,
        literal: ExpressionId,
        record: CheckedStructLiteral,
    ) {
        self.value_uses.struct_literals.push((literal, record));
    }

    pub(crate) fn reject_value_at(&mut self, span: Span) {
        self.value_uses.rejected_values.push(span);
    }

    pub(crate) fn add_selected_witnesses(
        &mut self,
        witnesses: impl IntoIterator<Item = ConformanceWitness>,
    ) {
        self.value_uses.selected_witnesses.extend(witnesses);
    }

    pub(crate) fn selected_witness_count(&self) -> usize {
        self.value_uses.selected_witnesses.len()
    }

    pub(crate) fn take_selected_witnesses_from(&mut self, start: usize) -> Vec<ConformanceWitness> {
        self.value_uses.selected_witnesses.split_off(start)
    }

    pub(crate) fn attach_witnesses(
        &mut self,
        values: &[ValueUseKey],
        witnesses: &[ConformanceWitness],
    ) {
        for obligation in &mut self.value_uses.uses {
            if values.contains(&obligation.key) {
                obligation.witnesses.extend_from_slice(witnesses);
            }
        }
    }

    pub(crate) fn take_value_uses(&mut self) -> ValueUseObligations {
        mem::take(&mut self.value_uses)
    }

    pub(crate) fn walk_value_use_types_mut(&mut self, visitor: impl FnMut(&mut Type)) {
        self.value_uses.walk_types_mut(visitor);
    }

    pub(crate) fn mark_method_used_for_interface(
        &mut self,
        package_id: String,
        method_name: String,
        impl_type_name: String,
        matches_by_source_name: bool,
    ) {
        self.interface_satisfied_methods
            .entry(package_id)
            .or_default()
            .entry(method_name)
            .or_default()
            .record(impl_type_name, matches_by_source_name);
    }

    pub(crate) fn merge(&mut self, other: Facts) {
        debug_assert!(
            Arc::ptr_eq(&self.allocator, &other.allocator),
            "Facts::merge requires a shared BindingIdAllocator",
        );

        let Facts {
            allocator: _,
            bindings,
            dead_code,
            overused_references,
            always_failing_try_blocks,
            expression_only_fstrings,
            redundant_pipeline_placeholders,
            unprefixed_fstrings,
            package_obligations,
            pattern_error_spans,
            pattern_scrutinees,
            pattern_positions,
            rejected_binary_spans,
            function_spans,
            files_with_unspellable_types,
            lambdas_in_go_function_slots,
            usages,
            interface_satisfied_methods,
            conformances,
            checked_bodies,
            selections,
            value_uses,
            suggested_names,
        } = other;

        self.bindings.extend(bindings);
        self.dead_code.extend(dead_code);
        self.overused_references.extend(overused_references);
        self.always_failing_try_blocks
            .extend(always_failing_try_blocks);
        self.expression_only_fstrings
            .extend(expression_only_fstrings);
        self.redundant_pipeline_placeholders
            .extend(redundant_pipeline_placeholders);
        self.unprefixed_fstrings.extend(unprefixed_fstrings);
        self.package_obligations.merge(package_obligations);
        self.pattern_error_spans.extend(pattern_error_spans);
        self.pattern_scrutinees.extend(pattern_scrutinees);
        self.pattern_positions.merge(pattern_positions);
        self.rejected_binary_spans.extend(rejected_binary_spans);
        self.function_spans.extend(function_spans);
        self.files_with_unspellable_types
            .extend(files_with_unspellable_types);
        self.lambdas_in_go_function_slots
            .extend(lambdas_in_go_function_slots);

        self.usages.merge(usages);
        self.conformances.merge(conformances);
        self.checked_bodies.merge(checked_bodies);
        self.selections.operations.extend(selections.operations);
        self.selections.equalities.extend(selections.equalities);
        self.value_uses.merge(value_uses);

        for (package_id, methods) in interface_satisfied_methods {
            let existing_methods = self
                .interface_satisfied_methods
                .entry(package_id)
                .or_default();
            for (method_name, satisfactions) in methods {
                existing_methods
                    .entry(method_name)
                    .or_default()
                    .merge(satisfactions);
            }
        }

        for (package_id, names) in suggested_names {
            self.suggested_names
                .entry(package_id)
                .or_default()
                .extend(names);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExpressionOnlyFstringFact {
    pub(crate) span: Span,
    pub(crate) needs_parens: bool,
}

#[derive(Debug, Clone)]
pub struct UnprefixedFstringFact {
    pub(crate) span: Span,
    pub(crate) first_hole_name: String,
}

#[derive(Debug, Clone)]
pub struct BindingFact {
    pub name: String,
    pub span: Span,
    pub kind: BindingKind,
    pub used: bool,
    pub mutation: Option<BindingMutation>,
    pub origin: BindingOrigin,
    pub shadows: Option<Span>,
    pub hides: Option<BindingId>,
}

#[derive(Debug, Clone, Copy)]
pub enum BindingOrigin {
    Name {
        in_typedef_file: bool,
        shorthand_field: bool,
    },
    AsAlias {
        shorthand_field: bool,
    },
}

impl BindingOrigin {
    pub(crate) fn in_typedef_file(self) -> bool {
        matches!(
            self,
            Self::Name {
                in_typedef_file: true,
                ..
            }
        )
    }

    pub(crate) fn is_struct_field(self) -> bool {
        match self {
            Self::Name {
                shorthand_field, ..
            }
            | Self::AsAlias { shorthand_field } => shorthand_field,
        }
    }

    pub(crate) fn is_as_alias(self) -> bool {
        matches!(self, Self::AsAlias { .. })
    }
}

#[derive(Debug, Clone)]
pub struct DeadCodeFact {
    pub(crate) span: Span,
    pub(crate) cause: DeadCodeCause,
}

#[derive(Debug, Clone)]
pub struct OverusedReferenceFact {
    pub(crate) span: Span,
    pub(crate) name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Usage {
    pub usage_span: Span,
    pub definition_span: Span,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Selections {
    pub(crate) operations: FxHashMap<ExpressionId, CallOperation>,
    pub(crate) equalities: FxHashMap<ExpressionId, EqualityRecipe>,
}

impl Selections {
    pub(crate) fn call_operation(&self, expression: &Expression) -> Option<&CallOperation> {
        let Expression::Call {
            expression: callee, ..
        } = expression.unwrap_parens()
        else {
            return None;
        };
        self.operations.get(&callee.unwrap_value_wrappers().id())
    }

    pub(crate) fn equality(&self, expression: ExpressionId) -> Option<&EqualityRecipe> {
        self.equalities.get(&expression)
    }
}
