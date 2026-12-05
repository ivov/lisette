use syntax::ast::Expression;
use syntax::types::{Type, TypeKind};

use crate::target::ir::values::CaptureBoundary;
use crate::target::names::go_name::MemberSpelling;
use syntax::program::SlotOrigin;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::lowering) enum CalleeRole {
    #[default]
    Value,
    Callee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::lowering) enum FunctionValueAbiTarget {
    Slot(SlotOrigin),
    Tagged,
}

impl Default for FunctionValueAbiTarget {
    fn default() -> Self {
        Self::Slot(SlotOrigin::Lisette)
    }
}

fn result_is_type_parameter(declared: &Type) -> bool {
    declared
        .unwrap_forall()
        .as_function_type()
        .is_some_and(|function| {
            matches!(function.return_type.as_ref().kind(), TypeKind::Parameter(_))
        })
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::lowering) struct ExpressionContext<'a> {
    callee_role: CalleeRole,
    expected_slot_type: Option<&'a Type>,
    function_value_abi_target: FunctionValueAbiTarget,
    generic_result_slot: Option<&'a Type>,
    capture_boundary: CaptureBoundary,
    assigned_place: Option<&'a Expression>,
}

impl<'a> ExpressionContext<'a> {
    pub(in crate::lowering) fn value() -> Self {
        Self::default()
    }

    pub(in crate::lowering) fn callee(mut self) -> Self {
        self.callee_role = CalleeRole::Callee;
        self
    }

    pub(in crate::lowering) fn with_expected_slot_type(mut self, ty: Option<&'a Type>) -> Self {
        self.expected_slot_type = ty;
        self
    }

    pub(in crate::lowering) fn with_go_function_spelling(self, spelling: MemberSpelling) -> Self {
        match spelling {
            MemberSpelling::TaggedCounterpart => Self {
                function_value_abi_target: FunctionValueAbiTarget::Tagged,
                ..self
            },
            MemberSpelling::Plain => self,
        }
    }

    pub(in crate::lowering) fn with_function_slot_origin(self, origin: SlotOrigin) -> Self {
        match self.function_value_abi_target {
            FunctionValueAbiTarget::Tagged => self,
            FunctionValueAbiTarget::Slot(_) => Self {
                function_value_abi_target: FunctionValueAbiTarget::Slot(origin),
                ..self
            },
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
        matches!(
            self.function_value_abi_target,
            FunctionValueAbiTarget::Tagged
        )
    }

    pub(in crate::lowering) fn function_slot_origin(self) -> SlotOrigin {
        match self.function_value_abi_target {
            FunctionValueAbiTarget::Slot(origin) => origin,
            FunctionValueAbiTarget::Tagged => SlotOrigin::Lisette,
        }
    }

    pub(in crate::lowering) fn generic_result_slot(self) -> Option<&'a Type> {
        self.generic_result_slot
    }

    pub(in crate::lowering) fn result_fills_type_parameter(self) -> bool {
        self.generic_result_slot.is_some()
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
