use crate::infer::core::context::InferCtx;
use crate::infer::expressions::patterns::is_bare_constructor_name;
use crate::task::EnvResolve;
use std::sync::Arc;
use syntax::ast::{
    BindingKind, ConstructorPatternResolution, Pattern, RecordPatternResolution, Span,
    StructFieldPattern,
};
use syntax::program::{DefinitionBody, FieldKey, constructor_fields};
use syntax::types::{FunctionParameter, Type, substitute, unqualified_name};

impl InferCtx<'_> {
    pub(super) fn infer_enum_variant_pattern(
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

        let constructor_ty = match self.resolve_variant_pattern_constructor(
            &identifier,
            &fields,
            &expected_ty,
            span,
            kind,
        ) {
            Ok(ty) => ty,
            Err(rejected) => return *rejected,
        };

        let (pattern_ty, params) = match self.instantiate(&constructor_ty).0 {
            Type::Function(f) => {
                let f = Arc::try_unwrap(f).unwrap_or_else(|arc| (*arc).clone());
                (*f.return_type, f.params)
            }
            other => (other, vec![]),
        };

        let unify_expected = self.unaliased_resolved(&expected_ty);
        self.unify(&unify_expected.shallow_demoted(), &pattern_ty, &span);

        let new_fields: Vec<_> = fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let param_ty = params
                    .get(i)
                    .map(|param| self.component_type_through_owner(&param.ty, &unify_expected))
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
            self.report_variant_pattern_arity(&params, &new_fields, span);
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
            _ => return self.reject_pattern(span),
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

    fn resolve_variant_pattern_constructor(
        &mut self,
        identifier: &str,
        fields: &[Pattern],
        expected_ty: &Type,
        span: Span,
        kind: BindingKind,
    ) -> Result<Type, Box<Pattern>> {
        let store = self.store;
        let is_bare_name = is_bare_constructor_name(identifier, fields, kind);

        if kind.is_match_arm()
            && let Some(ty) = self.resolve_bare_variant_type(identifier, expected_ty)
        {
            Ok(ty)
        } else if let Some(value_ty) = self.lookup_type(store, identifier) {
            if matches!(self.instantiate(&value_ty).0, Type::Error(_)) {
                return Err(Box::new(self.reject_pattern(span)));
            }
            self.resolve_pattern_constructor(identifier, expected_ty, is_bare_name)
                .ok_or_else(|| {
                    Box::new(self.reject_non_constructor_pattern(
                        identifier,
                        expected_ty,
                        span,
                        kind,
                        fields,
                    ))
                })
        } else if let Some((alias_ty, _)) = self.try_resolve_type_alias_variant(identifier) {
            Ok(alias_ty)
        } else {
            Err(Box::new(self.reject_non_constructor_pattern(
                identifier,
                expected_ty,
                span,
                kind,
                fields,
            )))
        }
    }

    fn report_variant_pattern_arity(
        &mut self,
        params: &[FunctionParameter],
        new_fields: &[Pattern],
        span: Span,
    ) {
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
        if !identifier.contains('.') {
            return self.resolve_bare_variant_type(identifier, expected_ty);
        }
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

    pub(super) fn reject_non_constructor_pattern(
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
            return self.reject_pattern(span);
        }
        if let Some(error) = self.unsupported_go_name_error(self.store, identifier, span) {
            self.sink.push(error);
            return self.reject_pattern(span);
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
            let enum_info = self.enum_name_and_variants(expected_ty);
            self.sink
                .push(diagnostics::infer::enum_variant_constructor_not_found(
                    span,
                    enum_info.as_ref().map(|(n, v)| (n.as_str(), v.as_slice())),
                    &resolved_ty,
                    identifier,
                    kind.is_match_arm(),
                ));
        }
        self.reject_pattern(span)
    }

    pub(super) fn struct_pattern_on_variant_diagnostic(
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
            let enum_info = self.enum_name_and_variants(expected_ty);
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

    pub(super) fn some_enum_has_variant(&self, name: &str) -> bool {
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

    fn enum_name_and_variants(&self, ty: &Type) -> Option<(String, Vec<String>)> {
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
        let resolved = self.unaliased_resolved(ty);
        match &resolved {
            Type::Nominal { id, .. } if store.variants_of(id.as_str()).is_some() => Some(resolved),
            _ => None,
        }
    }

    pub(super) fn resolve_bare_variant_type(
        &self,
        identifier: &str,
        expected_ty: &Type,
    ) -> Option<Type> {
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

    pub(super) fn try_infer_enum_struct_variant(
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

        let unify_expected = self.unaliased_resolved(expected_ty);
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
                    &this.component_type_through_owner(&definition.ty, &unify_expected),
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
