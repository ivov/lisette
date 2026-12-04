use crate::model::facts::obligations::{GenericBoundObligation, GenericBoundOrigin};
use crate::task::EnvResolve;
use syntax::ast::Span;
use syntax::types::{Bound, Type, unqualified_name};

use crate::infer::core::context::InferCtx;
use crate::types::bounds::{AppliedGenericBound, bound_needs_obligation, type_applied_bounds};

impl InferCtx<'_> {
    pub(super) fn record_function_bound_obligation(
        &mut self,
        bound: &Bound,
        name: Option<&str>,
        is_call: bool,
        span: Span,
    ) {
        let origin = GenericBoundOrigin::FunctionReference {
            name: name.unwrap_or("function").into(),
            is_call,
        };
        self.record_generic_bound_obligation(applied_function_bound(bound), &origin, span);
    }

    pub(crate) fn record_construction_obligations(
        &mut self,
        written_name: &str,
        constructed_ty: &Type,
        declared_ty: Option<&Type>,
        span: Span,
    ) {
        let constructed_ty = constructed_ty.resolve_in(&self.env);
        if let Some(declared_ty) = declared_ty {
            let declared = self.store.unaliased(declared_ty).into_type();
            let constructed = self.store.unaliased(&constructed_ty).into_type();
            if declared.get_qualified_id().is_some()
                && declared.get_qualified_id() == constructed.get_qualified_id()
                && !declared.has_unbound_variables()
            {
                return;
            }
        }
        let has_equals_method = constructed_ty
            .get_qualified_id()
            .is_some_and(|id| self.store.definition_has_equals_method(id));
        let origin = GenericBoundOrigin::Construction {
            name: unqualified_name(written_name).into(),
            enclosing_return_type: self.scopes.lookup_declared_return_type().cloned(),
            has_equals_method,
        };
        for bound in type_applied_bounds(self.store, &constructed_ty) {
            self.record_generic_bound_obligation(bound, &origin, span);
        }
    }

    pub(crate) fn record_function_value_obligations(
        &mut self,
        written_name: &str,
        function_ty: &Type,
        span: Span,
    ) {
        let origin = GenericBoundOrigin::FunctionReference {
            name: unqualified_name(written_name).into(),
            is_call: false,
        };
        for bound in function_ty.resolve_in(&self.env).get_bounds() {
            self.record_generic_bound_obligation(applied_function_bound(bound), &origin, span);
        }
    }

    fn record_generic_bound_obligation(
        &mut self,
        bound: AppliedGenericBound,
        origin: &GenericBoundOrigin,
        span: Span,
    ) {
        if !bound_needs_obligation(self.store, &bound.required) {
            return;
        }
        let package_id = self.cursor.package_id().to_string();
        let available_bounds = self.visible_parameter_bounds();
        self.facts
            .add_generic_bound_obligation(GenericBoundObligation {
                argument: bound.argument,
                required: bound.required,
                span,
                package_id,
                param_name: bound.parameter_name,
                available_bounds,
                origin: origin.clone(),
            });
    }
}

fn applied_function_bound(bound: &Bound) -> AppliedGenericBound {
    AppliedGenericBound {
        parameter_name: bound.param_name.clone(),
        argument: bound.generic.clone(),
        required: bound.ty.clone(),
    }
}
