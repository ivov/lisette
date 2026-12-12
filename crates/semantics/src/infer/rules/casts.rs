use crate::task::EnvResolve;
use diagnostics::infer;
use diagnostics::infer::InvalidConversionKind;
use syntax::ast::{
    Expression, Literal, Span, StructFieldDefinition, StructFieldKind, StructFields, StructKind,
    UnaryOperator, Visibility,
};
use syntax::go_names;
use syntax::program::DefinitionBody;
use syntax::type_queries;
use syntax::types::{self, CompoundKind, SimpleKind, SubstitutionMap, Type, TypeKind};

use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::types::comparability::BuiltinBound;
use crate::types::relate::identical;

impl InferCtx<'_> {
    pub(crate) fn check_valid_cast(
        &mut self,
        raw_source_ty: &Type,
        raw_target_ty: &Type,
        span: Span,
    ) {
        let store = self.store;
        let raw_source_resolved = raw_source_ty.resolve_in(&self.env);
        let raw_target_resolved = raw_target_ty.resolve_in(&self.env);
        let source_is_function = store
            .resolve_to_function_type(&raw_source_resolved)
            .is_some();
        let target_is_function = store
            .resolve_to_function_type(&raw_target_resolved)
            .is_some();
        if source_is_function && target_is_function {
            self.unify(&raw_target_resolved, &raw_source_resolved, &span);
            return;
        }
        if !self.cast_keeps_writability(&raw_source_resolved, &raw_target_resolved) {
            self.sink.push(infer::conversion_grants_permission(
                &raw_source_resolved.to_string(),
                &raw_target_resolved.to_string(),
                span,
            ));
            return;
        }
        let source_ty = raw_source_resolved.demoted();
        let target_ty = raw_target_resolved.demoted();

        if source_ty.contains_error() || target_ty.contains_error() {
            return;
        }

        if self.converts(&source_ty, &target_ty) {
            return;
        }

        let peeled_target = target_ty.clone();
        if let TypeKind::Nominal { id, .. } = peeled_target.kind()
            && store.get_interface(id).is_some()
        {
            let _ = self.check_conformance(&raw_source_resolved, &peeled_target, &span);
            return;
        }

        let kind = if has_underlying_complex(store, &source_ty)
            || has_underlying_complex(store, &target_ty)
        {
            InvalidConversionKind::Complex
        } else if store
            .underlying_numeric_type(&source_ty)
            .is_some_and(|ty| ty.is_simple(SimpleKind::Uint8))
            && has_underlying_string(store, &target_ty)
        {
            InvalidConversionKind::ByteToString
        } else {
            InvalidConversionKind::Other
        };
        self.sink.push(infer::invalid_conversion(
            raw_source_ty,
            raw_target_ty,
            kind,
            span,
        ));
    }

    fn converts(&self, source: &Type, target: &Type) -> bool {
        let store = self.store;
        if identical(store, source, target) || target.is_unknown() {
            return true;
        }
        let source_underlying = store.underlying_type(source);
        let target_underlying = store.underlying_type(target);
        identical(store, &source_underlying, &target_underlying)
            || same_struct_fields(store, &source_underlying, &target_underlying)
            || pointer_bases_match(store, source, target)
            || numeric_conversion(store, source, target)
            || string_conversion(store, source, target)
            || slice_to_array(store, &source_underlying, &target_underlying)
            || self.type_parameter_converts(source, target)
    }

    fn type_parameter_converts(&self, source: &Type, target: &Type) -> bool {
        let type_set = |ty: &Type| match ty.kind() {
            TypeKind::Parameter(name)
                if self.type_param_satisfies_bound(name, BuiltinBound::Ordered) =>
            {
                Some(ORDERED_TYPE_SET.map(Type::simple))
            }
            _ => None,
        };
        match (type_set(source), type_set(target)) {
            (Some(sources), None) => sources.iter().all(|source| self.converts(source, target)),
            (None, Some(targets)) => targets.iter().all(|target| self.converts(source, target)),
            (Some(_), Some(_)) | (None, None) => false,
        }
    }

    pub(crate) fn check_redundant_cast(
        &self,
        raw_source_ty: &Type,
        raw_target_ty: &Type,
        span: Span,
    ) -> bool {
        let source_ty = raw_source_ty.resolve_in(&self.env);

        if source_ty.same_spelling_as(&raw_target_ty.resolve_in(&self.env)) {
            self.sink
                .push(infer::redundant_conversion(&source_ty, span));
            return true;
        }
        false
    }

    pub(crate) fn check_redundant_literal_cast(
        &self,
        expression: &Expression,
        target_ty: &Type,
        expected_ty: &Type,
        span: Span,
    ) {
        let target_resolved = target_ty.resolve_in(&self.env);
        let expected_resolved = expected_ty.resolve_in(&self.env);

        if expected_resolved.is_variable() {
            return;
        }

        if !expected_resolved.same_spelling_as(&target_resolved) {
            return;
        }

        let inner_expression = unwrap_parens_and_negation(expression);

        match inner_expression {
            Expression::Literal {
                literal: Literal::Integer { .. },
                ..
            } if target_resolved.is_numeric()
                && !type_queries::is_rune(&target_resolved, |id| self.store.get_definition(id)) =>
            {
                self.sink
                    .push(infer::redundant_conversion(&target_resolved, span));
            }
            Expression::Literal {
                literal: Literal::Float { .. },
                ..
            } if target_resolved.is_float() => {
                self.sink
                    .push(infer::redundant_conversion(&target_resolved, span));
            }
            _ => {}
        }
    }

    fn cast_keeps_writability(&self, source: &Type, target: &Type) -> bool {
        let source = self.store.underlying_type(&source.resolve_in(&self.env));
        let target = self.store.underlying_type(&target.resolve_in(&self.env));
        match (source.kind(), target.kind()) {
            (
                TypeKind::Compound {
                    writable: source_writable,
                    args: source_args,
                    ..
                },
                TypeKind::Compound {
                    writable: target_writable,
                    args: target_args,
                    ..
                },
            ) => {
                (*source_writable || !*target_writable)
                    && source_args
                        .iter()
                        .zip(target_args)
                        .all(|(s, t)| self.cast_keeps_writability(s, t))
            }
            (
                TypeKind::Nominal {
                    writable: source_writable,
                    params: source_params,
                    ..
                },
                TypeKind::Nominal {
                    writable: target_writable,
                    params: target_params,
                    ..
                },
            ) => {
                (*source_writable || !*target_writable)
                    && source_params
                        .iter()
                        .zip(target_params)
                        .all(|(s, t)| self.cast_keeps_writability(s, t))
            }
            (TypeKind::Tuple(source_elements), TypeKind::Tuple(target_elements)) => source_elements
                .iter()
                .zip(target_elements)
                .all(|(s, t)| self.cast_keeps_writability(s, t)),
            (
                TypeKind::Array {
                    element: source_element,
                    ..
                },
                TypeKind::Array {
                    element: target_element,
                    ..
                },
            ) => self.cast_keeps_writability(source_element, target_element),
            _ => true,
        }
    }
}

const ORDERED_TYPE_SET: [SimpleKind; 4] = [
    SimpleKind::Int,
    SimpleKind::Uintptr,
    SimpleKind::Float64,
    SimpleKind::String,
];

fn has_underlying_string(store: &Store, ty: &Type) -> bool {
    store.underlying_simple_kind(ty) == Some(SimpleKind::String)
}

fn has_underlying_complex(store: &Store, ty: &Type) -> bool {
    store
        .underlying_numeric_type(ty)
        .is_some_and(|underlying| underlying.is_complex())
}

fn numeric_conversion(store: &Store, source: &Type, target: &Type) -> bool {
    let numeric = |ty: &Type| {
        store.has_underlying_numeric_type(ty)
            || store.underlying_simple_kind(ty) == Some(SimpleKind::Uintptr)
    };
    numeric(source)
        && numeric(target)
        && has_underlying_complex(store, source) == has_underlying_complex(store, target)
}

fn string_conversion(store: &Store, source: &Type, target: &Type) -> bool {
    let source_is_string = has_underlying_string(store, source);
    let target_is_string = has_underlying_string(store, target);
    (target_is_string
        && (store
            .underlying_numeric_type(source)
            .is_some_and(|ty| type_queries::is_rune(&ty, |id| store.get_definition(id)))
            || store.has_byte_or_rune_slice_underlying(source)))
        || (source_is_string && store.has_byte_or_rune_slice_underlying(target))
}

fn pointer_bases_match(store: &Store, source: &Type, target: &Type) -> bool {
    let base = |ty: &Type| match ty.as_compound() {
        Some((CompoundKind::Ref, [base])) => Some(store.underlying_type(base)),
        _ => None,
    };
    match (base(source), base(target)) {
        (Some(source), Some(target)) => {
            identical(store, &source, &target) || same_struct_fields(store, &source, &target)
        }
        _ => false,
    }
}

fn slice_to_array(store: &Store, source: &Type, target: &Type) -> bool {
    let Some((CompoundKind::Slice, [element])) = source.as_compound() else {
        return false;
    };
    let array_element = |ty: &Type| match ty.clone().into_kind() {
        TypeKind::Array { element, .. } => Some(*element),
        _ => None,
    };
    let target_element = array_element(target).or_else(|| match target.as_compound() {
        Some((CompoundKind::Ref, [base])) => array_element(&store.underlying_type(base)),
        _ => None,
    });
    target_element.is_some_and(|target_element| identical(store, element, &target_element))
}

fn same_struct_fields(store: &Store, left: &Type, right: &Type) -> bool {
    let fields = |ty: &Type| -> Option<(&StructFields, SubstitutionMap, Option<String>, bool)> {
        let TypeKind::Nominal { id, params, .. } = ty.kind() else {
            return None;
        };
        let definition = store.get_definition(id)?;
        let DefinitionBody::Struct {
            fields, generics, ..
        } = &definition.body
        else {
            return None;
        };
        if definition.newtype_field().is_some() {
            return None;
        }
        let substitutions: SubstitutionMap = generics
            .iter()
            .zip(params)
            .map(|(generic, param)| (generic.name.clone(), param.clone()))
            .collect();
        let module = id.rsplit_once('.').map(|(module, _)| module.to_string());
        Some((fields, substitutions, module, definition.is_serialized()))
    };
    let (
        Some((left_fields, left_map, left_module, left_serialized)),
        Some((right_fields, right_map, right_module, right_serialized)),
    ) = (fields(left), fields(right))
    else {
        return false;
    };
    let tuple = left_fields.kind() == StructKind::Tuple;
    let exported = |field: &StructFieldDefinition| tuple || field.visibility == Visibility::Public;
    left_fields.kind() == right_fields.kind()
        && left_fields.len() == right_fields.len()
        && left_fields
            .iter()
            .zip(right_fields.iter())
            .all(|(left, right)| {
                left.name == right.name
                    && (tuple
                        || go_names::struct_field_go_name(left, left_serialized)
                            == go_names::struct_field_go_name(right, right_serialized))
                    && exported(left) == exported(right)
                    && (exported(left) || left_module == right_module)
                    && matches!(left.kind, StructFieldKind::Embedded)
                        == matches!(right.kind, StructFieldKind::Embedded)
                    && identical(
                        store,
                        &types::substitute(&left.ty, &left_map),
                        &types::substitute(&right.ty, &right_map),
                    )
            })
}

fn unwrap_parens_and_negation(expression: &Expression) -> &Expression {
    match expression {
        Expression::Paren { expression, .. }
        | Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => unwrap_parens_and_negation(expression),
        _ => expression,
    }
}
