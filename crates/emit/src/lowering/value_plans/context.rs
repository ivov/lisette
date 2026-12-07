use syntax::ast::Expression;
use syntax::types::Type;

use crate::lookup::facts::value_layout::{FunctionLayout, ValueLayout};
use crate::target::ir::values::CaptureBoundary;
use crate::target::names::go_name::MemberSpelling;
use syntax::program::SlotOrigin;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::lowering) enum CalleeRole {
    #[default]
    Value,
    Callee,
}

fn result_is_type_parameter(declared: &Type) -> bool {
    declared
        .as_function_type()
        .is_some_and(|function| function.return_type.is_type_parameter())
}

#[derive(Clone, Copy, Debug)]
pub(in crate::lowering) enum FunctionTarget<'a> {
    Storage,
    Function(&'a FunctionLayout),
    Any,
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::lowering) struct ExpressionContext<'a> {
    callee_role: CalleeRole,
    expected_slot_type: Option<&'a Type>,
    forces_tagged_go_function: bool,
    generic_result_slot: Option<&'a Type>,
    capture_boundary: CaptureBoundary,
    assigned_place: Option<&'a Expression>,
    function_target: Option<&'a ValueLayout>,
    slot_declared_by_go: bool,
}

impl<'a> ExpressionContext<'a> {
    pub(in crate::lowering) fn value() -> Self {
        Self::default()
    }

    pub(in crate::lowering) fn callee(self) -> Self {
        Self {
            callee_role: CalleeRole::Callee,
            capture_boundary: self.capture_boundary,
            ..Self::value()
        }
    }

    pub(in crate::lowering) fn with_expected_slot_type(mut self, ty: Option<&'a Type>) -> Self {
        self.expected_slot_type = ty;
        self
    }

    pub(in crate::lowering) fn with_go_function_spelling(self, spelling: MemberSpelling) -> Self {
        match spelling {
            MemberSpelling::TaggedCounterpart => Self {
                forces_tagged_go_function: true,
                ..self
            },
            MemberSpelling::Plain => self,
        }
    }

    pub(in crate::lowering) fn with_function_slot(
        mut self,
        target: &'a ValueLayout,
        origin: SlotOrigin,
    ) -> Self {
        self.function_target = Some(target);
        self.slot_declared_by_go = origin.declared_by_go();
        self
    }

    pub(in crate::lowering) fn function_target(self) -> FunctionTarget<'a> {
        if self.forces_tagged_go_function() {
            return FunctionTarget::Storage;
        }
        match self.function_target.map(ValueLayout::underlying) {
            None => FunctionTarget::Storage,
            Some(ValueLayout::Function { layout, .. }) => FunctionTarget::Function(layout),
            Some(_) => FunctionTarget::Any,
        }
    }

    pub(in crate::lowering) fn with_generic_result_slot(
        mut self,
        declared: Option<&Type>,
        instantiated: Option<&'a Type>,
    ) -> Self {
        self.generic_result_slot =
            instantiated.filter(|_| declared.is_some_and(result_is_type_parameter));
        self
    }

    pub(in crate::lowering) fn with_capture_boundary(mut self, boundary: CaptureBoundary) -> Self {
        self.capture_boundary = boundary;
        self
    }

    pub(in crate::lowering) fn expected_slot_type(self) -> Option<&'a Type> {
        self.expected_slot_type
    }

    pub(in crate::lowering) fn is_callee(self) -> bool {
        matches!(self.callee_role, CalleeRole::Callee)
    }

    pub(in crate::lowering) fn forces_tagged_go_function(self) -> bool {
        self.forces_tagged_go_function
    }

    pub(in crate::lowering) fn slot_declared_by_go(self) -> bool {
        self.slot_declared_by_go && !self.forces_tagged_go_function
    }

    pub(in crate::lowering) fn generic_result_slot(self) -> Option<&'a Type> {
        self.generic_result_slot
    }

    pub(in crate::lowering) fn capture_boundary(self) -> CaptureBoundary {
        self.capture_boundary
    }

    pub(in crate::lowering) fn with_assigned_place(mut self, target: &'a Expression) -> Self {
        self.assigned_place = Some(target);
        self
    }

    pub(in crate::lowering) fn assigned_place(self) -> Option<&'a Expression> {
        self.assigned_place
    }
}
