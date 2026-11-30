use crate::declare::*;
use syntax::ast::{Literal, UnaryOperator};
use syntax::attributes;
use syntax::constant;
use syntax::program::{ConstantValue, ValueKind};

fn canonical_const_value(expression: &Expression) -> Option<ConstantValue> {
    literal_const_value(expression).or_else(|| {
        is_literal_value(expression)
            .then(|| constant::value_of(expression, &constant::Literals))?
            .map(ConstantValue::Evaluated)
    })
}

fn literal_const_value(expression: &Expression) -> Option<ConstantValue> {
    match expression.unwrap_parens() {
        Expression::Literal { literal, .. } => match literal {
            Literal::Integer { value, text } => Some(ConstantValue::Integer {
                value: *value,
                text: text.clone(),
            }),
            Literal::Float { value, text } => Some(ConstantValue::Float {
                value: *value,
                text: text.clone(),
            }),
            Literal::Boolean(value) => Some(ConstantValue::Boolean(*value)),
            Literal::String { value, raw: false } => Some(ConstantValue::String(value.clone())),
            Literal::Char(value) => Some(ConstantValue::Char(value.clone())),
            _ => None,
        },
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => match literal_const_value(expression)? {
            ConstantValue::Integer { value, text } => Some(ConstantValue::Integer {
                value: value.wrapping_neg(),
                text: match text {
                    Some(negative) if negative.starts_with('-') => Some(negative[1..].to_string()),
                    Some(text) => Some(format!("-{text}")),
                    None => Some(format!("-{value}")),
                },
            }),
            ConstantValue::Float { value, text } => Some(ConstantValue::Float {
                value: -value,
                text: text.map(|text| match text.strip_prefix('-') {
                    Some(positive) => positive.to_string(),
                    None => format!("-{text}"),
                }),
            }),
            _ => None,
        },
        _ => None,
    }
}

impl Declarer<'_> {
    fn compute_item_visibility(
        &self,
        store: &Store,
        syntactic: &SyntacticVisibility,
        scope: &Visibility,
    ) -> Visibility {
        match scope {
            Visibility::Local => Visibility::Local,
            _ if *syntactic == SyntacticVisibility::Public || self.is_d_lis(store) => {
                Visibility::Public
            }
            _ => Visibility::Private,
        }
    }

    /// Runs before every other declaration, so `Array<int, N>` can resolve `N`.
    pub(crate) fn register_constants(
        &mut self,
        store: &mut Store,
        items: &[Expression],
        visibility: &Visibility,
    ) {
        for item in items {
            if matches!(item, Expression::Const { .. }) {
                self.register_const_value(store, item, visibility);
            }
        }
    }

    pub(crate) fn register_non_const_values(
        &mut self,
        store: &mut Store,
        items: &mut [Expression],
        visibility: &Visibility,
    ) {
        for item in items {
            match item {
                Expression::Function { .. } => {
                    self.register_function_value(store, item, visibility)
                }
                Expression::VariableDeclaration { .. } => {
                    self.register_variable_declaration(store, item, visibility)
                }
                Expression::Struct {
                    fields: StructFields::Tuple(_),
                    ..
                } => self.register_tuple_struct_constructor(store, item),
                _ => (),
            }
        }
    }

    fn register_function_value(
        &mut self,
        store: &mut Store,
        item: &mut Expression,
        visibility: &Visibility,
    ) {
        let Expression::Function {
            name,
            name_span,
            attributes,
            generics,
            params,
            return_annotation,
            span,
            body,
            visibility: syntactic_visibility,
            doc,
            ..
        } = item
        else {
            return;
        };

        if body.definition().is_none() && self.is_lis(&*store) {
            self.sink
                .push(diagnostics::infer::bodyless_function_outside_typedef(*span));
        }

        let qualified_name = self.qualify_name(name);

        let fn_ty = self.with_scope(|this| {
            this.put_in_scope(generics);

            let test_params;
            let params: &[Binding] = if attributes::has_test_attribute(attributes) {
                test_params = test_functions::normalize_test_params(params.clone(), true);
                &test_params
            } else {
                params
            };

            let fn_ty =
                this.extract_signature_parts(store, generics, params, return_annotation, span);

            let (signature_pairs, signature_bounds) =
                function_signature_pairs(&fn_ty, params, *span);
            for bound in &signature_bounds {
                this.record_generic_bound(&bound.param_name, bound.ty.clone());
            }
            this.check_value_position_bounds(store, &[], &signature_pairs);
            fn_ty
        });

        let item_visibility =
            self.compute_item_visibility(&*store, syntactic_visibility, visibility);

        self.define_package_item(
            store,
            PackageItem {
                kind: PackageItemKind::Function,
                name,
                name_span: *name_span,
            },
            qualified_name,
            Definition {
                visibility: item_visibility,
                ty: fn_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::Value {
                    kind: ValueKind::Runtime,
                    allowed_lints: extract_attribute_flags(attributes, "allow"),
                    go_hints: extract_go_hints(attributes),
                    go_name: extract_go_name(attributes),
                    go_type_param_recipe: extract_go_type_param_recipe(attributes),
                    go_type_terms: extract_go_type_terms(attributes),
                    superseded_by: extract_go_superseded_by(attributes),
                    impl_receiver: None,
                },
            },
        );
    }

    fn register_const_value(
        &mut self,
        store: &mut Store,
        item: &Expression,
        visibility: &Visibility,
    ) {
        let Expression::Const {
            identifier,
            identifier_span,
            annotation: maybe_annotation,
            expression,
            span,
            visibility: syntactic_visibility,
            doc,
            ..
        } = item
        else {
            return;
        };

        let has_value = expression.value().is_some();

        if !has_value && self.is_lis(&*store) {
            self.sink
                .push(diagnostics::infer::valueless_const_outside_typedef(*span));
        }

        if let Some(value) = expression.value()
            && !is_literal_value(value)
            && self.is_d_lis(&*store)
        {
            self.sink
                .push(diagnostics::infer::typedef_const_not_literal(
                    value.get_span(),
                ));
        }

        if !has_value && maybe_annotation.is_none() && self.is_d_lis(&*store) {
            self.sink
                .push(diagnostics::infer::valueless_const_missing_annotation(
                    *span,
                ));
        }

        let qualified_name = self.qualify_name(identifier);

        let const_ty = self.without_diagnostics(|this| {
            if let Some(annotation) = maybe_annotation {
                this.convert_to_type(store, annotation, span)
            } else {
                expression
                    .value()
                    .and_then(|value| this.type_from_literal_expression(value))
                    .unwrap_or_else(|| this.new_type_var())
            }
        });

        let item_visibility =
            self.compute_item_visibility(&*store, syntactic_visibility, visibility);

        let kind = match expression.value().and_then(canonical_const_value) {
            Some(value) => ValueKind::Constant(value),
            None => ValueKind::ConstantDeclaration,
        };

        self.define_package_item(
            store,
            PackageItem {
                kind: PackageItemKind::Constant,
                name: identifier,
                name_span: *identifier_span,
            },
            qualified_name,
            Definition {
                visibility: item_visibility,
                ty: const_ty,
                name_span: Some(*identifier_span),
                doc: doc.clone(),
                body: DefinitionBody::Value {
                    kind,
                    allowed_lints: vec![],
                    go_hints: vec![],
                    go_name: None,
                    go_type_param_recipe: None,
                    go_type_terms: Vec::new(),
                    superseded_by: None,
                    impl_receiver: None,
                },
            },
        );
    }

    fn register_variable_declaration(
        &mut self,
        store: &mut Store,
        item: &Expression,
        visibility: &Visibility,
    ) {
        let Expression::VariableDeclaration {
            name,
            name_span,
            annotation,
            attributes,
            span,
            visibility: syntactic_visibility,
            doc,
            ..
        } = item
        else {
            return;
        };

        if self.is_lis(&*store) {
            self.sink
                .push(diagnostics::infer::variable_declaration_outside_typedef(
                    *span,
                ));
        }

        let qualified_name = self.qualify_name(name);
        let var_ty = self.convert_to_type(&*store, annotation, span);

        let item_visibility =
            self.compute_item_visibility(&*store, syntactic_visibility, visibility);

        self.define_package_item(
            store,
            PackageItem {
                kind: PackageItemKind::Variable,
                name,
                name_span: *name_span,
            },
            qualified_name,
            Definition {
                visibility: item_visibility,
                ty: var_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::Value {
                    kind: ValueKind::Variable,
                    allowed_lints: vec![],
                    go_hints: extract_go_hints(attributes),
                    go_name: None,
                    go_type_param_recipe: None,
                    go_type_terms: Vec::new(),
                    superseded_by: None,
                    impl_receiver: None,
                },
            },
        );
    }

    fn register_tuple_struct_constructor(&mut self, store: &mut Store, item: &Expression) {
        let Expression::Struct {
            name,
            fields: StructFields::Tuple(_),
            ..
        } = item
        else {
            return;
        };

        let qualified_name = self.qualify_name(name);
        let Some(constructor_ty) = store
            .get_definition(&qualified_name)
            .and_then(Definition::constructor_type)
        else {
            return;
        };

        let scope = self.scopes.current_mut();
        scope.insert_value(qualified_name.to_string(), constructor_ty.clone());
        scope.insert_value(name.to_string(), constructor_ty.clone());
    }

    pub(crate) fn extract_signature_parts(
        &mut self,
        store: &Store,
        generics: &mut [Generic],
        params: &[Binding],
        return_annotation: &Annotation,
        span: &Span,
    ) -> Type {
        let (generics, bounds, param_types, return_ty) = self.with_scope(|this| {
            this.put_in_scope(generics);
            this.resolve_generic_bounds(store, generics, span);
            this.check_transitive_generic_bounds(store, generics, *span);
            let bounds = resolved_generic_bounds(generics);

            let (param_types, return_ty) = this.without_diagnostics(|this| {
                let param_types: Vec<Type> = params
                    .iter()
                    .enumerate()
                    .map(|(index, binding)| match &binding.annotation {
                        Some(a) => this.convert_parameter_to_type(
                            store,
                            a,
                            span,
                            VarArgsPosition::of_parameter(index, params.len()),
                        ),
                        None if !binding.ty.is_uninferred() => binding.ty.clone(),
                        None => this.new_type_var(),
                    })
                    .collect();

                let return_ty = match return_annotation {
                    Annotation::Unknown => Type::unit(),
                    _ => this.convert_to_type(store, return_annotation, span),
                };
                (param_types, return_ty)
            });
            (generics.to_vec(), bounds, param_types, return_ty)
        });

        let function_params = param_types
            .into_iter()
            .zip(params)
            .map(|(ty, binding)| FunctionParameter::named(ty, binding.pattern.get_identifier()))
            .collect();

        let base_fn_ty = Type::function(function_params, bounds, return_ty.into());

        if generics.is_empty() {
            base_fn_ty
        } else {
            Type::Forall {
                vars: generics.iter().map(|g| g.name.clone()).collect(),
                body: Box::new(base_fn_ty),
            }
        }
    }
}

fn is_literal_value(expression: &Expression) -> bool {
    match expression.unwrap_parens() {
        Expression::Literal { literal, .. } => {
            !matches!(literal, Literal::FormatString(_) | Literal::Slice(_))
        }
        Expression::Unary {
            operator: UnaryOperator::Negative,
            expression,
            ..
        } => matches!(
            expression.unwrap_parens(),
            Expression::Literal {
                literal: Literal::Integer { .. } | Literal::Float { .. } | Literal::Imaginary(_),
                ..
            }
        ),
        _ => false,
    }
}
