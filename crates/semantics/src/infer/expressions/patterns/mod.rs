use diagnostics::infer;
use syntax::ast::{
    BindingId, BindingKind, ConstructorPatternResolution, Expression, Pattern, RestPattern,
    SequencePatternResolution, Span,
};
use syntax::program::DefinitionBody;
use syntax::types::{CompoundKind, ErrorReported, Symbol, Type, TypeKind, unqualified_name};

use crate::task::{EnvResolve, TaskState};

use crate::infer::core::context::InferCtx;
use crate::model::facts::{BindingOrigin, BindingSite};

mod or_patterns;
mod records;
mod sequences;
mod variants;

impl InferCtx<'_> {
    pub(super) fn infer_pattern(
        &mut self,
        pattern: Pattern,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        self.with_pattern(|this| this.infer_pattern_inner(pattern, expected_ty, kind, false))
    }

    fn infer_pattern_inner(
        &mut self,
        pattern: Pattern,
        expected_ty: Type,
        kind: BindingKind,
        is_struct_field: bool,
    ) -> Pattern {
        if let TypeKind::Error(reported) = expected_ty.resolve_in(&self.env).into_kind() {
            return self.infer_pattern_on_error(pattern, reported, kind, is_struct_field);
        }
        self.facts
            .add_pattern_scrutinee(pattern.get_span(), expected_ty.clone());
        let narrows = matches!(
            pattern,
            Pattern::Slice { .. } | Pattern::EnumVariant { .. } | Pattern::Struct { .. }
        );
        if !narrows || !self.store.is_interface(&expected_ty.resolve_in(&self.env)) {
            return self.infer_pattern_by_variant(pattern, expected_ty, kind, is_struct_field);
        }
        let span = pattern.get_span();
        let interface = expected_ty.resolve_in(&self.env);
        let checkpoint = self.sink.checkpoint();
        let inferred = self.infer_pattern_by_variant(pattern, expected_ty, kind, is_struct_field);
        let Some(narrowed) = narrowed_pattern_type(&inferred) else {
            return inferred;
        };
        let narrowed = narrowed.resolve_in(&self.env);
        if !narrowed.has_variables() || self.sink.has_errors_since(&checkpoint) {
            return inferred;
        }
        self.sink.push(infer::interface_pattern_type_not_fixed(
            span,
            &interface.to_string(),
            &narrowed.to_string(),
        ));
        self.reject_pattern(span)
    }

    #[expect(clippy::too_many_lines)]
    fn infer_pattern_by_variant(
        &mut self,
        pattern: Pattern,
        expected_ty: Type,
        kind: BindingKind,
        is_struct_field: bool,
    ) -> Pattern {
        match pattern {
            Pattern::Identifier {
                identifier, span, ..
            } => {
                if kind.is_pattern_position() && self.is_const_var(self.store, &identifier) {
                    self.sink.push(infer::pattern_binding_hides_constant(
                        &identifier,
                        kind,
                        span,
                    ));
                    return self.reject_pattern(span);
                }

                let binding = self.bind_name_in_scope(
                    identifier.to_string(),
                    span,
                    expected_ty,
                    kind,
                    BindingOrigin::Name {
                        shorthand_field: is_struct_field,
                    },
                );

                Pattern::Identifier {
                    identifier,
                    span,
                    binding: Some(binding),
                }
            }

            Pattern::Literal { literal, ty, span } => {
                let inferred_literal = self.infer_expression(
                    Expression::Literal {
                        id: self.fresh_expression_id(),
                        literal,
                        ty,
                        span,
                    },
                    &expected_ty,
                );

                match inferred_literal {
                    Expression::Literal {
                        literal, ty, span, ..
                    } => {
                        self.check_pattern_literal_overflow(&literal, &ty, span);
                        Pattern::Literal { literal, ty, span }
                    }
                    _ => unreachable!(),
                }
            }

            Pattern::Tuple { elements, span } => {
                let peeled = expected_ty.resolve_in(&self.env);
                let element_types: Vec<Type> = match peeled.kind() {
                    TypeKind::Tuple(types) if types.len() == elements.len() => types.clone(),
                    TypeKind::Tuple(types) => {
                        let reported = self.sink.report(infer::tuple_element_count_mismatch(
                            elements.len(),
                            types.len(),
                            span,
                        ));
                        elements.iter().map(|_| Type::error(reported)).collect()
                    }
                    _ => {
                        let vars: Vec<Type> =
                            elements.iter().map(|_| self.new_type_var()).collect();
                        let tuple_ty = Type::tuple(vars.clone());
                        self.unify(&expected_ty, &tuple_ty, &span);
                        vars
                    }
                };

                let inferred_elements: Vec<_> = elements
                    .into_iter()
                    .zip(element_types.iter())
                    .map(|(p, ty)| self.infer_pattern_inner(p, ty.clone(), kind, false))
                    .collect();

                Pattern::Tuple {
                    elements: inferred_elements,
                    span,
                }
            }

            pattern @ Pattern::EnumVariant { .. } => {
                self.infer_enum_variant_pattern(pattern, expected_ty, kind)
            }

            pattern @ Pattern::Struct { .. } => {
                self.infer_struct_pattern(pattern, expected_ty, kind)
            }

            Pattern::WildCard { span, .. } => Pattern::WildCard {
                ty: expected_ty,
                span,
            },

            Pattern::Unit { span, .. } => {
                let unit_ty = Type::unit();
                self.unify(&expected_ty, &unit_ty, &span);
                Pattern::Unit { ty: unit_ty, span }
            }

            pattern @ Pattern::Slice { .. } => {
                let resolved_ty = expected_ty.resolve_in(&self.env);
                if let TypeKind::Array { length, element } = resolved_ty.kind() {
                    let (length, element_ty) = (*length, element.as_ref().clone());
                    self.infer_array_pattern(pattern, length, element_ty, kind)
                } else {
                    self.infer_slice_pattern(pattern, resolved_ty, expected_ty, kind)
                }
            }

            Pattern::Or { patterns, span } => {
                self.infer_or_pattern(patterns, span, expected_ty, kind)
            }

            Pattern::AsBinding {
                pattern,
                name,
                name_span,
                span,
                ..
            } => {
                if name.chars().next().is_some_and(|c| c.is_uppercase()) {
                    self.sink.push(infer::uppercase_binding(name_span, &name));
                }
                match pattern.as_ref() {
                    Pattern::Identifier { identifier, .. } => {
                        self.sink
                            .push(infer::redundant_as_identifier(identifier, &name, span));
                    }
                    Pattern::WildCard { .. } => {
                        self.sink.push(infer::redundant_as_wildcard(&name, span));
                    }
                    Pattern::Literal { literal, .. } => {
                        self.sink.push(infer::redundant_as_literal(
                            &literal.diagnostic_text(),
                            &name,
                            span,
                        ));
                    }
                    _ => {}
                }
                let inner_kind = match kind {
                    BindingKind::Let { .. } => BindingKind::Let { mutable: false },
                    BindingKind::Parameter => BindingKind::Parameter,
                    other => other,
                };
                let inner = self.infer_pattern_inner(
                    *pattern,
                    expected_ty.clone(),
                    inner_kind,
                    is_struct_field,
                );

                let alias_ty = inner.get_type().unwrap_or_else(|| expected_ty.clone());
                let binding = self.bind_name_in_scope(
                    name.to_string(),
                    name_span,
                    alias_ty,
                    kind,
                    BindingOrigin::AsAlias {
                        shorthand_field: is_struct_field,
                    },
                );

                Pattern::AsBinding {
                    pattern: Box::new(inner),
                    name,
                    name_span,
                    span,
                    binding: Some(binding),
                }
            }
        }
    }

    fn infer_pattern_on_error(
        &mut self,
        pattern: Pattern,
        reported: ErrorReported,
        kind: BindingKind,
        is_struct_field: bool,
    ) -> Pattern {
        let store = self.store;
        let error_ty = Type::error(reported);
        match pattern {
            Pattern::EnumVariant { ref identifier, .. } if identifier.contains('.') => {
                self.infer_pattern_by_variant(pattern, error_ty, kind, is_struct_field)
            }
            Pattern::EnumVariant {
                ref identifier,
                ref fields,
                span,
                ..
            } if self.lookup_type(store, identifier).is_none()
                && !self.some_enum_has_variant(identifier) =>
            {
                self.reject_non_constructor_pattern(identifier, &error_ty, span, kind, fields)
            }
            Pattern::Struct { ref identifier, .. }
                if identifier.contains('.')
                    || self.lookup_qualified_name(store, identifier).is_some() =>
            {
                self.infer_pattern_by_variant(pattern, error_ty, kind, is_struct_field)
            }
            Pattern::Struct {
                ref identifier,
                ref fields,
                span,
                ..
            } if !self.some_enum_has_variant(identifier) => {
                self.reject_unresolved_struct_pattern(identifier, fields, None, span, kind)
            }
            Pattern::EnumVariant { fields, span, .. } => {
                for field in fields {
                    self.infer_pattern_inner(field, error_ty.clone(), kind, false);
                }
                self.reject_pattern(span)
            }
            Pattern::Struct { fields, span, .. } => {
                for field in fields {
                    let is_shorthand = field.is_shorthand();
                    self.infer_pattern_inner(field.value, error_ty.clone(), kind, is_shorthand);
                }
                self.reject_pattern(span)
            }
            Pattern::Tuple { elements, span } => {
                let elements = elements
                    .into_iter()
                    .map(|element| self.infer_pattern_inner(element, error_ty.clone(), kind, false))
                    .collect();
                Pattern::Tuple { elements, span }
            }
            Pattern::Or { patterns, span } => self.infer_or_pattern(patterns, span, error_ty, kind),
            Pattern::Slice {
                prefix, rest, span, ..
            } => {
                for element in prefix {
                    self.infer_pattern_inner(element, error_ty.clone(), kind, false);
                }
                if let RestPattern::Bind { name, span, .. } = rest {
                    self.bind_name_in_scope(
                        name.to_string(),
                        span,
                        error_ty,
                        kind,
                        BindingOrigin::Name {
                            shorthand_field: false,
                        },
                    );
                }
                self.reject_pattern(span)
            }
            Pattern::Identifier { .. }
            | Pattern::AsBinding { .. }
            | Pattern::Literal { .. }
            | Pattern::WildCard { .. }
            | Pattern::Unit { .. } => {
                self.infer_pattern_by_variant(pattern, error_ty, kind, is_struct_field)
            }
        }
    }

    fn bind_name_in_scope(
        &mut self,
        name: String,
        span: Span,
        ty: Type,
        kind: BindingKind,
        origin: BindingOrigin,
    ) -> BindingId {
        self.check_binding_shadows_import(&name, span);

        let shadows = self.shadowed_capture_span(&name);
        let hidden = self.scopes.lookup_binding_id(&name);
        let site = BindingSite {
            name: name.clone(),
            span,
            ty: ty.clone(),
            scope: self.scopes.binding_scope(span),
        };
        let binding_id = self.facts.add_binding(site, kind, origin, shadows);
        if let Some(hidden) = hidden {
            self.facts.record_hidden_binding(binding_id, hidden);
        }
        let scope = self.scopes.current_mut();
        scope.insert_binding(name, ty, binding_id, kind.is_mutable());
        binding_id
    }

    fn shadowed_capture_span(&self, name: &str) -> Option<Span> {
        if name.starts_with('_') {
            return None;
        }
        let shadowed = self.scopes.shadowed_capturable_binding(name)?;
        self.facts.binding_span(shadowed)
    }

    fn try_infer_const_pattern(
        &mut self,
        identifier: &str,
        rest: bool,
        kind: BindingKind,
        expected_ty: &Type,
        span: Span,
    ) -> Option<Pattern> {
        let store = self.store;
        let is_qualified = identifier.contains('.');
        if !is_qualified
            && (!kind.is_pattern_position()
                || self
                    .resolve_bare_variant_type(identifier, expected_ty)
                    .is_some())
        {
            return None;
        }
        let qualified = self.lookup_qualified_name(store, identifier)?;
        let definition = store.get_definition(&qualified)?;
        if !matches!(definition.body, DefinitionBody::Value { .. }) {
            return None;
        }

        let unwrapped_ty = &definition.ty.body;

        let member_name = unqualified_name(&qualified);
        if !definition.is_const()
            && let TypeKind::Nominal { id, .. } = unwrapped_ty.kind()
            && store.variant_of(id.as_str(), member_name).is_some()
        {
            return None;
        }

        if unwrapped_ty.is_function() {
            if !is_qualified {
                return None;
            }
            self.sink.push(if kind.is_match_arm() {
                infer::const_pattern_not_eligible(identifier, span)
            } else {
                infer::const_pattern_outside_match_arm(identifier, span)
            });
            return Some(self.reject_pattern(span));
        }

        let outside_match_arm = !kind.is_match_arm();
        if outside_match_arm {
            self.sink
                .push(infer::const_pattern_outside_match_arm(identifier, span));
            if !kind.is_pattern_position() {
                return Some(self.reject_pattern(span));
            }
        }

        if let Some(definition_span) = TaskState::get_definition_name_span(store, &qualified) {
            self.record_name_use(store, identifier, span, definition_span);
        }

        let resolution = match definition
            .const_value()
            .and_then(|value| value.to_literal())
        {
            Some(value) => ConstructorPatternResolution::ConstValue {
                qualified_name: Symbol::from_raw(qualified),
                value,
            },
            None => ConstructorPatternResolution::Const {
                qualified_name: Symbol::from_raw(qualified),
            },
        };

        let ty = if outside_match_arm {
            expected_ty.clone()
        } else {
            let (const_ty, _) = self.instantiate(&definition.ty);
            let unify_expected = expected_ty.resolve_in(&self.env);
            self.unify(&unify_expected, &const_ty, &span);
            const_ty.resolve_in(&self.env)
        };

        Some(Pattern::EnumVariant {
            identifier: identifier.into(),
            fields: vec![],
            rest,
            resolution,
            ty,
            span,
        })
    }

    fn reject_pattern(&mut self, span: Span) -> Pattern {
        self.facts.add_pattern_error_span(span);
        Pattern::WildCard {
            ty: Type::uninferred(),
            span,
        }
    }

    fn reject_pattern_with_fields(
        &mut self,
        fields: impl Iterator<Item = (Pattern, bool)>,
        reported: ErrorReported,
        kind: BindingKind,
        span: Span,
    ) -> Pattern {
        for (field, is_shorthand) in fields {
            self.infer_pattern_inner(field, Type::error(reported), kind, is_shorthand);
        }
        self.reject_pattern(span)
    }
}

pub(super) fn clear_bindings(pattern: &mut Pattern) {
    match pattern {
        Pattern::Identifier { binding, .. } => *binding = None,
        Pattern::AsBinding {
            pattern, binding, ..
        } => {
            *binding = None;
            clear_bindings(pattern);
        }
        Pattern::Slice { prefix, rest, .. } => {
            prefix.iter_mut().for_each(clear_bindings);
            if let RestPattern::Bind { binding, .. } = rest {
                *binding = None;
            }
        }
        Pattern::Tuple { elements, .. } => elements.iter_mut().for_each(clear_bindings),
        Pattern::EnumVariant { fields, .. } => fields.iter_mut().for_each(clear_bindings),
        Pattern::Struct { fields, .. } => {
            for field in fields {
                clear_bindings(&mut field.value);
            }
        }
        Pattern::Or { patterns, .. } => patterns.iter_mut().for_each(clear_bindings),
        Pattern::Literal { .. } | Pattern::Unit { .. } | Pattern::WildCard { .. } => {}
    }
}

fn is_bare_constructor_name(identifier: &str, fields: &[Pattern], kind: BindingKind) -> bool {
    fields.is_empty() && !identifier.contains('.') && !kind.is_pattern_position()
}

fn narrowed_pattern_type(pattern: &Pattern) -> Option<Type> {
    match pattern {
        Pattern::Slice {
            resolution: SequencePatternResolution::Slice { element_type },
            ..
        } => Some(Type::compound(
            CompoundKind::Slice,
            vec![element_type.clone()],
        )),
        Pattern::EnumVariant { .. } | Pattern::Struct { .. } => pattern.get_type(),
        _ => None,
    }
}
