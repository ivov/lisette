use crate::task::EnvResolve;
use diagnostics::infer;
use syntax::ast::{Expression, FormatStringPart, Literal, Span};
use syntax::lex::interpolation_holes;
use syntax::types::{CompoundKind, SimpleKind, Type, TypeKind};

use crate::infer::core::context::InferCtx;
use crate::infer::expressions::operators::literals::{LiteralKind, literal_can_adapt_to};
use crate::model::facts::obligations::EmptySliceLiteralObligation;

impl InferCtx<'_> {
    pub(super) fn infer_literal(
        &mut self,
        literal: Literal,
        expected_ty: &Type,
        span: Span,
    ) -> Expression {
        let (literal, ty) = match literal {
            Literal::Slice(elements) => self.infer_slice_literal(elements, expected_ty, span),
            Literal::FormatString(parts) => {
                self.infer_format_string_literal(parts, expected_ty, span)
            }
            literal => {
                let ty = self.infer_scalar_literal(&literal, expected_ty, span);
                (literal, ty)
            }
        };

        Expression::Literal {
            id: self.fresh_expression_id(),
            literal,
            ty,
            span,
        }
    }

    fn infer_scalar_literal(&mut self, literal: &Literal, expected_ty: &Type, span: Span) -> Type {
        let store = self.store;
        let (kind, default_ty) = match literal {
            Literal::Boolean(_) => (LiteralKind::Boolean, Type::bool()),
            Literal::Integer { .. } => (LiteralKind::Integer, Type::int()),
            Literal::Char(_) => (LiteralKind::Integer, Type::rune()),
            Literal::Float { .. } => (LiteralKind::Float, Type::simple(SimpleKind::Float64)),
            Literal::Imaginary(_) => (LiteralKind::Imaginary, Type::simple(SimpleKind::Complex128)),
            Literal::String { .. } => (LiteralKind::String, Type::string()),
            Literal::Slice(_) | Literal::FormatString(_) => {
                unreachable!("infer_scalar_literal called with a slice or format string")
            }
        };

        let resolved = expected_ty.resolve_in(&self.env);
        let ty = if literal_can_adapt_to(&kind, &resolved, store) {
            if let Literal::Integer { value, text } = literal
                && text.as_deref().is_some_and(|t| t.starts_with('-'))
                && !self.is_inside_constant_expression()
                && let Some(numeric) = store.literal_adaptation_target(&resolved)
            {
                self.check_negative_magnitude_overflow(value.wrapping_neg(), &numeric, span);
            }
            resolved
        } else if resolved == default_ty {
            resolved
        } else {
            self.unify(expected_ty, &default_ty, &span);
            default_ty
        };

        if let Literal::String { value, raw: false } = literal
            && !self.is_in_pattern()
            && let Some(names) = interpolation_holes(value)
            && names.iter().all(|name| self.hole_would_interpolate(name))
        {
            self.facts
                .add_unprefixed_fstring(span, names[0].to_string());
        }

        ty
    }

    fn infer_slice_literal(
        &mut self,
        elements: Vec<Expression>,
        expected_ty: &Type,
        span: Span,
    ) -> (Literal, Type) {
        let resolved = expected_ty.resolve_in(&self.env);
        let element_expected_ty = if let TypeKind::Array { length, element } = resolved.kind() {
            if elements.len() as u64 != *length {
                self.sink.push(infer::array_literal_length_mismatch(
                    *length,
                    elements.len(),
                    span,
                ));
            }
            element.as_ref().clone()
        } else if resolved.is_slice() {
            resolved
                .inner()
                .unwrap_or_else(|| self.new_type_var_with_hint("T"))
        } else {
            self.new_type_var_with_hint("T")
        };

        let new_elements: Vec<Expression> = elements
            .into_iter()
            .map(|element| {
                self.infer_slice_literal_element(element, &element_expected_ty, resolved.is_array())
            })
            .collect();
        let ty = if let TypeKind::Array { length, .. } = resolved.kind() {
            TypeKind::Array {
                length: *length,
                element: Box::new(element_expected_ty),
            }
            .into()
        } else {
            Type::qualified_compound(CompoundKind::Slice, vec![element_expected_ty], true)
        };

        let unified = self.unify(expected_ty, &ty, &span);
        if !resolved.is_array() && new_elements.is_empty() && unified {
            let package_id = self.cursor.package_id().to_string();
            self.facts
                .add_empty_slice_literal_obligation(EmptySliceLiteralObligation {
                    ty: ty.clone(),
                    span,
                    package_id,
                });
        }
        (Literal::Slice(new_elements), ty)
    }

    fn infer_slice_literal_element(
        &mut self,
        element: Expression,
        element_expected_ty: &Type,
        is_array: bool,
    ) -> Expression {
        let Expression::Range {
            start: None,
            end: Some(_),
            inclusive: false,
            span,
            ..
        } = element
        else {
            return self
                .with_value_context(|this| this.infer_expression(element, element_expected_ty));
        };
        let range_ty = self.new_type_var();
        let inferred = self.with_value_context(|this| this.infer_expression(element, &range_ty));
        let Expression::Range { end: Some(end), .. } = &inferred else {
            return inferred;
        };
        let spread_ty = end.get_type().resolve_in(&self.env);
        match spread_ty.inner().filter(|_| spread_ty.is_slice()) {
            Some(spread_element_ty) => {
                let spread_name = match end.as_ref() {
                    Expression::Identifier { value, .. } => Some(value.as_str()),
                    _ => None,
                };
                self.sink
                    .push(infer::spread_in_literal(span, is_array, spread_name));
                self.unify(element_expected_ty, &spread_element_ty, &span);
            }
            None => {
                self.unify(element_expected_ty, &inferred.get_type(), &span);
            }
        }
        inferred
    }

    fn infer_format_string_literal(
        &mut self,
        parts: Vec<FormatStringPart>,
        expected_ty: &Type,
        span: Span,
    ) -> (Literal, Type) {
        let is_single_expression =
            parts.len() == 1 && matches!(parts.first(), Some(FormatStringPart::Expression(_)));

        let new_parts: Vec<_> = parts
            .into_iter()
            .map(|part| match part {
                FormatStringPart::Text(text) => FormatStringPart::Text(text),
                FormatStringPart::Expression(expression) => {
                    let type_var = self.new_type_var();
                    let inferred_expression = self.infer_expression(*expression, &type_var);
                    FormatStringPart::Expression(Box::new(inferred_expression))
                }
            })
            .collect();

        if is_single_expression
            && let Some(FormatStringPart::Expression(expression)) = new_parts.first()
            && expression.get_type().resolve_in(&self.env).is_string()
        {
            self.facts
                .add_expression_only_fstring(span, fstring_inner_needs_parens(expression));
        }

        let string_ty = Type::string();
        self.unify(expected_ty, &string_ty, &span);

        (Literal::FormatString(new_parts), string_ty)
    }

    fn hole_would_interpolate(&self, name: &str) -> bool {
        self.scopes.lookup_binding_id(name).is_some()
            && self
                .scopes
                .lookup_value(name)
                .is_some_and(|ty| self.store.is_interpolatable(&ty.body.resolve_in(&self.env)))
    }

    pub(super) fn infer_unit(&mut self, ty: Type, span: Span, expected_ty: &Type) -> Expression {
        if ty.is_error() {
            self.unify(expected_ty, &ty, &span);
            return Expression::Unit {
                id: self.fresh_expression_id(),
                ty,
                span,
            };
        }

        let new_ty = self.new_type_var();
        let unit_ty = Type::unit();
        self.unify(&new_ty, &unit_ty, &span);
        self.unify(expected_ty, &new_ty, &span);
        Expression::Unit {
            id: self.fresh_expression_id(),
            ty: new_ty,
            span,
        }
    }
}

fn fstring_inner_needs_parens(expression: &Expression) -> bool {
    match expression {
        Expression::Identifier { .. }
        | Expression::Literal { .. }
        | Expression::DotAccess { .. }
        | Expression::IndexedAccess { .. }
        | Expression::Paren { .. }
        | Expression::Propagate { .. } => false,
        Expression::Call { .. } => expression.is_piped_call(),
        _ => true,
    }
}
