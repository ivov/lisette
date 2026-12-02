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

impl ValueUseObligations {
    pub(super) fn merge(&mut self, other: Self) {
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

#[derive(Debug, Clone)]
pub(crate) struct ValueUseObligation {
    pub(crate) key: ValueUseKey,
    pub(crate) source: Option<Type>,
    pub(crate) slot: Type,
    /// The conformances that the checker selected while it accepted this value.
    pub(crate) witnesses: Vec<ConformanceWitness>,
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
    pub(super) fn merge(&mut self, other: Self) {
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
