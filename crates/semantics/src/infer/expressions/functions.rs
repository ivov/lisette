use crate::infer::core::access::AccessOperation;
use crate::infer::core::context::expectation::{Expectation, ExpectationRole};
use crate::task::{EnvResolve, resolved_generic_bounds};
use diagnostics::infer;
use syntax::EcoString;
use syntax::ast::{Annotation, Binding, BindingKind, Expression, Pattern, Span};
use syntax::types::{CompoundKind, FunctionParameter, Type, TypeKind};

use crate::declare::test_functions::normalize_test_params;
use crate::declare::{VarArgsPosition, scheme_over_generics};
use crate::infer::core::context::{InferCtx, UseContext};
use crate::infer::core::position::Position;
use crate::infer::rules::never::Nesting;

impl InferCtx<'_> {
    fn ty_is_test_context(&self, ty: &Type) -> bool {
        ty.resolve_in(&self.env).is_test_context()
    }

    fn param_provides_test_context(&self, param: &Binding) -> bool {
        matches!(&param.pattern, Pattern::Identifier { identifier, .. } if identifier != "_")
            && self.ty_is_test_context(&param.ty)
    }

    fn mark_test_context_params_used(&mut self, params: &[Binding]) {
        for param in params {
            if let Pattern::Identifier { identifier, .. } = &param.pattern
                && self.param_provides_test_context(param)
                && let Some(id) = self.scopes.lookup_binding_id(identifier)
            {
                self.facts.mark_used(id);
            }
        }
    }

    fn enter_test_context(&mut self, is_test: bool, name: &EcoString, params: &[Binding]) {
        if is_test {
            self.scopes.set_test_fn_name(name.clone());
        } else if params
            .iter()
            .any(|param| self.param_provides_test_context(param))
        {
            self.scopes.mark_test_context();
        }
        self.mark_test_context_params_used(params);
    }

    pub(super) fn infer_function(
        &mut self,
        expression: Expression,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;
        let Expression::Function {
            doc,
            attributes,
            name,
            name_span,
            mut generics,
            params,
            return_annotation,
            visibility,
            body,
            span,
            ..
        } = expression
        else {
            unreachable!("infer_function called with non-Function expression");
        };

        if self.scopes.lookup_fn_return_type().is_some() {
            self.sink.push(infer::nested_function(name_span));
        }

        let region = body.definition().map_or(span, Expression::get_span);
        let (generics, new_params, return_ty, base_fn_ty, new_body) =
            self.with_scope(region, |this| {
                this.put_type_parameters_in_scope(&generics);
                this.declarer()
                    .convert_generic_bounds(store, &mut generics, &span);
                let bounds = resolved_generic_bounds(&generics);

                let resolved_expected = expected_ty.resolve_in(&this.env);
                let expected_function = store.resolve_to_function_type(&resolved_expected);
                let expected_params = expected_function
                    .as_ref()
                    .and_then(Type::get_function_params)
                    .unwrap_or_default();
                let is_test = attributes.iter().any(|a| a.name == "test");
                let params = normalize_test_params(params, is_test);
                let new_params = this.infer_function_params(params, expected_params, true);

                this.enter_test_context(is_test, &name, &new_params);

                let unit_ty = Type::unit();
                let return_ty =
                    this.infer_return_type(&return_annotation, &resolved_expected, &span, unit_ty);

                this.scopes.set_fn_return_type(return_ty.clone(), true);

                let base_fn_ty = Type::function(
                    new_params
                        .iter()
                        .map(|param| {
                            FunctionParameter::named(
                                param.ty.clone(),
                                param.pattern.get_identifier(),
                            )
                        })
                        .collect(),
                    bounds,
                    return_ty.clone().into(),
                );

                let has_implicit_unit_return = return_annotation == Annotation::Unknown;
                let body_position = if has_implicit_unit_return {
                    Position::Statement
                } else {
                    Position::Value(&return_ty)
                };

                let new_body = body.map_definition(|body| {
                    this.infer_function_body(
                        Box::new(body),
                        body_position,
                        &return_annotation,
                        &return_ty,
                        Some(name.as_str()),
                    )
                });

                this.declarer().check_map_key_obligations(store);
                (generics, new_params, return_ty, base_fn_ty, new_body)
            });

        let fn_ty = self
            .instantiate(&scheme_over_generics(&generics, base_fn_ty))
            .0;

        self.unify(expected_ty, &fn_ty, &span);

        self.facts.add_function_span(span);

        Expression::Function {
            id: self.fresh_expression_id(),
            doc,
            attributes,
            name,
            name_span,
            generics,
            params: new_params,
            return_annotation,
            return_type: return_ty,
            visibility,
            body: new_body,
            ty: fn_ty,
            span,
        }
    }

    pub(super) fn infer_lambda(
        &mut self,
        params: Vec<Binding>,
        return_annotation: Annotation,
        body: Box<Expression>,
        span: Span,
        expected_ty: &Type,
    ) -> Expression {
        let store = self.store;
        let region = body.get_span();
        let (new_params, base_fn_ty, new_body) = self.with_scope(region, |this| {
            this.scopes.mark_lambda_scope();
            let resolved_expected = expected_ty.resolve_in(&this.env);
            let expected_function = store.resolve_to_function_type(&resolved_expected);
            let error_params: Vec<FunctionParameter> =
                if let TypeKind::Error(reported) = resolved_expected.kind() {
                    vec![FunctionParameter::new(Type::error(*reported)); params.len()]
                } else {
                    Vec::new()
                };
            let expected_params = expected_function
                .as_ref()
                .and_then(Type::get_function_params)
                .unwrap_or(&error_params);
            let new_params = this.infer_function_params(params, expected_params, false);

            if new_params
                .iter()
                .any(|param| this.param_provides_test_context(param))
            {
                this.scopes.mark_test_context();
            }
            this.mark_test_context_params_used(&new_params);

            let default_return = this.new_type_var();
            let return_ty = this.infer_return_type(
                &return_annotation,
                &resolved_expected,
                &span,
                default_return,
            );

            this.scopes
                .set_fn_return_type(return_ty.clone(), return_annotation != Annotation::Unknown);

            let base_fn_ty = Type::function(
                new_params
                    .iter()
                    .map(|param| {
                        FunctionParameter::named(param.ty.clone(), param.pattern.get_identifier())
                    })
                    .collect(),
                vec![],
                return_ty.clone().into(),
            );

            let relax_body_to_unit =
                return_annotation == Annotation::Unknown && return_ty.is_unit();
            let body_position = if relax_body_to_unit {
                Position::Statement
            } else {
                Position::Value(&return_ty)
            };
            let new_body = this.without_enclosing_loop(|this| {
                this.with_use_context(UseContext::Statement, |this| {
                    this.infer_function_body(
                        body,
                        body_position,
                        &return_annotation,
                        &return_ty,
                        None,
                    )
                })
            });

            this.declarer().check_map_key_obligations(store);
            (new_params, base_fn_ty, new_body)
        });

        self.unify(expected_ty, &base_fn_ty, &span);

        Expression::Lambda {
            id: self.fresh_expression_id(),
            params: new_params,
            return_annotation,
            body: new_body.into(),
            ty: base_fn_ty,
            span,
        }
    }

    fn infer_function_body(
        &mut self,
        body: Box<Expression>,
        body_position: Position<'_>,
        return_annotation: &Annotation,
        return_ty: &Type,
        function_name: Option<&str>,
    ) -> Expression {
        if let Expression::Block {
            items,
            span: body_span,
            ..
        } = body.as_ref()
            && items.is_empty()
            && *return_annotation != Annotation::Unknown
            && !return_ty.is_unit()
        {
            let reported = self.sink.report(infer::empty_body_return_mismatch(
                return_ty,
                return_annotation.get_span(),
            ));
            return Expression::Block {
                id: self.fresh_expression_id(),
                items: vec![],
                ty: Type::error(reported),
                span: *body_span,
            };
        }

        if let Some(function_name) = function_name
            && *return_annotation != Annotation::Unknown
            && let Expression::Block { items, .. } = body.as_ref()
            && let Some(tail) = items.last()
        {
            let expectation = Expectation {
                role: ExpectationRole::TailReturn {
                    function_name: function_name.to_string(),
                    return_annotation_span: return_annotation.get_span(),
                },
                span: tail.get_span(),
                expected_ty: return_ty.clone(),
                write_context: None,
            };

            return self.with_expectation(expectation, |s| {
                s.infer_expression_at(*body, body_position, Nesting::Value, AccessOperation::Read)
            });
        }

        self.infer_expression_at(*body, body_position, Nesting::Value, AccessOperation::Read)
    }

    fn infer_function_params(
        &mut self,
        params: Vec<Binding>,
        expected_params: &[FunctionParameter],
        self_parameter_gets_impl_type: bool,
    ) -> Vec<Binding> {
        let store = self.store;

        let parameter_count = params.len();
        params
            .into_iter()
            .enumerate()
            .map(|(index, binding)| {
                let expected_param_ty = match binding.annotation {
                    None if !binding.ty.is_uninferred() => Some(binding.ty.clone()),
                    None => expected_params.get(index).map(|param| param.ty.clone()),
                    _ => None,
                };

                let binding_ty = expected_param_ty.unwrap_or_else(|| {
                    let pattern_span = &binding.pattern.get_span();

                    if self_parameter_gets_impl_type
                        && let Pattern::Identifier { identifier, .. } = &binding.pattern
                        && identifier == "self"
                        && binding.annotation.is_none()
                        && let Some(impl_ty) = self.scopes.impl_receiver_type()
                    {
                        return impl_ty.clone();
                    }

                    binding
                        .annotation
                        .as_ref()
                        .map(|a| {
                            self.declarer().convert_parameter_to_type(
                                store,
                                a,
                                pattern_span,
                                VarArgsPosition::of_parameter(index, parameter_count),
                            )
                        })
                        .unwrap_or_else(|| self.new_type_var())
                });

                let body_ty = match binding_ty.get_type_params() {
                    Some([element]) if binding_ty.is_native(CompoundKind::VarArgs) => {
                        Type::qualified_compound(
                            CompoundKind::Slice,
                            vec![element.clone()],
                            binding_ty.is_writable(),
                        )
                    }
                    _ => binding_ty.clone(),
                };

                let new_pattern =
                    self.infer_pattern(binding.pattern, body_ty, BindingKind::Parameter);

                Binding {
                    pattern: new_pattern,
                    annotation: binding.annotation,
                    ty: binding_ty,
                    mut_span: binding.mut_span,
                }
            })
            .collect()
    }

    fn infer_return_type(
        &mut self,
        annotation: &Annotation,
        expected_ty: &Type,
        span: &Span,
        default_for_unknown: Type,
    ) -> Type {
        let store = self.store;
        match annotation {
            Annotation::Unknown => {
                let expected_function = store.resolve_to_function_type(expected_ty);
                if let TypeKind::Function(f) =
                    expected_function.as_ref().unwrap_or(expected_ty).kind()
                {
                    (*f.return_type).clone()
                } else {
                    default_for_unknown
                }
            }
            _ => self.declarer().convert_to_type(store, annotation, span),
        }
    }
}
