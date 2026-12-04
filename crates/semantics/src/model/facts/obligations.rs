use syntax::EcoString;
use syntax::ast::{ExpressionId, Span};
use syntax::program::{
    CallOperation, CheckedCallee, CheckedStructLiteral, ConformanceWitness, FieldKey,
    FieldSelection, OperandConversion, ReceiverCoercion, ValueUseKey,
};
use syntax::types::Type;

#[derive(Debug, Default)]
pub(crate) struct ValueUseObligations {
    pub(crate) uses: Vec<ValueUseObligation>,
    pub(crate) callees: Vec<(ValueUseKey, CheckedCallee)>,
    pub(crate) receiver_coercions: Vec<(ValueUseKey, ReceiverCoercion)>,
    pub(crate) selected_witnesses: Vec<ConformanceWitness>,
    pub(crate) implicit_units: Vec<(ExpressionId, ExpressionId)>,
    pub(crate) operand_conversions: Vec<(ExpressionId, OperandConversion)>,
    pub(crate) struct_literals: Vec<(ExpressionId, CheckedStructLiteral)>,
    pub(crate) field_selections: Vec<(FieldKey, FieldSelection)>,
    pub(crate) rejected_values: Vec<Span>,
}

impl ValueUseObligations {
    pub(super) fn merge(&mut self, other: Self) {
        self.rejected_values.extend(other.rejected_values);
        self.uses.extend(other.uses);
        self.callees.extend(other.callees);
        self.receiver_coercions.extend(other.receiver_coercions);
        self.selected_witnesses.extend(other.selected_witnesses);
        self.implicit_units.extend(other.implicit_units);
        self.operand_conversions.extend(other.operand_conversions);
        self.struct_literals.extend(other.struct_literals);
        self.field_selections.extend(other.field_selections);
    }

    pub(super) fn walk_types_mut(&mut self, mut visitor: impl FnMut(&mut Type)) {
        for obligation in &mut self.uses {
            if let Some(source) = &mut obligation.source {
                visitor(source);
            }
            visitor(&mut obligation.slot);
            for witness in &mut obligation.witnesses {
                witness.visit_types_mut(&mut visitor);
            }
        }
        for (_, callee) in &mut self.callees {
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

#[derive(Debug, Clone)]
pub(crate) struct ValueUseObligation {
    pub(crate) key: ValueUseKey,
    pub(crate) source: Option<Type>,
    pub(crate) slot: Type,
    pub(crate) witnesses: Vec<ConformanceWitness>,
}

#[derive(Debug, Default)]
pub(crate) struct PackageObligations {
    pub(crate) generic_calls: Vec<GenericCallObligation>,
    pub(crate) generic_bounds: Vec<GenericBoundObligation>,
    pub(crate) empty_collections: Vec<EmptyCollectionObligation>,
    pub(crate) empty_slice_literals: Vec<EmptySliceLiteralObligation>,
    pub(crate) slice_makes: Vec<SliceMakeObligation>,
}

impl PackageObligations {
    pub(super) fn merge(&mut self, other: Self) {
        let Self {
            generic_calls,
            generic_bounds,
            empty_collections,
            empty_slice_literals,
            slice_makes,
        } = other;

        self.generic_calls.extend(generic_calls);
        self.generic_bounds.extend(generic_bounds);
        self.empty_collections.extend(empty_collections);
        self.empty_slice_literals.extend(empty_slice_literals);
        self.slice_makes.extend(slice_makes);
    }

    pub(super) fn walk_types_mut(&mut self, mut visitor: impl FnMut(&mut Type)) {
        let Self {
            generic_calls,
            generic_bounds,
            empty_collections,
            empty_slice_literals,
            slice_makes,
        } = self;

        for check in generic_calls {
            visitor(&mut check.ty);
        }
        for obligation in generic_bounds {
            let GenericBoundObligation {
                argument,
                required,
                origin,
                available_bounds,
                ..
            } = obligation;

            visitor(argument);
            visitor(required);
            if let GenericBoundOrigin::Construction {
                enclosing_return_type: Some(return_type),
                ..
            } = origin
            {
                visitor(return_type);
            }
            for (_, bounds) in available_bounds {
                for bound in bounds {
                    visitor(bound);
                }
            }
        }
        for check in empty_collections {
            visitor(&mut check.ty);
        }
        for check in empty_slice_literals {
            visitor(&mut check.ty);
        }
        for check in slice_makes {
            visitor(&mut check.ty);
        }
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
