use crate::infer::core::context::InferCtx;
use crate::infer::expressions::call_effects::CallKind;
use crate::infer::expressions::permission::{ConstructionGrant, MissingSupply};
use crate::task::EnvResolve;
use syntax::ast::{Annotation, CallTypeArguments, Expression, Span};
use syntax::program::{CallOperation, NativeTypeKind};
use syntax::types::{FunctionParameter, SubstitutionMap, Type};

pub(super) struct PseudoConstructorCall {
    pub(super) expression: Box<Expression>,
    pub(super) args: Vec<Expression>,
    pub(super) spread: Option<Box<Expression>>,
    pub(super) type_args: Vec<Annotation>,
}

impl InferCtx<'_> {
    pub(super) fn constructor_call_grants_write(
        &self,
        callee: &Expression,
        parameters: &[FunctionParameter],
    ) -> bool {
        let is_constructor = callee
            .get_var_name()
            .is_some_and(|name| self.enum_of_variant(self.store, &name).is_some());
        is_constructor
            && parameters
                .iter()
                .any(|param| self.store.demotion_changes(&param.ty.resolve_in(&self.env)))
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

    pub(super) fn tuple_struct_construction_grants_write(
        &self,
        parameters: &[FunctionParameter],
        args: &[Expression],
    ) -> ConstructionGrant {
        self.components_grant_write(
            parameters
                .iter()
                .enumerate()
                .map(|(i, param)| (format!(".{i}"), param.ty.resolve_in(&self.env), args.get(i))),
            MissingSupply::Absent,
        )
    }

    pub(super) fn native_clone_promotion(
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
            (CallKind::NativeMethodIdentifier(kind), Expression::Identifier { value, .. })
                if value.ends_with(".clone") && container(kind) =>
            {
                args.first()?
            }
            _ => return None,
        };
        let receiver_ty = self
            .store
            .receiver_shape(&receiver.get_type().resolve_in(&self.env));
        Some(receiver_ty.writable_clone_result())
    }

    /// Error-recovery rebuild for `Map.make`/`Channel.make`, which have no constructor.
    pub(super) fn reject_pseudo_constructor(
        &mut self,
        diagnostic: diagnostics::LisetteDiagnostic,
        call: PseudoConstructorCall,
        span: Span,
    ) -> Expression {
        let error_ty = Type::Error(self.sink.report(diagnostic));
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
