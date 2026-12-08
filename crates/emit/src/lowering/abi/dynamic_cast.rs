use crate::Planner;
use crate::lookup::facts::type_layouts::BoxLayouts;
use crate::lowering::abi::coercion_plan::CoercionPlan;
use crate::lowering::abi::go_result_wrapping::NilGuard;
use crate::lowering::control_flow::propagation::plain_return;
use crate::lowering::planner::queries::PlannerQueries;
use crate::output::finish::function_literals::function_literal;
use crate::target::ir::bodies::LoweredBlock;
use crate::target::ir::go_expression::{FunctionLiteralLayout, GoParameter};
use crate::target::ir::values::GoExpression;
use crate::target::names::go_name::GeneratedPackage;
use crate::target::types::go_type::GoType;
use std::slice;
use syntax::types::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CastAdmission {
    Any,
    NonNil,
    EmptyMap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::lowering) struct CastProbe {
    go_type: GoType,
    unwraps: bool,
    admission: CastAdmission,
}

impl CastProbe {
    pub(in crate::lowering) fn go_type(&self) -> &GoType {
        &self.go_type
    }

    pub(in crate::lowering) fn unwraps(&self) -> bool {
        self.unwraps
    }

    pub(in crate::lowering) fn calls_helper(&self) -> bool {
        self.unwraps || self.admission == CastAdmission::EmptyMap
    }

    pub(in crate::lowering) fn fits_type_switch(&self) -> bool {
        self.admission == CastAdmission::Any
    }

    pub(in crate::lowering) fn pair(&self, subject: GoExpression) -> GoExpression {
        match (self.admission, self.unwraps) {
            (CastAdmission::Any, false) => {
                GoExpression::type_assertion(subject, self.go_type.clone())
            }
            (CastAdmission::Any, true) => self.prelude_call("Cast", subject),
            (CastAdmission::NonNil, _) => self.prelude_call("CastNonNil", subject),
            (CastAdmission::EmptyMap, _) => self.prelude_call("CastMap", subject),
        }
    }

    pub(in crate::lowering) fn value(&self, subject: GoExpression) -> GoExpression {
        match (self.admission, self.unwraps) {
            (CastAdmission::EmptyMap, _) => self.prelude_call("AssertedMap", subject),
            (_, true) => self.prelude_call("AssertedValue", subject),
            (_, false) => GoExpression::type_assertion(subject, self.go_type.clone()),
        }
    }

    fn prelude_call(&self, helper: &str, subject: GoExpression) -> GoExpression {
        GoExpression::call(
            GoExpression::instantiation(
                GoExpression::generated(GeneratedPackage::Prelude, helper),
                GoType::type_arguments(slice::from_ref(&self.go_type)),
            ),
            vec![subject],
        )
    }
}

pub(in crate::lowering) struct DynamicCastPlan {
    probe: CastProbe,
    go_form: Option<BoxLayouts>,
}

impl DynamicCastPlan {
    pub(in crate::lowering) fn comma_ok(&self) -> Option<(CastProbe, Option<NilGuard>)> {
        if self.go_form.is_some() {
            return None;
        }
        match self.probe.admission {
            CastAdmission::NonNil => Some((
                CastProbe {
                    admission: CastAdmission::Any,
                    ..self.probe.clone()
                },
                Some(NilGuard::Pointer),
            )),
            CastAdmission::Any | CastAdmission::EmptyMap => Some((self.probe.clone(), None)),
        }
    }

    pub(in crate::lowering) fn pattern_probe(self) -> CastProbe {
        assert!(
            self.go_form.is_none(),
            "internal error: a pattern narrows to a type with two Go forms"
        );
        self.probe
    }
}

impl PlannerQueries<'_, '_> {
    pub(in crate::lowering) fn dynamic_cast(&self, target: &Type) -> DynamicCastPlan {
        let go_form = self.facts.box_layouts(target);
        let go_type = match &go_form {
            Some(layouts) => layouts.storage.go_type(self),
            None => self.go_type(target),
        };
        let logical = target.without_spelling();
        let admission = if self.facts.is_reference_underneath(&logical)
            || self.facts.is_function_underneath(&logical)
        {
            CastAdmission::NonNil
        } else if self.facts.is_map_underneath(&logical) {
            CastAdmission::EmptyMap
        } else {
            CastAdmission::Any
        };
        DynamicCastPlan {
            probe: CastProbe {
                go_type,
                unwraps: self.facts.may_arrive_in_adapter(target),
                admission,
            },
            go_form,
        }
    }
}

impl Planner<'_> {
    pub(in crate::lowering) fn lower_assert_type(
        &mut self,
        plan: DynamicCastPlan,
        subject: GoExpression,
    ) -> GoExpression {
        let DynamicCastPlan { probe, go_form } = plan;
        let (helper, mut type_arguments, arguments) = match (&go_form, probe.admission) {
            (None, CastAdmission::Any) => ("AssertType", Vec::new(), vec![subject]),
            (None, CastAdmission::NonNil) => ("AssertNonNil", Vec::new(), vec![subject]),
            (None, CastAdmission::EmptyMap) => ("AssertMap", Vec::new(), vec![subject]),
            (Some(layouts), _) => {
                let go_type = layouts.go.go_type(&self.queries());
                let convert = self.go_form_conversion(layouts, &go_type, probe.go_type());
                ("AssertEitherNonNil", vec![go_type], vec![subject, convert])
            }
        };
        type_arguments.insert(0, probe.go_type);
        GoExpression::call(
            GoExpression::instantiation(
                GoExpression::generated(GeneratedPackage::Prelude, helper),
                GoType::type_arguments(&type_arguments),
            ),
            arguments,
        )
    }

    fn go_form_conversion(
        &mut self,
        layouts: &BoxLayouts,
        go_type: &GoType,
        storage_type: &GoType,
    ) -> GoExpression {
        let parameter = self.fresh_declared("value");
        let change = CoercionPlan::change(&self.queries(), &layouts.go, &layouts.storage);
        let (mut statements, value) =
            change.lower(self, GoExpression::identifier(parameter.clone()));
        statements.push(plain_return(value));
        function_literal(
            vec![GoParameter::new(parameter, go_type.clone())],
            Some(storage_type.clone()),
            LoweredBlock { statements },
            FunctionLiteralLayout::Inline,
        )
    }
}
