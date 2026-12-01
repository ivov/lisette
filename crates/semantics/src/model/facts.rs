use syntax::collections::DenseMap;
use syntax::program::{
    CallOperation, CheckedBodiesBuilder, CheckedCallee, CheckedStructLiteral, ConformanceIndex,
    ConformanceWitness, EqualityRecipe, FieldKey, FieldSelection, PatternPositions,
    ReceiverCoercion, ValueUseKey,
};
mod usages;
pub use usages::{UsageFacts, UsageIndex};

use rustc_hash::{FxHashMap, FxHashSet};
use std::mem;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syntax::EcoString;
use syntax::ast::{BindingId, BindingKind, DeadCodeCause, Expression, ExpressionId, Span};
use syntax::program::{BindingMutation, Definition, OperandConversion};
use syntax::types::{IterableKind, RangeKind, Type};

use crate::model::store::Store;

#[derive(Debug, Default)]
pub struct BindingIdAllocator {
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
    pub(crate) type_error_spans: FxHashSet<Span>,
    pub(crate) function_spans: Vec<Span>,
    pub(crate) files_with_unspellable_types: FxHashSet<u32>,
    pub(crate) lambdas_in_go_function_slots: FxHashSet<ExpressionId>,
}

#[derive(Debug)]
pub struct Facts {
    allocator: Arc<BindingIdAllocator>,

    // Retained after analysis for editor tooling.
    bindings: DenseMap<BindingId, BindingFact>,
    usages: UsageFacts,
    conformances: ConformanceIndex,
    checked_bodies: CheckedBodiesBuilder,
    selections: Selections,

    /// Value uses of the file under inference, finalized when it is frozen.
    value_uses: ValueUseObligations,

    dead_code: Vec<DeadCodeFact>,
    overused_references: Vec<OverusedReferenceFact>,
    always_failing_try_blocks: Vec<Span>,
    expression_only_fstrings: Vec<ExpressionOnlyFstringFact>,
    redundant_pipeline_placeholders: Vec<Span>,
    unprefixed_fstrings: Vec<UnprefixedFstringFact>,
    interface_satisfied_methods: FxHashMap<String, FxHashMap<String, InterfaceSatisfactions>>,

    suggested_names: FxHashMap<String, FxHashSet<String>>,

    deferred: DeferredChecks,

    /// Patterns the checker rejected. Pattern checks skip them.
    pattern_error_spans: FxHashSet<Span>,

    pattern_scrutinees: Vec<(Span, Type)>,
    pattern_positions: PatternPositions,

    /// Spans of binary expressions the checker rejected, so lints can skip them.
    type_error_spans: FxHashSet<Span>,

    /// Span of every inferred function, so lints can attribute errors to
    /// the containing function.
    function_spans: Vec<Span>,

    files_with_unspellable_types: FxHashSet<u32>,

    lambdas_in_go_function_slots: FxHashSet<ExpressionId>,
}

#[derive(Debug, Default)]
pub(crate) struct ValueUseObligations {
    pub(crate) uses: Vec<ValueUseObligation>,
    /// The callees that the checker selected.
    pub(crate) callees: Vec<(ValueUseKey, CheckedCallee)>,
    /// The method receivers whose reference the checker changed.
    pub(crate) receivers: Vec<(ValueUseKey, ReceiverCoercion)>,
    /// Conformances selected since the innermost open value use began.
    pub(crate) selected_witnesses: Vec<ConformanceWitness>,
    /// Each `if let` with no `else`, with the unit value it produces when its pattern does not match.
    pub(crate) implicit_units: Vec<(ExpressionId, ExpressionId)>,
    /// Each binary expression with an operand that converts to the type of the other operand.
    pub(crate) operand_conversions: Vec<(ExpressionId, OperandConversion)>,
    pub(crate) struct_literals: Vec<(ExpressionId, CheckedStructLiteral)>,
    pub(crate) field_selections: Vec<(FieldKey, FieldSelection)>,
}

#[derive(Debug, Clone)]
pub(crate) struct ValueUseObligation {
    pub(crate) key: ValueUseKey,
    pub(crate) source: Option<Type>,
    pub(crate) slot: Type,
    /// The conformances that the checker selected while it accepted this value.
    pub(crate) witnesses: Vec<ConformanceWitness>,
}

impl ValueUseObligations {
    fn merge(&mut self, other: Self) {
        self.uses.extend(other.uses);
        self.callees.extend(other.callees);
        self.receivers.extend(other.receivers);
        self.selected_witnesses.extend(other.selected_witnesses);
        self.implicit_units.extend(other.implicit_units);
        self.operand_conversions.extend(other.operand_conversions);
        self.struct_literals.extend(other.struct_literals);
        self.field_selections.extend(other.field_selections);
    }

    pub(crate) fn visit_types_mut(&mut self, mut visit: impl FnMut(&mut Type)) {
        for obligation in &mut self.uses {
            if let Some(source) = &mut obligation.source {
                visit(source);
            }
            visit(&mut obligation.slot);
            for witness in &mut obligation.witnesses {
                witness.visit_types_mut(&mut visit);
            }
        }
        for (_, callee) in &mut self.callees {
            callee.type_arguments.types_mut().for_each(&mut visit);
            if let CallOperation::BoundMethod { bound, requirement } = &mut callee.operation {
                visit(bound);
                visit(&mut requirement.ty);
            }
            if let Some(requirement) = &mut callee.interface_method {
                visit(&mut requirement.ty);
            }
        }
        for (_, literal) in &mut self.struct_literals {
            for (_, ty) in &mut literal.unset_fields {
                visit(ty);
            }
        }
        for (_, selection) in &mut self.field_selections {
            visit(&mut selection.declared_ty);
            selection.substitutions.types_mut().for_each(&mut visit);
        }
    }
}

#[derive(Debug, Default)]
pub struct DeferredChecks {
    pub generic_calls: Vec<GenericCallCheck>,
    pub generic_bounds: Vec<GenericBoundObligation>,
    pub empty_collections: Vec<EmptyCollectionCheck>,
    pub empty_literals: Vec<EmptyLiteralCheck>,
    pub slice_makes: Vec<SliceMakeCheck>,
}

impl DeferredChecks {
    fn merge(&mut self, other: Self) {
        let Self {
            generic_calls,
            generic_bounds,
            empty_collections,
            empty_literals,
            slice_makes,
        } = other;
        self.generic_calls.extend(generic_calls);
        self.generic_bounds.extend(generic_bounds);
        self.empty_collections.extend(empty_collections);
        self.empty_literals.extend(empty_literals);
        self.slice_makes.extend(slice_makes);
    }

    pub(crate) fn visit_types_mut(&mut self, mut visit: impl FnMut(&mut Type)) {
        let Self {
            generic_calls,
            generic_bounds,
            empty_collections,
            empty_literals,
            slice_makes,
        } = self;
        for check in generic_calls {
            visit(&mut check.ty);
        }
        for obligation in generic_bounds {
            let GenericBoundObligation {
                argument,
                required,
                origin,
                available_bounds,
                ..
            } = obligation;
            visit(argument);
            visit(required);
            if let GenericBoundOrigin::Construction {
                enclosing_return_type: Some(return_type),
                ..
            } = origin
            {
                visit(return_type);
            }
            for (_, bounds) in available_bounds {
                for bound in bounds {
                    visit(bound);
                }
            }
        }
        for check in empty_collections {
            visit(&mut check.ty);
        }
        for check in empty_literals {
            visit(&mut check.ty);
        }
        for check in slice_makes {
            visit(&mut check.ty);
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum InterfaceMatch {
    Structural,
    SpellingPinned,
}

#[derive(Debug, Default)]
pub struct InterfaceSatisfactions {
    impl_types: FxHashMap<String, InterfaceMatch>,
}

impl InterfaceSatisfactions {
    fn record(&mut self, impl_type_name: String, spelling_pinned: bool) {
        let match_kind = if spelling_pinned {
            InterfaceMatch::SpellingPinned
        } else {
            InterfaceMatch::Structural
        };
        self.impl_types
            .entry(impl_type_name)
            .and_modify(|existing| {
                if spelling_pinned {
                    *existing = InterfaceMatch::SpellingPinned;
                }
            })
            .or_insert(match_kind);
    }

    fn merge(&mut self, other: Self) {
        for (impl_type_name, match_kind) in other.impl_types {
            self.record(
                impl_type_name,
                matches!(match_kind, InterfaceMatch::SpellingPinned),
            );
        }
    }

    pub fn impl_type_names(&self) -> impl Iterator<Item = &str> {
        self.impl_types.keys().map(String::as_str)
    }

    pub(crate) fn spelling_pinned(&self, impl_type_name: &str) -> bool {
        matches!(
            self.impl_types.get(impl_type_name),
            Some(InterfaceMatch::SpellingPinned)
        )
    }
}

#[derive(Debug, Clone)]
pub struct GenericCallCheck {
    /// A type that must be fully resolved once inference finishes; if it still has
    /// unbound type variables, the call's generic parameter couldn't be inferred.
    pub ty: Type,
    pub span: Span,
    /// Qualifies `ty`'s variable ids, which are unique only per inference context.
    pub package_id: String,
}

#[derive(Debug, Clone)]
pub struct GenericBoundObligation {
    pub argument: Type,
    pub required: Type,
    pub span: Span,
    pub package_id: String,
    pub param_name: EcoString,
    pub(crate) available_bounds: Vec<(EcoString, Vec<Type>)>,
    pub origin: GenericBoundOrigin,
}

#[derive(Debug, Clone)]
pub enum GenericBoundOrigin {
    Construction {
        name: EcoString,
        enclosing_return_type: Option<Type>,
        has_equals_method: bool,
    },
    FunctionReference {
        name: EcoString,
        is_call: bool,
    },
    Written {
        name: EcoString,
        has_equals_method: bool,
    },
}

#[derive(Debug, Clone)]
pub struct EmptyCollectionCheck {
    pub name: String,
    pub ty: Type,
    pub span: Span,
    pub package_id: String,
}

/// An empty slice literal, rejected if its element type stays unbound.
#[derive(Debug, Clone)]
pub struct EmptyLiteralCheck {
    pub ty: Type,
    pub span: Span,
    pub package_id: String,
}

#[derive(Debug, Clone)]
pub struct SliceMakeCheck {
    pub ty: Type,
    pub span: Span,
    pub package_id: String,
    /// Recorded here because the check runs after inference, out of scope.
    pub param_bounds: Vec<(EcoString, Vec<Type>)>,
}

#[derive(Debug, Clone)]
pub struct StatementTailCheck {
    pub expected_ty: Type,
    pub span: Span,
}

impl Facts {
    pub fn new(allocator: Arc<BindingIdAllocator>) -> Self {
        Self {
            allocator,
            bindings: Default::default(),
            dead_code: Vec::new(),
            overused_references: Vec::new(),
            always_failing_try_blocks: Vec::new(),
            expression_only_fstrings: Vec::new(),
            redundant_pipeline_placeholders: Vec::new(),
            unprefixed_fstrings: Vec::new(),
            deferred: DeferredChecks::default(),
            pattern_error_spans: FxHashSet::default(),
            pattern_scrutinees: Vec::new(),
            pattern_positions: PatternPositions::default(),
            type_error_spans: FxHashSet::default(),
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

    pub(crate) fn deferred_checks(&self) -> &DeferredChecks {
        &self.deferred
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

    pub(crate) fn mark_mutated(&mut self, id: BindingId) {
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

    /// The binding is mutated through an alias (address taken, mutable
    /// capture, mut argument or receiver), so a call can rebind it.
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

    pub(crate) fn add_unprefixed_fstring(&mut self, span: Span, name: String) {
        self.unprefixed_fstrings
            .push(UnprefixedFstringFact { span, name });
    }

    pub(crate) fn add_usage(&mut self, usage_span: Span, definition_span: Span) {
        self.usages.insert(Usage {
            usage_span,
            definition_span,
        });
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
            type_error_spans: self.type_error_spans,
            function_spans: self.function_spans,
            files_with_unspellable_types: self.files_with_unspellable_types,
            lambdas_in_go_function_slots: self.lambdas_in_go_function_slots,
        }
    }

    pub(crate) fn mark_unspellable_types(&mut self, file_id: u32) {
        self.files_with_unspellable_types.insert(file_id);
    }

    pub(crate) fn files_with_unspellable_types(&self) -> &FxHashSet<u32> {
        &self.files_with_unspellable_types
    }

    pub(crate) fn add_type_error_span(&mut self, span: Span) {
        self.type_error_spans.insert(span);
    }

    pub(crate) fn add_pattern_error_span(&mut self, span: Span) {
        self.pattern_error_spans.insert(span);
    }

    pub(crate) fn add_pattern_scrutinee(&mut self, pattern: Span, scrutinee: Type) {
        self.pattern_scrutinees.push((pattern, scrutinee));
    }

    pub(crate) fn settle_pattern_positions(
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

    pub(crate) fn defer_generic_call(&mut self, check: GenericCallCheck) {
        self.deferred.generic_calls.push(check);
    }

    pub(crate) fn defer_generic_bound(&mut self, obligation: GenericBoundObligation) {
        self.deferred.generic_bounds.push(obligation);
    }

    pub(crate) fn take_generic_bounds(&mut self) -> Vec<GenericBoundObligation> {
        mem::take(&mut self.deferred.generic_bounds)
    }

    pub(crate) fn defer_empty_collection(&mut self, check: EmptyCollectionCheck) {
        self.deferred.empty_collections.push(check);
    }

    pub(crate) fn defer_empty_literal(&mut self, check: EmptyLiteralCheck) {
        self.deferred.empty_literals.push(check);
    }

    pub(crate) fn defer_slice_make(&mut self, check: SliceMakeCheck) {
        self.deferred.slice_makes.push(check);
    }

    pub(crate) fn visit_deferred_types_mut(&mut self, visit: impl FnMut(&mut Type)) {
        self.deferred.visit_types_mut(visit);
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

    pub(crate) fn visit_conformance_types_mut<'d>(
        &mut self,
        visit: impl FnMut(&mut Type),
        lookup: impl Fn(&str) -> Option<&'d Definition>,
    ) {
        self.conformances.visit_types_mut(visit, lookup);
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

    pub(crate) fn add_receiver_change(&mut self, key: ValueUseKey, change: ReceiverCoercion) {
        self.value_uses.receivers.push((key, change));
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

    pub(crate) fn visit_value_use_types_mut(&mut self, visit: impl FnMut(&mut Type)) {
        self.value_uses.visit_types_mut(visit);
    }

    pub(crate) fn mark_method_used_for_interface(
        &mut self,
        package_id: String,
        method_name: String,
        impl_type_name: String,
        spelling_pinned: bool,
    ) {
        self.interface_satisfied_methods
            .entry(package_id)
            .or_default()
            .entry(method_name)
            .or_default()
            .record(impl_type_name, spelling_pinned);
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
            deferred,
            pattern_error_spans,
            pattern_scrutinees,
            pattern_positions,
            type_error_spans,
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
        self.deferred.merge(deferred);
        self.pattern_error_spans.extend(pattern_error_spans);
        self.pattern_scrutinees.extend(pattern_scrutinees);
        self.pattern_positions.merge(pattern_positions);
        self.type_error_spans.extend(type_error_spans);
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
    pub span: Span,
    pub needs_parens: bool,
}

#[derive(Debug, Clone)]
pub struct UnprefixedFstringFact {
    pub span: Span,
    /// First hole, named in the diagnostic.
    pub name: String,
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
        in_typedef: bool,
        shorthand_field: bool,
    },
    AsAlias {
        shorthand_field: bool,
    },
}

impl BindingOrigin {
    pub fn is_typedef(self) -> bool {
        matches!(
            self,
            Self::Name {
                in_typedef: true,
                ..
            }
        )
    }

    pub fn is_struct_field(self) -> bool {
        match self {
            Self::Name {
                shorthand_field, ..
            }
            | Self::AsAlias { shorthand_field } => shorthand_field,
        }
    }

    pub fn is_as_alias(self) -> bool {
        matches!(self, Self::AsAlias { .. })
    }
}

#[derive(Debug, Clone)]
pub struct DeadCodeFact {
    pub span: Span,
    pub cause: DeadCodeCause,
}

#[derive(Debug, Clone)]
pub struct OverusedReferenceFact {
    pub span: Span,
    pub name: Option<String>,
}

/// Records a usage of a symbol, linking the usage location to its definition.
/// Used by LSP for find-references.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Usage {
    pub usage_span: Span,
    pub definition_span: Span,
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntax::ast::BindingKind;

    fn span(offset: u32) -> Span {
        Span::new(0, offset, 1)
    }

    #[test]
    fn merge_preserves_unique_binding_ids_across_tasks() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut a = Facts::new(allocator.clone());
        let mut b = Facts::new(allocator.clone());

        let a_id = a.add_binding(
            "a".into(),
            span(0),
            BindingKind::Let { mutable: false },
            BindingOrigin::Name {
                in_typedef: false,
                shorthand_field: false,
            },
            None,
        );
        let b_id = b.add_binding(
            "b".into(),
            span(1),
            BindingKind::Let { mutable: false },
            BindingOrigin::Name {
                in_typedef: false,
                shorthand_field: false,
            },
            None,
        );
        assert_ne!(a_id, b_id);

        a.merge(b);
        assert_eq!(a.bindings.len(), 2);
        assert!(a.bindings.contains_key(&a_id));
        assert!(a.bindings.contains_key(&b_id));
    }

    #[test]
    fn direct_mutation_does_not_downgrade_alias_mutation() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut facts = Facts::new(allocator);
        let id = facts.add_binding(
            "value".into(),
            span(0),
            BindingKind::Let { mutable: true },
            BindingOrigin::Name {
                in_typedef: false,
                shorthand_field: false,
            },
            None,
        );

        facts.mark_alias_mutated(id);
        facts.mark_mutated(id);

        assert_eq!(
            facts.bindings[&id].mutation,
            Some(BindingMutation::ThroughAlias)
        );
    }

    #[test]
    fn write_through_reference_does_not_downgrade_rebind() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut facts = Facts::new(allocator);
        let id = facts.add_binding(
            "ctx".into(),
            span(0),
            BindingKind::Let { mutable: true },
            BindingOrigin::Name {
                in_typedef: false,
                shorthand_field: false,
            },
            None,
        );

        facts.mark_mutated(id);
        facts.mark_written_through(id);

        assert_eq!(facts.bindings[&id].mutation, Some(BindingMutation::Direct));
    }

    #[test]
    fn merge_extends_vec_facts() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut a = Facts::new(allocator.clone());
        let mut b = Facts::new(allocator);

        a.add_always_failing_try_block(span(0));
        b.add_always_failing_try_block(span(1));
        b.add_always_failing_try_block(span(2));

        a.merge(b);
        assert_eq!(a.always_failing_try_blocks.len(), 3);
    }

    #[test]
    fn merge_deduplicates_usages() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut a = Facts::new(allocator.clone());
        let mut b = Facts::new(allocator);

        a.add_usage(span(10), span(0));
        b.add_usage(span(10), span(0));
        b.add_usage(span(20), span(0));

        a.merge(b);
        assert_eq!(a.usages.len(), 2);
    }

    #[test]
    fn merge_deduplicates_pattern_error_spans() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut a = Facts::new(allocator.clone());
        let mut b = Facts::new(allocator);

        a.pattern_error_spans.insert(span(0));
        b.pattern_error_spans.insert(span(0));
        b.pattern_error_spans.insert(span(1));

        a.merge(b);
        assert_eq!(a.pattern_error_spans.len(), 2);
    }

    #[test]
    fn merge_unifies_interface_method_impl_types() {
        let allocator = Arc::new(BindingIdAllocator::new());
        let mut a = Facts::new(allocator.clone());
        let mut b = Facts::new(allocator);

        a.mark_method_used_for_interface("m".into(), "f".into(), "A".into(), false);
        b.mark_method_used_for_interface("m".into(), "f".into(), "A".into(), true);
        b.mark_method_used_for_interface("m".into(), "f".into(), "B".into(), false);
        b.mark_method_used_for_interface("m".into(), "g".into(), "C".into(), true);

        a.merge(b);
        let methods = &a.interface_satisfied_methods["m"];
        assert_eq!(methods.len(), 2);
        assert_eq!(methods["f"].impl_type_names().count(), 2);
        assert_eq!(methods["g"].impl_type_names().count(), 1);
        assert!(methods["f"].spelling_pinned("A"));
    }
}

/// The operations and equalities that the checker selected in every file, including a file with errors.
#[derive(Debug, Clone, Default)]
pub struct Selections {
    /// Keyed by the callee of each call.
    pub(crate) operations: FxHashMap<ExpressionId, CallOperation>,
    /// Keyed as `CheckedBodies` keys its equalities.
    pub(crate) equalities: FxHashMap<ExpressionId, EqualityRecipe>,
}

impl Selections {
    /// The operation that the checker selected for the call `expression`, or None when it is no call.
    pub fn call_operation(&self, expression: &Expression) -> Option<&CallOperation> {
        let Expression::Call {
            expression: callee, ..
        } = expression.unwrap_parens()
        else {
            return None;
        };
        self.operations.get(&callee.unwrap_value_wrappers().id())
    }

    /// The equality that the comparison with the occurrence `expression` tests with.
    pub fn equality(&self, expression: ExpressionId) -> Option<&EqualityRecipe> {
        self.equalities.get(&expression)
    }
}
