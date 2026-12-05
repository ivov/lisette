use crate::declare::*;
use syntax::ast::{Literal, UnaryOperator};
use syntax::attributes;
use syntax::constant;
use syntax::program::{ConstantValue, ValueKind};
use syntax::types::SimpleKind;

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

fn literal_type(expression: &Expression) -> Option<Type> {
    match expression.unwrap_parens() {
        Expression::Literal { literal, .. } => match literal {
            Literal::Integer { .. } => Some(Type::int()),
            Literal::Float { .. } => Some(Type::simple(SimpleKind::Float64)),
            Literal::Boolean(_) => Some(Type::bool()),
            Literal::String { .. } => Some(Type::string()),
            Literal::Char(_) => Some(Type::rune()),
            _ => None,
        },
        Expression::Unary { expression, .. } => literal_type(expression),
        _ => None,
    }
}

impl Declarer<'_> {
    pub(crate) fn declared_const_type(
        &mut self,
        store: &Store,
        annotation: Option<&Annotation>,
        value: Option<&Expression>,
        span: &Span,
    ) -> Type {
        self.without_diagnostics(|this| match annotation {
            Some(annotation) => this.convert_to_type(store, annotation, span),
            None => value
                .and_then(literal_type)
                .unwrap_or_else(|| this.new_type_var()),
        })
    }

    pub(super) fn declare_constants(&mut self, store: &mut Store, items: &[Expression]) {
        for item in items {
            if matches!(item, Expression::Const { .. }) {
                self.declare_const_value(store, item);
            }
        }
    }

    pub(super) fn retype_annotated_constants(&mut self, store: &mut Store, items: &[Expression]) {
        for item in items {
            let Expression::Const {
                identifier,
                annotation: Some(annotation),
                expression,
                span,
                ..
            } = item
            else {
                continue;
            };
            let ty = self.declared_const_type(&*store, Some(annotation), expression.value(), span);
            let qualified_name = self.qualify_name(identifier);
            let package_id = self.cursor.package_id().to_string();
            if let Some(definition) = store
                .edit_package(&package_id)
                .and_then(|package| package.definitions.get_mut(qualified_name.as_str()))
            {
                definition.ty = TypeScheme::mono(ty);
            }
        }
    }

    pub(super) fn declare_non_const_values(&mut self, store: &mut Store, items: &mut [Expression]) {
        for item in items {
            match item {
                Expression::Function { .. } => self.declare_function_value(store, item),
                Expression::VariableDeclaration { .. } => self.declare_variable(store, item),
                Expression::Struct {
                    fields: StructFields::Tuple(_),
                    ..
                } => self.put_tuple_struct_constructor_in_scope(store, item),
                _ => (),
            }
        }
    }

    fn declare_function_value(&mut self, store: &mut Store, item: &mut Expression) {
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

        if body.definition().is_none() && !self.in_typedef_file(&*store) {
            self.sink
                .push(diagnostics::infer::bodyless_function_outside_typedef(*span));
        }

        let qualified_name = self.qualify_name(name);

        let fn_ty = self.with_scope(|this| {
            this.put_type_parameters_in_scope(generics);

            let test_params;
            let params: &[Binding] = if attributes::has_test_attribute(attributes) {
                test_params = test_functions::normalize_test_params(params.clone(), true);
                &test_params
            } else {
                params
            };

            this.convert_function_signature(store, generics, params, return_annotation, span)
        });

        let item_visibility =
            declared_visibility(*syntactic_visibility, self.in_typedef_file(&*store));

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

    fn declare_const_value(&mut self, store: &mut Store, item: &Expression) {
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

        if !has_value && !self.in_typedef_file(&*store) {
            self.sink
                .push(diagnostics::infer::valueless_const_outside_typedef(*span));
        }

        if let Some(value) = expression.value()
            && !is_literal_value(value)
            && self.in_typedef_file(&*store)
        {
            self.sink
                .push(diagnostics::infer::typedef_const_not_literal(
                    value.get_span(),
                ));
        }

        if !has_value && maybe_annotation.is_none() && self.in_typedef_file(&*store) {
            self.sink
                .push(diagnostics::infer::valueless_const_missing_annotation(
                    *span,
                ));
        }

        let qualified_name = self.qualify_name(identifier);

        let const_ty =
            self.declared_const_type(store, maybe_annotation.as_ref(), expression.value(), span);

        let item_visibility =
            declared_visibility(*syntactic_visibility, self.in_typedef_file(&*store));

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
                ty: TypeScheme::mono(const_ty),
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

    fn declare_variable(&mut self, store: &mut Store, item: &Expression) {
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

        if !self.in_typedef_file(&*store) {
            self.sink
                .push(diagnostics::infer::variable_declaration_outside_typedef(
                    *span,
                ));
        }

        let qualified_name = self.qualify_name(name);
        let var_ty = self.convert_to_type(&*store, annotation, span);

        let item_visibility =
            declared_visibility(*syntactic_visibility, self.in_typedef_file(&*store));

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
                ty: TypeScheme::mono(var_ty),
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

    fn put_tuple_struct_constructor_in_scope(&mut self, store: &mut Store, item: &Expression) {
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

    pub(crate) fn convert_function_signature(
        &mut self,
        store: &Store,
        generics: &mut [Generic],
        params: &[Binding],
        return_annotation: &Annotation,
        span: &Span,
    ) -> TypeScheme {
        let (generics, bounds, param_types, return_ty) = self.with_scope(|this| {
            this.put_type_parameters_in_scope(generics);
            this.convert_generic_bounds(store, generics, span);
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
        scheme_over_generics(&generics, base_fn_ty)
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
