use crate::infer::core::context::InferCtx;
use crate::infer::expressions::call_effects::CallKind;
use crate::infer::expressions::permission::{ConstructionGrant, MissingFieldSource};
use crate::task::EnvResolve;
use syntax::ast::{Annotation, CallTypeArguments, Expression, Span};
use syntax::program::CallOperation;
use syntax::resolution::{DotAccessResolution, NativeTypeKind};
use syntax::types::{FunctionParameter, SubstitutionMap, Type};

pub(super) struct MissingConstructorCall {
    pub(super) expression: Box<Expression>,
    pub(super) args: Vec<Expression>,
    pub(super) spread: Option<Box<Expression>>,
    pub(super) type_args: Vec<Annotation>,
}

impl InferCtx<'_> {
    pub(super) fn variant_constructor_grants_write(
        &self,
        callee: &Expression,
        parameters: &[FunctionParameter],
    ) -> bool {
        let is_constructor = matches!(
            callee.unwrap_parens(),
            Expression::DotAccess {
                resolution: DotAccessResolution::EnumVariant { .. },
                ..
            }
        );
        is_constructor
            && parameters
                .iter()
                .any(|param| param.ty.resolve_in(&self.env).demotion_changes())
    }

    pub(super) fn tuple_struct_expected_parameters(
        &mut self,
        parameters: &[FunctionParameter],
        args: &[Expression],
    ) -> Vec<FunctionParameter> {
        parameters
            .iter()
            .enumerate()
            .map(|(i, param)| match args.get(i) {
                Some(arg) => {
                    let declared = param.ty.resolve_in(&self.env);
                    param.with_type(self.component_expected_type(&declared, arg))
                }
                None => param.clone(),
            })
            .collect()
    }

    pub(super) fn tuple_struct_construction_grant(
        &self,
        parameters: &[FunctionParameter],
        args: &[Expression],
    ) -> ConstructionGrant {
        self.components_grant_write(
            parameters
                .iter()
                .enumerate()
                .map(|(i, param)| (format!(".{i}"), param.ty.resolve_in(&self.env), args.get(i))),
            MissingFieldSource::Absent,
        )
    }

    pub(super) fn writable_native_clone_type(
        &self,
        call_kind: CallKind,
        callee: &Expression,
        args: &[Expression],
    ) -> Option<Type> {
        let container = |kind: NativeTypeKind| {
            matches!(
                kind,
                NativeTypeKind::Slice | NativeTypeKind::Map | NativeTypeKind::EnumeratedSlice
            )
        };

        let receiver = match (call_kind, callee.unwrap_parens()) {
            (
                CallKind::NativeMethod(kind),
                Expression::DotAccess {
                    expression, member, ..
                },
            ) if member == "clone" && container(kind) => expression.as_ref(),
            (CallKind::NativeMethodIdentifier(kind), Expression::DotAccess { member, .. })
                if member == "clone" && container(kind) =>
            {
                args.first()?
            }
            _ => return None,
        };

        let receiver_ty = receiver.get_type().resolve_in(&self.env).receiver_shape();
        Some(receiver_ty.writable_clone_result())
    }

    pub(super) fn reject_missing_constructor(
        &mut self,
        diagnostic: diagnostics::LisetteDiagnostic,
        call: MissingConstructorCall,
        span: Span,
    ) -> Expression {
        let error_ty = Type::error(self.sink.report(diagnostic));
        let new_args: Vec<Expression> = call
            .args
            .into_iter()
            .map(|arg| self.with_value_context(|s| s.infer_expression(arg, &error_ty)))
            .collect();
        let new_spread = call
            .spread
            .map(|s| self.with_value_context(|state| state.infer_expression(*s, &error_ty)));
        self.record_callee(
            &call.expression,
            CallOperation::Unavailable,
            SubstitutionMap::default(),
        );
        Expression::Call {
            id: self.fresh_expression_id(),
            expression: call.expression,
            args: new_args,
            spread: new_spread.map(Box::new),
            type_arguments: CallTypeArguments::checked_without_types(call.type_args),
            ty: error_ty,
            span,
        }
    }
}
