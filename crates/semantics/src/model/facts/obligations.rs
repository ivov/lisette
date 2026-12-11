use rustc_hash::FxHashMap;
use std::collections::hash_map::Entry;
use std::mem;
use syntax::EcoString;
use syntax::ast::{ExpressionId, Span};
use syntax::program::{
    CallOperation, CheckedCallee, CheckedStructLiteral, ConformanceWitness, FieldKey,
    FieldSelection, ValueUseKey,
};
use syntax::resolution::ReceiverCoercion;
use syntax::types::{CompoundKind, Type};

#[derive(Debug, Default)]
pub(crate) struct ValueUseObligations {
    pub(crate) uses: Vec<ValueUseObligation>,
    pub(crate) use_indices: FxHashMap<ValueUseKey, usize>,
    pub(crate) suppliers: FxHashMap<ExpressionId, Vec<ValueUseKey>>,
    pub(crate) failure_targets: Vec<(ValueUseKey, Type, Type)>,
    pub(crate) equalities: Vec<EqualityObligation>,
    pub(crate) callees: FxHashMap<ValueUseKey, CalleeObligation>,
    pub(crate) receiver_coercions: Vec<(ValueUseKey, ReceiverCoercion)>,
    pub(crate) selected_witnesses: Vec<ConformanceWitness>,
    pub(crate) implicit_units: Vec<(ExpressionId, ExpressionId)>,
    pub(crate) struct_literals: Vec<(ExpressionId, CheckedStructLiteral)>,
    pub(crate) field_selections: Vec<(FieldKey, FieldSelection)>,
    pub(crate) rejected_values: Vec<Span>,
}

impl ValueUseObligations {
    pub(super) fn add_use(&mut self, obligation: ValueUseObligation) -> Result<(), ValueUseKey> {
        match self.use_indices.entry(obligation.key) {
            Entry::Occupied(entry) => {
                let key = obligation.key;
                self.uses[*entry.get()] = obligation;
                Err(key)
            }
            Entry::Vacant(entry) => {
                entry.insert(self.uses.len());
                self.uses.push(obligation);
                Ok(())
            }
        }
    }

    pub(super) fn use_mut(&mut self, key: &ValueUseKey) -> Option<&mut ValueUseObligation> {
        self.use_indices
            .get(key)
            .map(|index| &mut self.uses[*index])
    }

    pub(super) fn add_callee(&mut self, key: ValueUseKey, callee: CalleeObligation) {
        if callee.is_call
            || !self
                .callees
                .get(&key)
                .is_some_and(|existing| existing.is_call)
        {
            self.callees.insert(key, callee);
        }
    }

    pub(super) fn merge(&mut self, other: Self) {
        self.failure_targets.extend(other.failure_targets);
        self.equalities.extend(other.equalities);
        self.rejected_values.extend(other.rejected_values);
        for obligation in other.uses {
            let _ = self.add_use(obligation);
        }
        #[expect(clippy::iter_over_hash_type)]
        for (owner, values) in other.suppliers {
            self.suppliers.entry(owner).or_default().extend(values);
        }
        #[expect(clippy::iter_over_hash_type)]
        for (key, callee) in other.callees {
            self.add_callee(key, callee);
        }
        self.receiver_coercions.extend(other.receiver_coercions);
        self.selected_witnesses.extend(other.selected_witnesses);
        self.implicit_units.extend(other.implicit_units);
        self.struct_literals.extend(other.struct_literals);
        self.field_selections.extend(other.field_selections);
    }

    pub(super) fn walk_types_mut(&mut self, mut visitor: impl FnMut(&mut Type)) {
        for equality in &mut self.equalities {
            visitor(&mut equality.ty);
        }
        for (_, source, target) in &mut self.failure_targets {
            visitor(source);
            visitor(target);
        }
        for obligation in &mut self.uses {
            visitor(&mut obligation.source);
            visitor(&mut obligation.slot);
            for witness in &mut obligation.witnesses {
                witness.visit_types_mut(&mut visitor);
            }
        }
        #[expect(clippy::iter_over_hash_type)]
        for obligation in self.callees.values_mut() {
            let callee = &mut obligation.selected;
            callee.type_arguments.types_mut().for_each(&mut visitor);
            if let CallOperation::BoundMethod { bound, requirement } = &mut callee.operation {
                visitor(bound);
                visitor(&mut requirement.ty);
            }
            if let Some(requirement) = &mut callee.interface_method {
                visitor(&mut requirement.ty);
            }
        }
        for (_, literal) in &mut self.struct_literals {
            for (_, ty) in &mut literal.unset_fields {
                visitor(ty);
            }
        }
        for (_, selection) in &mut self.field_selections {
            visitor(&mut selection.declared_ty);
            selection.substitutions.types_mut().for_each(&mut visitor);
        }
    }
}

#[derive(Debug)]
pub(crate) struct EqualityObligation {
    pub(crate) expression: ExpressionId,
    pub(crate) ty: Type,
    pub(crate) kind: EqualityUse,
}

#[derive(Debug)]
pub(crate) enum EqualityUse {
    Collection(CompoundKind),
    Assertion,
}

#[derive(Debug, Clone)]
pub(crate) struct CalleeObligation {
    pub(crate) selected: CheckedCallee,
    pub(crate) is_call: bool,
    pub(crate) go_call_label: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct ValueUseObligation {
    pub(crate) key: ValueUseKey,
    pub(crate) source: Type,
    pub(crate) slot: Type,
    pub(crate) witnesses: Vec<ConformanceWitness>,
    pub(crate) span: Span,
    pub(crate) mode: ValueUseMode,
    pub(crate) source_kind: ValueSourceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueUseMode {
    Convert,
    Discard,
    Unadapted,
    AsSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueSourceKind {
    Value,
    Closure,
    FallibleBlock,
}

#[derive(Debug, Default)]
pub(crate) struct PackageObligations {
    pub(crate) generic_calls: Vec<GenericCallObligation>,
    pub(crate) generic_bounds: Vec<GenericBoundObligation>,
    pub(crate) empty_collections: Vec<EmptyCollectionObligation>,
    pub(crate) empty_slice_literals: Vec<EmptySliceLiteralObligation>,
    pub(crate) slice_makes: Vec<SliceMakeObligation>,
    pub(crate) freeze_cursors: ObligationFreezeCursors,
}

#[derive(Debug, Default)]
pub(crate) struct ObligationFreezeCursors {
    generic_calls: FreezeCursor,
    generic_bounds: FreezeCursor,
    empty_collections: FreezeCursor,
    empty_slice_literals: FreezeCursor,
    slice_makes: FreezeCursor,
}

#[derive(Debug, Default)]
struct FreezeCursor {
    walked: usize,
    with_variables: Vec<usize>,
}

impl FreezeCursor {
    fn walk<T>(&mut self, entries: &mut [T], mut walk_entry: impl FnMut(&mut T) -> bool) {
        let revisits = mem::take(&mut self.with_variables);
        for index in revisits.into_iter().chain(self.walked..entries.len()) {
            if walk_entry(&mut entries[index]) {
                self.with_variables.push(index);
            }
        }
        self.walked = entries.len();
    }
}

impl PackageObligations {
    pub(super) fn merge(&mut self, other: Self) {
        let Self {
            generic_calls,
            generic_bounds,
            empty_collections,
            empty_slice_literals,
            slice_makes,
            freeze_cursors: _,
        } = other;

        self.generic_calls.extend(generic_calls);
        self.generic_bounds.extend(generic_bounds);
        self.empty_collections.extend(empty_collections);
        self.empty_slice_literals.extend(empty_slice_literals);
        self.slice_makes.extend(slice_makes);
    }

    pub(super) fn take_generic_bounds(&mut self) -> Vec<GenericBoundObligation> {
        self.freeze_cursors.generic_bounds = FreezeCursor::default();
        mem::take(&mut self.generic_bounds)
    }

    pub(super) fn walk_types_to_freeze_mut(&mut self, mut visitor: impl FnMut(&mut Type)) {
        let Self {
            generic_calls,
            generic_bounds,
            empty_collections,
            empty_slice_literals,
            slice_makes,
            freeze_cursors,
        } = self;
        let mut visit = |ty: &mut Type| {
            visitor(ty);
            ty.has_variables()
        };

        freeze_cursors
            .generic_calls
            .walk(generic_calls, |check| visit(&mut check.ty));
        freeze_cursors
            .generic_bounds
            .walk(generic_bounds, |obligation| {
                let GenericBoundObligation {
                    argument,
                    required,
                    origin,
                    available_bounds,
                    ..
                } = obligation;

                let mut has_variables = visit(argument);
                has_variables |= visit(required);
                if let GenericBoundOrigin::Construction {
                    enclosing_return_type: Some(return_type),
                    ..
                } = origin
                {
                    has_variables |= visit(return_type);
                }
                for (_, bounds) in available_bounds {
                    for bound in bounds {
                        has_variables |= visit(bound);
                    }
                }
                has_variables
            });
        freeze_cursors
            .empty_collections
            .walk(empty_collections, |check| visit(&mut check.ty));
        freeze_cursors
            .empty_slice_literals
            .walk(empty_slice_literals, |check| visit(&mut check.ty));
        freeze_cursors
            .slice_makes
            .walk(slice_makes, |check| visit(&mut check.ty));
    }
}

#[derive(Debug, Clone)]
pub(crate) struct GenericCallObligation {
    pub(crate) ty: Type,
    pub(crate) span: Span,
    pub(crate) package_id: String,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericBoundObligation {
    pub(crate) argument: Type,
    pub(crate) required: Type,
    pub(crate) span: Span,
    pub(crate) package_id: String,
    pub(crate) param_name: EcoString,
    pub(crate) available_bounds: Vec<(EcoString, Vec<Type>)>,
    pub(crate) origin: GenericBoundOrigin,
}

#[derive(Debug, Clone)]
pub(crate) enum GenericBoundOrigin {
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
pub(crate) struct EmptyCollectionObligation {
    pub(crate) name: String,
    pub(crate) ty: Type,
    pub(crate) span: Span,
    pub(crate) package_id: String,
}

#[derive(Debug, Clone)]
pub(crate) struct EmptySliceLiteralObligation {
    pub(crate) ty: Type,
    pub(crate) span: Span,
    pub(crate) package_id: String,
}

#[derive(Debug, Clone)]
pub(crate) struct SliceMakeObligation {
    pub(crate) ty: Type,
    pub(crate) span: Span,
    pub(crate) package_id: String,
    pub(crate) param_bounds: Vec<(EcoString, Vec<Type>)>,
}

#[derive(Debug, Clone)]
pub(crate) struct StatementTailObligation {
    pub(crate) expected_ty: Type,
    pub(crate) span: Span,
}
