use crate::model::facts::interface_satisfactions::{
    InterfaceSatisfaction, InterfaceSatisfiedMethods, satisfactions_of,
};
use crate::model::facts::obligations::{
    CalleeObligation, EmptyCollectionObligation, EmptySliceLiteralObligation,
    GenericBoundObligation, GenericCallObligation, PackageObligations, SliceMakeObligation,
    ValueUseMode, ValueUseObligation, ValueUseObligations,
};
use syntax::collections::DenseMap;
use syntax::program::{
    BindingMutation, CallOperation, CheckedBodiesBuilder, CheckedStructLiteral, ConformanceIndex,
    ConformanceKey, ConformanceWitness, EqualityRecipe, FieldKey, FieldSelection, PatternPositions,
    ValueUseKey,
};
use syntax::resolution::ReceiverCoercion;
mod usages;
pub(crate) use usages::UsageFacts;
pub use usages::UsageIndex;

use rustc_hash::{FxHashMap, FxHashSet};
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syntax::EcoString;
use syntax::ast::{
    BindingId, BindingKind, DeadCodeCause, Expression, ExpressionId, OwnerName, Span,
};
use syntax::types::{IterableKind, RangeKind, Symbol, Type};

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

#[derive(Debug, Default)]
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
    pub(crate) parenthesized_conditions: Vec<ParenthesizedConditionFact>,
    pub(crate) unprefixed_fstrings: Vec<UnprefixedFstringFact>,
    pub(crate) interface_satisfied_methods: InterfaceSatisfiedMethods,
    pub(crate) suggested_names: FxHashMap<String, FxHashSet<String>>,
    pub(crate) pattern_error_spans: FxHashSet<Span>,
    pub(crate) pattern_positions: PatternPositions,
    pub(crate) rejected_binaries: FxHashSet<ExpressionId>,
    pub(crate) rejected_qualifiers: Vec<RejectedQualifierFact>,
    pub(crate) function_spans: Vec<Span>,
    pub(crate) files_with_unspellable_types: FxHashSet<u32>,
    pub(crate) lambdas_in_go_function_slots: FxHashSet<ExpressionId>,
}

impl FactParts {
    fn merge(&mut self, other: FactParts) {
        let FactParts {
            bindings,
            usages,
            checked_bodies,
            selections,
            dead_code,
            overused_references,
            always_failing_try_blocks,
            expression_only_fstrings,
            redundant_pipeline_placeholders,
            parenthesized_conditions,
            unprefixed_fstrings,
            interface_satisfied_methods,
            suggested_names,
            pattern_error_spans,
            pattern_positions,
            rejected_binaries,
            rejected_qualifiers,
            function_spans,
            files_with_unspellable_types,
            lambdas_in_go_function_slots,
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
        self.parenthesized_conditions
            .extend(parenthesized_conditions);
        self.unprefixed_fstrings.extend(unprefixed_fstrings);
        self.pattern_error_spans.extend(pattern_error_spans);
        self.pattern_positions.merge(pattern_positions);
        self.rejected_binaries.extend(rejected_binaries);
        self.rejected_qualifiers.extend(rejected_qualifiers);
        self.function_spans.extend(function_spans);
        self.files_with_unspellable_types
            .extend(files_with_unspellable_types);
        self.lambdas_in_go_function_slots
            .extend(lambdas_in_go_function_slots);

        self.usages.merge(usages);
        self.checked_bodies.merge(checked_bodies);
        self.selections.operations.extend(selections.operations);
        self.selections.equalities.extend(selections.equalities);

        #[expect(clippy::iter_over_hash_type)]
        for (package_id, methods) in interface_satisfied_methods {
            let existing_methods = self
                .interface_satisfied_methods
                .entry(package_id)
                .or_default();
            #[expect(clippy::iter_over_hash_type)]
            for (method_name, satisfactions) in methods {
                existing_methods
                    .entry(method_name)
                    .or_default()
                    .merge(satisfactions);
            }
        }

        #[expect(clippy::iter_over_hash_type)]
        for (package_id, names) in suggested_names {
            self.suggested_names
                .entry(package_id)
                .or_default()
                .extend(names);
        }
    }
}

#[derive(Debug)]
pub struct Facts {
    allocator: Arc<BindingIdAllocator>,
    conformances: ConformanceIndex,
    conformance_keys_to_freeze: Vec<ConformanceKey>,
    value_uses: ValueUseObligations,
    package_obligations: PackageObligations,
    pattern_scrutinees: Vec<(Span, Type)>,
    parts: FactParts,
}

impl Facts {
    pub(crate) fn new(allocator: Arc<BindingIdAllocator>) -> Self {
        Self {
            allocator,
            conformances: ConformanceIndex::default(),
            conformance_keys_to_freeze: Vec::new(),
            value_uses: ValueUseObligations::default(),
            package_obligations: PackageObligations::default(),
            pattern_scrutinees: Vec::new(),
            parts: FactParts::default(),
        }
    }

    pub(crate) fn allocator(&self) -> Arc<BindingIdAllocator> {
        Arc::clone(&self.allocator)
    }

    pub(crate) fn package_obligations(&self) -> &PackageObligations {
        &self.package_obligations
    }

    pub(crate) fn add_binding(
        &mut self,
        site: BindingSite,
        kind: BindingKind,
        origin: BindingOrigin,
        shadows: Option<Span>,
    ) -> BindingId {
        let BindingSite {
            name,
            span,
            ty,
            scope,
        } = site;
        let id = self.allocator.reserve();
        self.parts.bindings.insert(
            id,
            BindingFact {
                name,
                span,
                ty,
                scope,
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
        if let Some(fact) = self.parts.bindings.get_mut(&id) {
            fact.hides = Some(hidden);
        }
    }

    pub(crate) fn start_binding_scope_at(&mut self, id: BindingId, offset: u32) {
        if let Some(fact) = self.parts.bindings.get_mut(&id) {
            fact.scope = fact.scope.map(|scope| scope.starting_at(offset));
        }
    }

    pub(crate) fn binding_count(&self) -> usize {
        self.parts.bindings.len()
    }

    pub(crate) fn walk_binding_types_mut(
        &mut self,
        first: usize,
        mut visitor: impl FnMut(&mut Type),
    ) {
        for fact in self.parts.bindings.values_mut_from(first) {
            visitor(&mut fact.ty);
        }
    }

    pub(crate) fn binding_span(&self, id: BindingId) -> Option<Span> {
        self.parts.bindings.get(&id).map(|fact| fact.span)
    }

    pub(crate) fn mark_used(&mut self, id: BindingId) {
        if let Some(fact) = self.parts.bindings.get_mut(&id) {
            fact.used = true;
        }
    }

    pub(crate) fn mark_mutated_directly(&mut self, id: BindingId) {
        if let Some(fact) = self.parts.bindings.get_mut(&id) {
            fact.mutation = Some(fact.mutation.map_or(BindingMutation::Direct, |mutation| {
                mutation.merged_with(BindingMutation::Direct)
            }));
        }
    }

    pub(crate) fn mark_written_through(&mut self, id: BindingId) {
        if let Some(fact) = self.parts.bindings.get_mut(&id) {
            fact.mutation = Some(
                fact.mutation
                    .map_or(BindingMutation::ThroughReference, |mutation| {
                        mutation.merged_with(BindingMutation::ThroughReference)
                    }),
            );
        }
    }

    pub(crate) fn mark_alias_mutated(&mut self, id: BindingId) {
        if let Some(fact) = self.parts.bindings.get_mut(&id) {
            fact.mutation = Some(
                fact.mutation
                    .map_or(BindingMutation::ThroughAlias, |mutation| {
                        mutation.merged_with(BindingMutation::ThroughAlias)
                    }),
            );
        }
    }

    pub(crate) fn add_function_span(&mut self, span: Span) {
        self.parts.function_spans.push(span);
    }

    pub(crate) fn binding_checkpoint(&self) -> BindingId {
        self.allocator.snapshot()
    }

    pub(crate) fn remove_bindings_from(&mut self, checkpoint: BindingId) {
        self.parts.bindings.retain(|id, _| *id < checkpoint);
    }

    pub(crate) fn add_dead_code(&mut self, span: Span, cause: DeadCodeCause) {
        self.parts.dead_code.push(DeadCodeFact { span, cause });
    }

    pub(crate) fn add_overused_reference(&mut self, span: Span, name: Option<String>) {
        self.parts
            .overused_references
            .push(OverusedReferenceFact { span, name });
    }

    pub(crate) fn add_always_failing_try_block(&mut self, span: Span) {
        self.parts.always_failing_try_blocks.push(span);
    }

    pub(crate) fn add_expression_only_fstring(&mut self, span: Span, needs_parens: bool) {
        self.parts
            .expression_only_fstrings
            .push(ExpressionOnlyFstringFact { span, needs_parens });
    }

    pub(crate) fn add_redundant_pipeline_placeholder(&mut self, span: Span) {
        self.parts.redundant_pipeline_placeholders.push(span);
    }

    pub(crate) fn add_parenthesized_condition(&mut self, fact: ParenthesizedConditionFact) {
        self.parts.parenthesized_conditions.push(fact);
    }

    pub(crate) fn add_unprefixed_fstring(&mut self, span: Span, first_hole_name: String) {
        self.parts.unprefixed_fstrings.push(UnprefixedFstringFact {
            span,
            first_hole_name,
        });
    }

    pub(crate) fn add_usage(&mut self, usage_span: Span, definition_span: Span) {
        self.parts.usages.insert(Usage {
            usage_span,
            definition_span,
        });
    }

    pub(crate) fn link_methods(&mut self, implementing: Span, required: Span) {
        self.parts.usages.link_methods(implementing, required);
    }

    pub(crate) fn add_suggested_name(&mut self, package_id: String, name: String) {
        self.parts
            .suggested_names
            .entry(package_id)
            .or_default()
            .insert(name);
    }

    pub(crate) fn copy_bindings(&mut self, from: &Facts, ids: impl IntoIterator<Item = BindingId>) {
        self.parts.bindings.extend(
            ids.into_iter()
                .filter_map(|id| from.parts.bindings.get(&id).map(|fact| (id, fact.clone()))),
        );
    }

    pub(crate) fn binding(&self, id: BindingId) -> Option<&BindingFact> {
        self.parts.bindings.get(&id)
    }

    pub(crate) fn into_parts(self) -> FactParts {
        self.parts
    }

    pub(crate) fn mark_file_with_unspellable_types(&mut self, file_id: u32) {
        self.parts.files_with_unspellable_types.insert(file_id);
    }

    pub(crate) fn files_with_unspellable_types(&self) -> &FxHashSet<u32> {
        &self.parts.files_with_unspellable_types
    }

    pub(crate) fn add_rejected_binary(&mut self, id: ExpressionId) {
        self.parts.rejected_binaries.insert(id);
    }

    pub(crate) fn add_rejected_qualifier(&mut self, fact: RejectedQualifierFact) {
        self.parts.rejected_qualifiers.push(fact);
    }

    pub(crate) fn add_pattern_error_span(&mut self, span: Span) {
        self.parts.pattern_error_spans.insert(span);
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
            if store.is_interface(&scrutinee) {
                self.parts
                    .pattern_positions
                    .insert_interface(pattern, scrutinee);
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
        self.package_obligations.take_generic_bounds()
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

    pub(crate) fn walk_obligation_types_to_freeze_mut(&mut self, visitor: impl FnMut(&mut Type)) {
        self.package_obligations.walk_types_to_freeze_mut(visitor);
    }

    pub(crate) fn add_conformance(&mut self, witness: ConformanceWitness) {
        let key = self.conformances.insert(witness);
        self.conformance_keys_to_freeze.push(key);
    }

    pub(crate) fn conformances(&self) -> &ConformanceIndex {
        &self.conformances
    }

    pub(crate) fn walk_conformance_types_to_freeze_mut(
        &mut self,
        mut visitor: impl FnMut(&mut Type),
    ) {
        for key in mem::take(&mut self.conformance_keys_to_freeze) {
            let Some(mut witness) = self.conformances.remove(&key) else {
                continue;
            };
            let mut has_variables = false;
            witness.visit_types_mut(|ty| {
                visitor(ty);
                has_variables |= ty.has_variables();
            });
            let key = self.conformances.insert(witness);
            if has_variables {
                self.conformance_keys_to_freeze.push(key);
            }
        }
    }

    pub(crate) fn add_range_kind(&mut self, range: ExpressionId, kind: RangeKind) {
        self.parts.checked_bodies.insert_range_kind(range, kind);
    }

    pub(crate) fn add_iterable_kind(&mut self, for_loop: ExpressionId, kind: IterableKind) {
        self.parts
            .checked_bodies
            .insert_iterable_kind(for_loop, kind);
    }

    pub(crate) fn add_receiver_generics(
        &mut self,
        impl_block: ExpressionId,
        generics: Vec<(EcoString, Vec<Type>)>,
    ) {
        self.parts
            .checked_bodies
            .insert_receiver_generics(impl_block, generics);
    }

    pub(crate) fn merge_checked_bodies(&mut self, bodies: CheckedBodiesBuilder) {
        self.parts.checked_bodies.merge(bodies);
    }

    pub(crate) fn add_selected_equality(
        &mut self,
        expression: ExpressionId,
        recipe: EqualityRecipe,
    ) {
        self.parts.selections.equalities.insert(expression, recipe);
    }

    pub(crate) fn add_written_owner(&mut self, call: ExpressionId, owner: OwnerName) {
        self.parts.usages.insert_written_owner(call, owner);
    }

    pub(crate) fn add_selected_operation(
        &mut self,
        callee: ExpressionId,
        operation: CallOperation,
    ) {
        self.parts.selections.operations.insert(callee, operation);
    }

    pub(crate) fn call_operation(&self, call: &Expression) -> Option<&CallOperation> {
        self.parts.selections.call_operation(call)
    }

    pub(crate) fn add_lambdas_in_go_function_slots(
        &mut self,
        lambdas: impl IntoIterator<Item = ExpressionId>,
    ) {
        self.parts.lambdas_in_go_function_slots.extend(lambdas);
    }

    pub(crate) fn add_value_use(
        &mut self,
        obligation: ValueUseObligation,
    ) -> Result<(), ValueUseKey> {
        self.value_uses.add_use(obligation)
    }

    pub(crate) fn set_value_use_mode(&mut self, key: ValueUseKey, mode: ValueUseMode) {
        if let Some(obligation) = self.value_uses.use_mut(&key) {
            obligation.mode = mode;
        }
    }

    pub(crate) fn add_value_suppliers(&mut self, owner: ExpressionId, values: Vec<ValueUseKey>) {
        self.value_uses
            .suppliers
            .entry(owner)
            .or_default()
            .extend(values);
    }

    pub(crate) fn add_equality_obligation(
        &mut self,
        expression: ExpressionId,
        ty: Type,
        kind: obligations::EqualityUse,
    ) {
        self.value_uses
            .equalities
            .push(obligations::EqualityObligation {
                expression,
                ty,
                kind,
            });
    }

    pub(crate) fn add_failure_target(&mut self, key: ValueUseKey, source: Type, target: Type) {
        self.value_uses.failure_targets.push((key, source, target));
    }

    pub(crate) fn add_callee(&mut self, key: ValueUseKey, callee: CalleeObligation) {
        self.value_uses.add_callee(key, callee);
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
        for value in values {
            if let Some(obligation) = self.value_uses.use_mut(value) {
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

    pub(crate) fn interface_satisfactions_of(
        &self,
        package_id: &str,
    ) -> Vec<InterfaceSatisfaction> {
        satisfactions_of(&self.parts.interface_satisfied_methods, package_id)
    }

    pub(crate) fn mark_method_used_for_interface(
        &mut self,
        writer_package_id: String,
        package_id: String,
        method_name: String,
        impl_type_name: String,
        matches_by_source_name: bool,
    ) {
        self.parts
            .interface_satisfied_methods
            .entry(package_id)
            .or_default()
            .entry(method_name)
            .or_default()
            .record(impl_type_name, writer_package_id, matches_by_source_name);
    }

    pub(crate) fn merge(&mut self, other: Facts) {
        debug_assert!(
            Arc::ptr_eq(&self.allocator, &other.allocator),
            "Facts::merge requires a shared BindingIdAllocator",
        );

        let Facts {
            allocator: _,
            conformances,
            conformance_keys_to_freeze,
            value_uses,
            package_obligations,
            pattern_scrutinees,
            parts,
        } = other;

        self.conformances.merge(conformances);
        self.conformance_keys_to_freeze
            .extend(conformance_keys_to_freeze);
        self.value_uses.merge(value_uses);
        self.package_obligations.merge(package_obligations);
        self.pattern_scrutinees.extend(pattern_scrutinees);
        self.parts.merge(parts);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExpressionOnlyFstringFact {
    pub(crate) span: Span,
    pub(crate) needs_parens: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ParenthesizedConditionFact {
    pub(crate) span: Span,
    pub(crate) inner: Span,
    pub(crate) keyword: &'static str,
}

#[derive(Debug, Clone)]
pub struct RejectedQualifierFact {
    pub(crate) written: OwnerName,
    pub(crate) target: Symbol,
    pub(crate) member: EcoString,
}

#[derive(Debug, Clone)]
pub struct UnprefixedFstringFact {
    pub(crate) span: Span,
    pub(crate) first_hole_name: String,
}

pub(crate) struct BindingSite {
    pub(crate) name: String,
    pub(crate) span: Span,
    pub(crate) ty: Type,
    pub(crate) scope: Option<Span>,
}

#[derive(Debug, Clone)]
pub struct BindingFact {
    pub name: String,
    pub span: Span,
    pub ty: Type,
    pub scope: Option<Span>,
    pub kind: BindingKind,
    pub used: bool,
    pub mutation: Option<BindingMutation>,
    pub origin: BindingOrigin,
    pub shadows: Option<Span>,
    pub hides: Option<BindingId>,
}

#[derive(Debug, Clone, Copy)]
pub enum BindingOrigin {
    Name { shorthand_field: bool },
    AsAlias { shorthand_field: bool },
}

impl BindingOrigin {
    pub(crate) fn is_struct_field(self) -> bool {
        match self {
            Self::Name { shorthand_field } | Self::AsAlias { shorthand_field } => shorthand_field,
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
        } = expression
        else {
            return None;
        };
        self.operations.get(&callee.unwrap_value_wrappers().id())
    }

    pub(crate) fn equality(&self, expression: ExpressionId) -> Option<&EqualityRecipe> {
        self.equalities.get(&expression)
    }
}
