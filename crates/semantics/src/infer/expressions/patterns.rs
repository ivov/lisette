use rustc_hash::{FxHashMap, FxHashSet};

use std::sync::Arc;
use syntax::ast::{BindingId, BindingKind};
use syntax::ast::{
    ConstructorPatternResolution, Expression, Pattern, RecordPatternResolution, RestPattern,
    SequencePatternResolution, Span, StructFieldPattern, collect_pattern_bindings,
    expand_or_patterns,
};
use syntax::program::{Definition, DefinitionBody, FieldKey, constructor_fields};
use syntax::types::{CompoundKind, ErrorReported, Symbol, Type, substitute, unqualified_name};

use crate::task::EnvResolve;

use crate::infer::core::context::InferCtx;
use crate::infer::core::unify::contains_type_variable;
use crate::model::facts::BindingOrigin;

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
        if let Type::Error(reported) = expected_ty.resolve_in(&self.env) {
            return self.infer_pattern_on_error(pattern, reported, kind, is_struct_field);
        }
        self.facts
            .add_pattern_scrutinee(pattern.get_span(), expected_ty.clone());
        let narrows = matches!(
            pattern,
            Pattern::Slice { .. } | Pattern::EnumVariant { .. } | Pattern::Struct { .. }
        );
        if !narrows
            || self
                .store
                .interface_of(&expected_ty.resolve_in(&self.env))
                .is_none()
        {
            return self.infer_pattern_kind(pattern, expected_ty, kind, is_struct_field);
        }
        let span = pattern.get_span();
        let interface = expected_ty.resolve_in(&self.env);
        let checkpoint = self.sink.checkpoint();
        let inferred = self.infer_pattern_kind(pattern, expected_ty, kind, is_struct_field);
        let Some(narrowed) = narrowed_pattern_type(&inferred) else {
            return inferred;
        };
        let narrowed = narrowed.resolve_in(&self.env);
        if !contains_type_variable(&narrowed) || self.sink.has_errors_since(&checkpoint) {
            return inferred;
        }
        self.sink
            .push(diagnostics::pattern::interface_pattern_type_not_fixed(
                span,
                &interface.to_string(),
                &narrowed.to_string(),
            ));
        self.rejected_pattern(span)
    }

    fn infer_pattern_kind(
        &mut self,
        pattern: Pattern,
        expected_ty: Type,
        kind: BindingKind,
        is_struct_field: bool,
    ) -> Pattern {
        let store = self.store;
        match pattern {
            Pattern::Identifier {
                identifier, span, ..
            } => {
                let is_d_lis = self.is_d_lis(store);
                let binding = self.bind_name_in_scope(
                    identifier.to_string(),
                    span,
                    expected_ty,
                    kind,
                    BindingOrigin::Name {
                        in_typedef: is_d_lis,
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
                        self.check_pattern_literal_range(&literal, &ty, span);
                        Pattern::Literal { literal, ty, span }
                    }
                    _ => unreachable!(),
                }
            }

            Pattern::Tuple { elements, span } => {
                let peeled = self.peel_resolved(&expected_ty);
                let element_types: Vec<Type> = match &peeled {
                    Type::Tuple(types) if types.len() == elements.len() => types.clone(),
                    Type::Tuple(types) => {
                        let reported = self.sink.report(diagnostics::infer::tuple_arity_mismatch(
                            elements.len(),
                            types.len(),
                            span,
                        ));
                        elements.iter().map(|_| Type::Error(reported)).collect()
                    }
                    _ => {
                        let vars: Vec<Type> =
                            elements.iter().map(|_| self.new_type_var()).collect();
                        let tuple_ty = Type::Tuple(vars.clone());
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

            Pattern::WildCard { span } => Pattern::WildCard { span },

            Pattern::Unit { span, .. } => {
                let unit_ty = Type::unit();
                self.unify(&expected_ty, &unit_ty, &span);
                Pattern::Unit { ty: unit_ty, span }
            }

            pattern @ Pattern::Slice { .. } => {
                let resolved_ty = self.peel_resolved(&expected_ty);
                if let Type::Array { length, element } = &resolved_ty {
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
                    self.sink
                        .push(diagnostics::infer::uppercase_binding(name_span, &name));
                }
                match pattern.as_ref() {
                    Pattern::Identifier { identifier, .. } => {
                        self.sink.push(diagnostics::infer::redundant_as_identifier(
                            identifier, &name, span,
                        ));
                    }
                    Pattern::WildCard { .. } => {
                        self.sink
                            .push(diagnostics::infer::redundant_as_wildcard(&name, span));
                    }
                    Pattern::Literal { literal, .. } => {
                        self.sink.push(diagnostics::infer::redundant_as_literal(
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
        let error_ty = Type::Error(reported);
        match pattern {
            Pattern::EnumVariant { ref identifier, .. } if identifier.contains('.') => {
                self.infer_pattern_kind(pattern, error_ty, kind, is_struct_field)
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
                self.infer_pattern_kind(pattern, error_ty, kind, is_struct_field)
            }
            Pattern::Struct {
                ref identifier,
                ref fields,
                span,
                ..
            } if !self.some_enum_has_variant(identifier) => {
                self.unresolved_struct_pattern(identifier, fields, None, span, kind)
            }
            Pattern::EnumVariant { fields, span, .. } => {
                for field in fields {
                    self.infer_pattern_inner(field, error_ty.clone(), kind, false);
                }
                self.rejected_pattern(span)
            }
            Pattern::Struct { fields, span, .. } => {
                for field in fields {
                    let is_shorthand = field.is_shorthand();
                    self.infer_pattern_inner(field.value, error_ty.clone(), kind, is_shorthand);
                }
                self.rejected_pattern(span)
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
                            in_typedef: false,
                            shorthand_field: false,
                        },
                    );
                }
                self.rejected_pattern(span)
            }
            Pattern::Identifier { .. }
            | Pattern::AsBinding { .. }
            | Pattern::Literal { .. }
            | Pattern::WildCard { .. }
            | Pattern::Unit { .. } => {
                self.infer_pattern_kind(pattern, error_ty, kind, is_struct_field)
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
        self.check_binding_shadows_import(&name, span, origin.is_typedef());

        let shadows = self.shadowed_capture_span(&name);
        let hidden = self.scopes.lookup_binding_id(&name);
        let binding_id = self
            .facts
            .add_binding(name.clone(), span, kind, origin, shadows);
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

    fn infer_array_pattern(
        &mut self,
        pattern: Pattern,
        length: u64,
        element_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let Pattern::Slice {
            prefix, rest, span, ..
        } = pattern
        else {
            unreachable!("infer_array_pattern called with non-Slice pattern");
        };
        let store = self.store;
        let inferred_prefix: Vec<_> = prefix
            .into_iter()
            .map(|p| self.infer_pattern_inner(p, element_ty.clone(), kind, false))
            .collect();

        let prefix_count = inferred_prefix.len() as u64;
        let arity_ok = if rest.is_present() {
            prefix_count <= length
        } else {
            prefix_count == length
        };
        if !arity_ok {
            self.sink
                .push(diagnostics::infer::array_pattern_length_mismatch(
                    length,
                    inferred_prefix.len(),
                    rest.is_present(),
                    span,
                ));
        }

        let rest = if let RestPattern::Bind { name, span, .. } = rest {
            let remaining = length.saturating_sub(inferred_prefix.len() as u64);
            let rest_ty = if let Type::Error(reported) = element_ty.shallow_resolve_in(&self.env) {
                Type::Error(reported)
            } else {
                self.declarer().type_array(remaining, element_ty.clone())
            };
            let is_typedef = self.is_d_lis(store);
            let binding = self.bind_name_in_scope(
                name.to_string(),
                span,
                rest_ty,
                kind,
                BindingOrigin::Name {
                    in_typedef: is_typedef,
                    shorthand_field: false,
                },
            );
            RestPattern::Bind {
                name,
                span,
                binding: Some(binding),
            }
        } else {
            rest
        };

        Pattern::Slice {
            prefix: inferred_prefix,
            rest,
            resolution: SequencePatternResolution::Array {
                element_type: element_ty,
                length,
            },
            span,
        }
    }

    fn infer_slice_pattern(
        &mut self,
        pattern: Pattern,
        resolved_ty: Type,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let Pattern::Slice {
            prefix, rest, span, ..
        } = pattern
        else {
            unreachable!("infer_slice_pattern called with non-Slice pattern");
        };
        let store = self.store;
        let element_ty = match resolved_ty.as_compound() {
            Some((CompoundKind::Slice, args)) if args.len() == 1 => args[0].clone(),
            _ => {
                let element_ty = self.new_type_var();
                let slice_ty = self.declarer().type_slice(element_ty.clone());
                self.unify(&expected_ty, &slice_ty, &span);
                element_ty
            }
        };

        let inferred_prefix: Vec<_> = prefix
            .into_iter()
            .map(|p| self.infer_pattern_inner(p, element_ty.clone(), kind, false))
            .collect();

        let rest = if let RestPattern::Bind { name, span, .. } = rest {
            let rest_ty = if let Type::Error(reported) = element_ty.shallow_resolve_in(&self.env) {
                Type::Error(reported)
            } else {
                self.declarer().type_slice(element_ty.clone())
            };
            let is_typedef = self.is_d_lis(store);
            let binding = self.bind_name_in_scope(
                name.to_string(),
                span,
                rest_ty,
                kind,
                BindingOrigin::Name {
                    in_typedef: is_typedef,
                    shorthand_field: false,
                },
            );
            RestPattern::Bind {
                name,
                span,
                binding: Some(binding),
            }
        } else {
            rest
        };

        Pattern::Slice {
            prefix: inferred_prefix,
            rest,
            resolution: SequencePatternResolution::Slice {
                element_type: element_ty,
            },
            span,
        }
    }

    fn infer_enum_variant_pattern(
        &mut self,
        pattern: Pattern,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let Pattern::EnumVariant {
            identifier,
            fields,
            rest,
            span,
            ..
        } = pattern
        else {
            unreachable!("infer_enum_variant_pattern called with non-EnumVariant pattern");
        };
        let store = self.store;
        if fields.is_empty()
            && let Some(result) =
                self.try_infer_const_pattern(&identifier, rest, kind, &expected_ty, span)
        {
            return result;
        }

        let is_bare_name = is_bare_constructor_name(&identifier, &fields, kind);

        let constructor_ty = if kind.is_match_arm()
            && let Some(ty) = self.resolve_bare_variant_type(&identifier, &expected_ty)
        {
            ty
        } else if let Some(value_ty) = self.lookup_type(store, &identifier) {
            if matches!(self.instantiate(&value_ty).0, Type::Error(_)) {
                return self.rejected_pattern(span);
            }
            let Some(ty) =
                self.resolve_pattern_constructor(&identifier, &expected_ty, is_bare_name)
            else {
                return self.reject_non_constructor_pattern(
                    &identifier,
                    &expected_ty,
                    span,
                    kind,
                    &fields,
                );
            };
            ty
        } else if let Some((alias_ty, _)) = self.try_resolve_type_alias_variant(&identifier) {
            alias_ty
        } else {
            return self.reject_non_constructor_pattern(
                &identifier,
                &expected_ty,
                span,
                kind,
                &fields,
            );
        };

        let (pattern_ty, params) = match self.instantiate(&constructor_ty).0 {
            Type::Function(f) => {
                let f = Arc::try_unwrap(f).unwrap_or_else(|arc| (*arc).clone());
                (*f.return_type, f.params)
            }
            other => (other, vec![]),
        };

        let unify_expected = self.peel_resolved(&expected_ty);
        self.unify(&unify_expected.shallow_demoted(), &pattern_ty, &span);

        let new_fields: Vec<_> = fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let param_ty = params
                    .get(i)
                    .map(|param| self.granted_component_type(&param.ty, &unify_expected))
                    .unwrap_or_else(|| {
                        Type::Error(
                            self.sink
                                .delay_error("an extra variant pattern field has no diagnostic"),
                        )
                    });
                self.infer_pattern_inner(f.clone(), param_ty, kind, false)
            })
            .collect();

        if !rest && params.len() != new_fields.len() {
            let actual_types: Vec<Type> = new_fields
                .iter()
                .map(|p| p.get_type().unwrap_or_else(|| self.new_type_var()))
                .collect();
            let expected_types: Vec<Type> = params.iter().map(|param| param.ty.clone()).collect();
            self.sink.push(diagnostics::infer::arity_mismatch(
                &expected_types,
                &actual_types,
                &[],
                true,
                None,
                span,
            ));
        }

        let resolved_ty = pattern_ty.resolve_in(&self.env);
        let resolution = match &resolved_ty {
            Type::Nominal { id, .. } => {
                let variant_name = unqualified_name(&identifier);
                let variant_qualified = id.with_segment(variant_name);
                if let Some(definition_span) =
                    self.get_definition_name_span(store, &variant_qualified)
                {
                    self.facts.add_usage(span, definition_span);
                }

                ConstructorPatternResolution::EnumVariant {
                    enum_name: id.clone(),
                    variant_name: identifier.clone(),
                }
            }
            _ => return self.rejected_pattern(span),
        };

        if let ConstructorPatternResolution::EnumVariant {
            enum_name,
            variant_name,
        } = &resolution
        {
            self.record_variant_pattern_fields(span, enum_name, variant_name, &pattern_ty);
        }

        Pattern::EnumVariant {
            identifier,
            fields: new_fields,
            rest,
            resolution,
            ty: pattern_ty,
            span,
        }
    }

    fn record_variant_pattern_fields(
        &mut self,
        span: Span,
        enum_name: &str,
        variant_name: &str,
        pattern_ty: &Type,
    ) {
        let instance = pattern_ty.resolve_in(&self.env);
        let store = self.store;
        let Some(constructor) =
            constructor_fields(enum_name, Some(variant_name), &instance, |id| {
                store.get_definition(id)
            })
        else {
            return;
        };
        for (index, field) in constructor.fields.iter().enumerate() {
            self.record_field_selection(
                FieldKey::PatternPosition(span, index),
                field.declared_ty,
                &instance,
            );
        }
    }

    fn resolve_pattern_constructor(
        &self,
        identifier: &str,
        expected_ty: &Type,
        is_bare_name: bool,
    ) -> Option<Type> {
        if let Some(ty) = self.resolve_variant_type(identifier, expected_ty) {
            return Some(ty);
        }
        let definition = self.resolve_struct_definition(identifier)?;
        if let Some(constructor_ty) = definition.constructor_type() {
            Some(constructor_ty)
        } else if !is_bare_name
            && self
                .store
                .interface_of(&expected_ty.resolve_in(&self.env))
                .is_some()
        {
            Some(definition.ty.clone())
        } else {
            None
        }
    }

    fn resolve_variant_type(&self, identifier: &str, expected_ty: &Type) -> Option<Type> {
        let store = self.store;
        // A bare name is a variant of the scrutinee's enum, if any.
        if !identifier.contains('.') {
            return self.resolve_bare_variant_type(identifier, expected_ty);
        }
        // A qualified name is a variant when it is an enum's own nested member.
        let qualified = self.lookup_qualified_name(store, identifier)?;
        let (parent, variant_name) = qualified.rsplit_once('.')?;
        let variant = store.variant_of(parent, variant_name)?;
        if let Some(ty) = store.get_type(&qualified) {
            return Some(ty.clone());
        }
        variant
            .fields
            .is_empty()
            .then(|| store.get_type(parent).cloned())
            .flatten()
    }

    fn resolve_struct_definition(&self, identifier: &str) -> Option<&Definition> {
        let store = self.store;
        let qualified_name = self.lookup_qualified_name(store, identifier)?;
        let definition = store.get_definition(&qualified_name)?;
        match &definition.body {
            DefinitionBody::Struct { .. } => Some(definition),
            DefinitionBody::TypeAlias { .. } => {
                let underlying = store.unaliased(&definition.ty).into_type();
                let Type::Nominal { id, .. } = underlying else {
                    return None;
                };
                let target = store.get_definition(&id)?;
                matches!(target.body, DefinitionBody::Struct { .. }).then_some(target)
            }
            _ => None,
        }
    }

    fn reject_non_constructor_pattern(
        &mut self,
        identifier: &str,
        expected_ty: &Type,
        span: Span,
        kind: BindingKind,
        fields: &[Pattern],
    ) -> Pattern {
        let error_ty = Type::Error(
            self.sink
                .delay_error("a rejected constructor pattern has no diagnostic"),
        );
        for field in fields {
            self.infer_pattern_inner(field.clone(), error_ty.clone(), kind, false);
        }
        if self.may_name_uninferred_export(self.store, identifier) {
            return self.rejected_pattern(span);
        }
        if let Some(error) = self.unsupported_go_name_error(self.store, identifier, span) {
            self.sink.push(error);
            return self.rejected_pattern(span);
        }

        let resolved_ty = expected_ty.resolve_in(&self.env);
        if matches!(identifier, "Some" | "None") && resolved_ty.is_value_and_bool() {
            self.sink
                .push(diagnostics::infer::option_pattern_on_value_and_bool(
                    &resolved_ty,
                    identifier,
                    span,
                ));
        } else if is_bare_constructor_name(identifier, fields, kind) {
            self.sink
                .push(diagnostics::infer::uppercase_binding(span, identifier));
        } else {
            let enum_info = self.get_enum_variant_info(expected_ty);
            self.sink
                .push(diagnostics::infer::enum_variant_constructor_not_found(
                    span,
                    enum_info.as_ref().map(|(n, v)| (n.as_str(), v.as_slice())),
                    &resolved_ty,
                    identifier,
                    kind.is_match_arm(),
                ));
        }
        self.rejected_pattern(span)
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

        let definition_ty = &definition.ty;
        let unwrapped_ty = definition_ty.unwrap_forall();

        // Enum-variant resolution takes precedence, so a unit variant of its own
        // enum type stays on the enum-variant path.
        let member_name = unqualified_name(&qualified);
        if !definition.is_const()
            && let Type::Nominal { id, .. } = unwrapped_ty
            && store.variant_of(id.as_str(), member_name).is_some()
        {
            return None;
        }

        if matches!(unwrapped_ty, Type::Function(_)) {
            if !is_qualified {
                return None;
            }
            self.sink.push(if kind.is_match_arm() {
                diagnostics::infer::const_pattern_not_eligible(identifier, span)
            } else {
                diagnostics::infer::const_pattern_outside_match_arm(identifier, span)
            });
            return Some(self.rejected_pattern(span));
        }

        let outside_match_arm = !kind.is_match_arm();
        if outside_match_arm {
            self.sink
                .push(diagnostics::infer::const_pattern_outside_match_arm(
                    identifier, span,
                ));
            if !kind.is_pattern_position() {
                return Some(self.rejected_pattern(span));
            }
        }

        if let Some(definition_span) = self.get_definition_name_span(store, &qualified) {
            self.facts.add_usage(span, definition_span);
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
            let (const_ty, _) = self.instantiate(definition_ty);
            let unify_expected = self.peel_resolved(expected_ty);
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

    fn unresolved_struct_pattern(
        &mut self,
        identifier: &str,
        fields: &[StructFieldPattern],
        expected_ty: Option<&Type>,
        span: Span,
        kind: BindingKind,
    ) -> Pattern {
        let reported =
            if let Some(error) = self.unsupported_go_name_error(self.store, identifier, span) {
                self.sink.report(error)
            } else if self.may_name_uninferred_export(self.store, identifier) {
                self.sink
                    .delay_error("a struct from a package that was not inferred has no diagnostic")
            } else {
                let diagnostic = self
                    .variant_shape_diagnostic(identifier, fields, expected_ty, span, kind)
                    .unwrap_or_else(|| diagnostics::infer::struct_not_found(identifier, span));
                self.sink.report(diagnostic)
            };

        for field in fields {
            let is_shorthand = field.is_shorthand();
            self.infer_pattern_inner(
                field.value.clone(),
                Type::Error(reported),
                kind,
                is_shorthand,
            );
        }
        self.rejected_pattern(span)
    }

    fn variant_shape_diagnostic(
        &self,
        identifier: &str,
        fields: &[StructFieldPattern],
        expected_ty: Option<&Type>,
        span: Span,
        kind: BindingKind,
    ) -> Option<diagnostics::LisetteDiagnostic> {
        let expected_ty = expected_ty?;
        let resolved = self.peel_to_enum(&expected_ty.resolve_in(&self.env))?;
        let Type::Nominal { id, .. } = &resolved else {
            return None;
        };
        let variant_name = unqualified_name(identifier);
        let variant = self.store.variant_of(id.as_str(), variant_name)?;
        let name_span = Span::new(span.file_id, span.byte_offset, identifier.len() as u32);
        if variant.fields.is_struct() {
            let enum_info = self.get_enum_variant_info(expected_ty);
            return Some(diagnostics::infer::enum_variant_constructor_not_found(
                name_span,
                enum_info.as_ref().map(|(n, v)| (n.as_str(), v.as_slice())),
                &resolved,
                identifier,
                kind.is_match_arm(),
            ));
        }
        let arguments: Vec<&str> = (0..variant.fields.len())
            .map(|index| {
                fields
                    .get(index)
                    .filter(|field| {
                        matches!(&field.value, Pattern::Identifier { identifier, .. } if identifier == &field.name)
                    })
                    .map_or("_", |field| field.name.as_str())
            })
            .collect();
        let written = if arguments.is_empty() {
            identifier.to_string()
        } else {
            format!("{identifier}({})", arguments.join(", "))
        };
        Some(diagnostics::infer::struct_pattern_on_tuple_variant(
            variant_name,
            &written,
            name_span,
        ))
    }

    fn rejected_pattern(&mut self, span: Span) -> Pattern {
        self.facts.add_pattern_error_span(span);
        Pattern::WildCard { span }
    }

    fn some_enum_has_variant(&self, name: &str) -> bool {
        self.store.packages().values().any(|package| {
            package.definitions.values().any(|definition| {
                matches!(
                    &definition.body,
                    DefinitionBody::Enum { variants, .. }
                        if variants.contains_name(name)
                )
            })
        })
    }

    /// Infer record fields and report unknown or omitted names in source order.
    fn infer_record_pattern_fields(
        &mut self,
        pattern: &Pattern,
        available: &[String],
        owner_ty: &Type,
        kind: BindingKind,
        mut field_type: impl FnMut(&mut Self, &StructFieldPattern) -> Option<Type>,
    ) -> Vec<StructFieldPattern> {
        let Pattern::Struct {
            fields, rest, span, ..
        } = pattern
        else {
            unreachable!("record field inference requires a record pattern");
        };
        let inferred = fields
            .iter()
            .map(|field| {
                let ty = field_type(self, field).unwrap_or_else(|| {
                    Type::Error(self.sink.report(diagnostics::infer::member_not_found(
                        owner_ty,
                        &field.name,
                        *span,
                        Some(available),
                        None,
                        false,
                    )))
                });
                StructFieldPattern {
                    name: field.name.clone(),
                    name_span: field.name_span,
                    value: self.infer_pattern_inner(
                        field.value.clone(),
                        ty,
                        kind,
                        field.is_shorthand(),
                    ),
                }
            })
            .collect();
        if !rest {
            let missing: Vec<String> = available
                .iter()
                .filter(|name| {
                    !fields
                        .iter()
                        .any(|field| field.name.as_str() == name.as_str())
                })
                .cloned()
                .collect();
            if !missing.is_empty() {
                self.sink
                    .push(diagnostics::infer::pattern_missing_fields(&missing, *span));
            }
        }
        inferred
    }

    fn infer_struct_pattern(
        &mut self,
        pattern: Pattern,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let Pattern::Struct {
            identifier,
            fields,
            rest,
            span,
            ..
        } = &pattern
        else {
            unreachable!("infer_struct_pattern called with non-Struct pattern");
        };
        let rest = *rest;
        let span = *span;
        let store = self.store;
        if kind.is_match_arm()
            && self
                .resolve_bare_variant_type(identifier, &expected_ty)
                .is_some()
            && let Some(result) = self.try_infer_enum_struct_variant(&pattern, &expected_ty, kind)
        {
            return result;
        }

        let Some(qualified_name) = self.lookup_qualified_name(store, identifier) else {
            return self
                .try_infer_enum_struct_variant(&pattern, &expected_ty, kind)
                .unwrap_or_else(|| {
                    self.unresolved_struct_pattern(
                        identifier,
                        fields,
                        Some(&expected_ty),
                        span,
                        kind,
                    )
                });
        };
        let qualified_name = store
            .unaliased_name(&qualified_name)
            .map_or(qualified_name, Into::into);
        let Some(Definition {
            ty: struct_forall_ty,
            body:
                DefinitionBody::Struct {
                    fields: struct_fields,
                    ..
                },
            ..
        }) = store.get_definition(&qualified_name)
        else {
            return self
                .try_infer_enum_struct_variant(&pattern, &expected_ty, kind)
                .unwrap_or_else(|| {
                    self.unresolved_struct_pattern(
                        identifier,
                        fields,
                        Some(&expected_ty),
                        span,
                        kind,
                    )
                });
        };

        self.track_name_usage(store, &qualified_name, &span, identifier.len() as u32);

        let (struct_ty, map) = self.instantiate(struct_forall_ty);

        self.unify(
            &expected_ty.resolve_in(&self.env).shallow_demoted(),
            &struct_ty,
            &span,
        );

        let scrutinee_error = match expected_ty.shallow_resolve_in(&self.env) {
            Type::Error(reported) => Some(reported),
            _ => None,
        };

        let struct_package = store
            .package_for_qualified_name(&qualified_name)
            .unwrap_or(&qualified_name);
        let is_cross_package = struct_package != self.cursor.package_id();

        let available: Vec<String> = struct_fields.iter().map(|f| f.name.to_string()).collect();

        let new_fields = self.infer_record_pattern_fields(
            &pattern,
            &available,
            &struct_ty,
            kind,
            |this, field| {
                let definition = struct_fields
                    .iter()
                    .find(|declared| declared.name == field.name)?;
                if is_cross_package && !definition.visibility.is_public() {
                    this.sink.push(diagnostics::infer::private_field_access(
                        &field.name,
                        &qualified_name,
                        struct_package,
                        field.value.get_span(),
                    ));
                }
                this.facts.add_usage(field.name_span, definition.name_span);
                this.record_field_selection(
                    FieldKey::Pattern(field.name_span),
                    &definition.ty,
                    &struct_ty,
                );
                Some(if let Some(reported) = scrutinee_error {
                    Type::Error(reported)
                } else {
                    substitute(
                        &this.granted_field_type(&qualified_name, &definition.ty, &expected_ty),
                        &map,
                    )
                })
            },
        );

        let resolved_ty = struct_ty.resolve_in(&self.env);
        let resolution = match &resolved_ty {
            Type::Nominal { id, .. } => RecordPatternResolution::Struct {
                struct_name: id.into(),
            },
            _ => return self.rejected_pattern(span),
        };

        Pattern::Struct {
            identifier: identifier.clone(),
            fields: new_fields,
            rest,
            resolution,
            ty: struct_ty,
            span,
        }
    }

    fn infer_or_pattern(
        &mut self,
        patterns: Vec<Pattern>,
        span: Span,
        expected_ty: Type,
        kind: BindingKind,
    ) -> Pattern {
        let first = self.infer_pattern_inner(
            patterns
                .first()
                .cloned()
                .unwrap_or(Pattern::WildCard { span }),
            expected_ty.clone(),
            kind,
            false,
        );
        let first_bindings = collect_pattern_bindings(&first);
        let first_names: FxHashSet<&str> = first_bindings
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();

        let first_binding_types: FxHashMap<String, Type> = first_bindings
            .iter()
            .filter_map(|(name, _)| {
                self.scopes
                    .lookup_value(name)
                    .map(|ty| (name.clone(), ty.clone()))
            })
            .collect();

        let mut inferred = vec![first];
        let mut only_in_later_alternatives: Vec<(String, Span)> = Vec::new();

        for pattern in patterns.iter().skip(1) {
            let alt = self.with_temporary_bindings(|this| {
                this.with_scope(|this| {
                    let alt =
                        this.infer_pattern_inner(pattern.clone(), expected_ty.clone(), kind, false);
                    let alt_bindings = collect_pattern_bindings(&alt);
                    let alt_names: FxHashSet<&str> =
                        alt_bindings.iter().map(|(name, _)| name.as_str()).collect();

                    if first_names != alt_names {
                        let missing_in_alt: Vec<&str> =
                            first_names.difference(&alt_names).copied().collect();
                        let missing_in_first: Vec<&str> =
                            alt_names.difference(&first_names).copied().collect();

                        let error_span = or_pattern_error_span(
                            &first_bindings,
                            &alt_bindings,
                            &missing_in_alt,
                            &missing_in_first,
                        );

                        this.sink
                            .push(diagnostics::infer::or_pattern_binding_mismatch(
                                error_span.unwrap_or(span),
                                &missing_in_alt,
                                &missing_in_first,
                            ));
                        this.facts.add_pattern_error_span(span);
                        only_in_later_alternatives.extend(
                            alt_bindings
                                .iter()
                                .filter(|(name, _)| missing_in_first.contains(&name.as_str()))
                                .cloned(),
                        );
                    } else {
                        this.check_or_pattern_binding_types(&alt_bindings, &first_binding_types);
                    }
                    alt
                })
            });
            let mut alt = alt;
            for expansion in expand_or_patterns(&alt, &|_| true) {
                for (name, alt_span) in collect_pattern_bindings(&expansion.pattern) {
                    if let Some((_, first_span)) = first_bindings.iter().find(|(n, _)| *n == name) {
                        self.facts.add_usage(alt_span, *first_span);
                    }
                }
            }
            clear_bindings(&mut alt);
            inferred.push(alt);
        }

        let mut bound_late: FxHashSet<String> = FxHashSet::default();
        for (name, name_span) in only_in_later_alternatives {
            if bound_late.insert(name.clone()) {
                let reported = self
                    .sink
                    .delay_error("a binding missing from the first alternative has no diagnostic");
                self.bind_name_in_scope(
                    name,
                    name_span,
                    Type::Error(reported),
                    kind,
                    BindingOrigin::Name {
                        in_typedef: false,
                        shorthand_field: false,
                    },
                );
            }
        }

        Pattern::Or {
            patterns: inferred,
            span,
        }
    }

    fn check_or_pattern_binding_types(
        &mut self,
        alt_bindings: &[(String, Span)],
        first_binding_types: &FxHashMap<String, Type>,
    ) {
        for (name, alt_span) in alt_bindings {
            if let Some(first_ty) = first_binding_types.get(name)
                && let Some(alt_ty) = self.scopes.lookup_value(name)
            {
                let first_resolved = first_ty.resolve_in(&self.env);
                let alt_resolved = alt_ty.resolve_in(&self.env);
                if first_resolved != alt_resolved {
                    self.sink.push(diagnostics::infer::or_pattern_type_mismatch(
                        *alt_span,
                        &first_resolved.to_string(),
                        &alt_resolved.to_string(),
                    ));
                }
            }
        }
    }

    fn get_enum_variant_info(&self, ty: &Type) -> Option<(String, Vec<String>)> {
        let store = self.store;
        let resolved = ty.resolve_in(&self.env);
        let Type::Nominal { id: display_id, .. } = &resolved else {
            return None;
        };
        let enum_ty = self.peel_to_enum(&resolved)?;
        let Type::Nominal { id: enum_id, .. } = &enum_ty else {
            return None;
        };
        let variants = store.variants_of(enum_id.as_str())?;
        let variant_names: Vec<String> = variants.iter().map(|v| v.name.to_string()).collect();
        let display_name = self.enum_display_name(display_id.as_str());
        Some((display_name, variant_names))
    }

    fn enum_display_name(&self, id: &str) -> String {
        let store = self.store;
        let simple = unqualified_name(id);
        let Some(package_id) = store.package_for_qualified_name(id) else {
            return simple.to_string();
        };
        if package_id == self.cursor.package_id()
            || self.imports.unprefixed_imports.contains(package_id)
        {
            return simple.to_string();
        }
        for (prefix, imported_package_id) in self.imports.packages() {
            if imported_package_id == package_id {
                return format!("{}.{}", prefix, simple);
            }
        }
        simple.to_string()
    }

    /// Tries to resolve an identifier like `api.UIEvent.Click` through a type alias.
    ///
    /// Returns the variant constructor type and the variant name if successful.
    /// For tuple variants, returns the function type (e.g., `fn(string) -> Event`).
    /// For unit variants, returns the enum type directly.
    fn try_resolve_type_alias_variant(&self, identifier: &str) -> Option<(Type, String)> {
        let store = self.store;
        let (type_part, variant_name) = identifier.rsplit_once('.')?;

        let qualified_name = self.lookup_qualified_name(store, type_part)?;
        let def = store.get_definition(&qualified_name)?;
        let DefinitionBody::TypeAlias { .. } = &def.body else {
            return None;
        };
        let underlying = store.unaliased(&def.ty).into_type();

        if let Type::Nominal { id: enum_id, .. } = &underlying
            && let Some(variant) = store.variant_of(enum_id.as_str(), variant_name)
        {
            let variant_qualified_name = enum_id.with_segment(variant_name);
            if let Some(variant_ty) = store.get_type(&variant_qualified_name) {
                return Some((variant_ty.clone(), variant_name.to_string()));
            }
            if variant.fields.is_empty() {
                return Some((underlying.clone(), variant_name.to_string()));
            }
        }

        None
    }

    fn peel_to_enum(&self, ty: &Type) -> Option<Type> {
        let store = self.store;
        let resolved = self.peel_resolved(ty);
        match &resolved {
            Type::Nominal { id, .. } if store.variants_of(id.as_str()).is_some() => Some(resolved),
            _ => None,
        }
    }

    fn resolve_bare_variant_type(&self, identifier: &str, expected_ty: &Type) -> Option<Type> {
        let store = self.store;
        if identifier.contains('.') || !identifier.chars().next().is_some_and(char::is_uppercase) {
            return None;
        }
        let resolved = self.peel_to_enum(expected_ty)?;
        let Type::Nominal { id, .. } = &resolved else {
            return None;
        };
        let variant = store.variant_of(id.as_str(), identifier)?;
        let variant_qualified = id.with_segment(identifier);
        if let Some(ty) = store.get_type(&variant_qualified) {
            return Some(ty.clone());
        }
        variant.fields.is_empty().then(|| resolved.clone())
    }

    /// Tries to infer an enum struct variant pattern like `Move { x, y }`.
    fn try_infer_enum_struct_variant(
        &mut self,
        pattern: &Pattern,
        expected_ty: &Type,
        kind: BindingKind,
    ) -> Option<Pattern> {
        let Pattern::Struct {
            identifier,
            rest,
            span,
            ..
        } = pattern
        else {
            unreachable!("try_infer_enum_struct_variant called with non-Struct pattern");
        };
        let rest = *rest;
        let store = self.store;
        let bare_variant = if kind.is_match_arm() {
            self.resolve_bare_variant_type(identifier, expected_ty)
                .map(|ty| (ty, unqualified_name(identifier).to_string()))
        } else {
            None
        };

        let (ty, variant_name) = if let Some(resolved) = bare_variant {
            resolved
        } else if let Some(ty) = self.lookup_type(store, identifier) {
            let variant_name = unqualified_name(identifier);
            (ty, variant_name.to_string())
        } else if let Some((alias_ty, variant_name)) =
            self.try_resolve_type_alias_variant(identifier)
        {
            (alias_ty, variant_name)
        } else {
            return None;
        };

        let (value_constructor_type, map) = self.instantiate(&ty);

        let pattern_ty = match value_constructor_type {
            Type::Function(f) => (*f.return_type).clone(),
            Type::Nominal { .. } => value_constructor_type,
            _ => return None,
        };

        let unify_expected = self.peel_resolved(expected_ty);
        self.unify(&unify_expected.shallow_demoted(), &pattern_ty, span);

        let resolved_ty = pattern_ty.resolve_in(&self.env);

        let Type::Nominal { id, .. } = &resolved_ty else {
            return None;
        };
        let variant = store.variant_of(id, &variant_name)?;
        if !variant.fields.is_struct() {
            return None;
        }

        let variant_fields = &variant.fields;
        let available: Vec<String> = variant_fields.iter().map(|f| f.name.to_string()).collect();

        let new_fields = self.infer_record_pattern_fields(
            pattern,
            &available,
            &pattern_ty,
            kind,
            |this, field| {
                let definition = variant_fields
                    .iter()
                    .find(|declared| declared.name == field.name)?;
                this.facts.add_usage(field.name_span, definition.name_span);
                this.record_field_selection(
                    FieldKey::Pattern(field.name_span),
                    &definition.ty,
                    &pattern_ty,
                );
                Some(substitute(
                    &this.granted_component_type(&definition.ty, &unify_expected),
                    &map,
                ))
            },
        );

        let variant_qualified = id.with_segment(&variant_name);
        if let Some(definition_span) = self.get_definition_name_span(store, &variant_qualified) {
            self.facts.add_usage(*span, definition_span);
        }
        let resolution = RecordPatternResolution::EnumVariant {
            enum_name: id.clone(),
            variant_name: identifier.into(),
        };

        Some(Pattern::Struct {
            identifier: identifier.into(),
            fields: new_fields,
            rest,
            resolution,
            ty: pattern_ty,
            span: *span,
        })
    }
}

/// Resets binder ids of a pattern whose bindings the checker dropped.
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

fn or_pattern_error_span(
    first_bindings: &[(String, Span)],
    alt_bindings: &[(String, Span)],
    missing_in_alt: &[&str],
    missing_in_first: &[&str],
) -> Option<Span> {
    if let Some(name) = missing_in_alt.first() {
        first_bindings
            .iter()
            .find(|(n, _)| n == *name)
            .map(|(_, s)| *s)
    } else if let Some(name) = missing_in_first.first() {
        alt_bindings
            .iter()
            .find(|(n, _)| n == *name)
            .map(|(_, s)| *s)
    } else {
        None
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
