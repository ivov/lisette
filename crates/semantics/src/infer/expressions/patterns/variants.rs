use crate::infer::core::context::InferCtx;
use crate::infer::expressions::patterns::is_bare_constructor_name;
use crate::infer::expressions::qualified_path::{Construction, ConstructorShape};
use crate::model::store::Store;
use crate::task::{EnvResolve, TaskState};
use diagnostics::infer;
use diagnostics::resolve;
use std::sync::Arc;
use syntax::ast::{
    BindingKind, ConstructorPatternResolution, OwnerName, Pattern, RecordPatternResolution, Span,
    StructFieldPattern,
};
use syntax::program::{DefinitionBody, FieldKey, constructor_fields};
use syntax::types::{
    FunctionParameter, Symbol, Type, TypeKind, TypeScheme, substitute, unqualified_name,
};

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

        if let Some(reported) = self.report_generic_alias_qualifier(&identifier, span) {
            let fields = fields.into_iter().map(|field| (field, false));
            return self.reject_pattern_with_fields(fields, reported, kind, span);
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

        let (pattern_ty, params) = match self.instantiate(&constructor_ty).0.into_kind() {
            TypeKind::Function(f) => {
                let f = Arc::try_unwrap(f).unwrap_or_else(|arc| (*arc).clone());
                (*f.return_type, f.params)
            }
            other => (other.into(), vec![]),
        };
        let unify_expected = expected_ty.resolve_in(&self.env);
        self.unify(&unify_expected.shallow_demoted(), &pattern_ty, &span);
        let shape = if fields.is_empty() && !rest {
            ConstructorShape::Unit
        } else {
            ConstructorShape::Tuple
        };
        let owner =
            self.constrain_pattern_owner(&identifier, &unify_expected, &pattern_ty, shape, span);

        let new_fields: Vec<_> = fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let param_ty = params
                    .get(i)
                    .map(|param| self.component_type_through_owner(&param.ty, &unify_expected))
                    .unwrap_or_else(|| {
                        Type::error(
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

        let TypeKind::Nominal { id, .. } = pattern_ty.resolve_in(&self.env).into_kind() else {
            return self.reject_pattern(span);
        };
        let variant_qualified = id.with_segment(unqualified_name(&identifier));
        let definition_span = TaskState::get_definition_name_span(store, &variant_qualified)
            .or_else(|| {
                let written = self.lookup_qualified_name(store, &identifier)?;
                TaskState::get_definition_name_span(store, &written)
            });
        if let Some(definition_span) = definition_span {
            self.record_name_use(store, &identifier, span, definition_span);
        }
        self.record_variant_pattern_fields(span, &id, &identifier, &pattern_ty);
        let resolution = ConstructorPatternResolution::EnumVariant {
            owner: owner.unwrap_or_else(|| OwnerName::Type(id.clone())),
            enum_name: id,
            variant_name: unqualified_name(&identifier).into(),
        };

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
    ) -> Result<TypeScheme, Box<Pattern>> {
        let store = self.store;
        let is_bare_name = is_bare_constructor_name(identifier, fields, kind);

        if kind.is_match_arm()
            && let Some(ty) = self.resolve_bare_variant_type(identifier, expected_ty)
        {
            Ok(ty)
        } else if let Some(value_ty) = self.lookup_type(store, identifier) {
            if self.instantiate(&value_ty).0.is_error() {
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
        } else if let Some(ty) = self.qualified_variant_type(identifier) {
            Ok(ty)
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
        self.sink.push(infer::arg_count_mismatch(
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
    ) -> Option<TypeScheme> {
        if let Some(ty) = self.resolve_variant_type(identifier, expected_ty) {
            return Some(ty);
        }
        let definition = self.named_struct(identifier)?.definition;
        if let Some(constructor_ty) = definition.constructor_type() {
            Some(constructor_ty)
        } else if !is_bare_name && self.store.is_interface(&expected_ty.resolve_in(&self.env)) {
            Some(definition.ty.clone())
        } else {
            None
        }
    }

    fn resolve_variant_type(&self, identifier: &str, expected_ty: &Type) -> Option<TypeScheme> {
        let store = self.store;
        if !identifier.contains('.') {
            return self.resolve_bare_variant_type(identifier, expected_ty);
        }
        let qualified = self.lookup_qualified_name(store, identifier)?;
        let (parent, variant_name) = qualified.rsplit_once('.')?;
        variant_value_type(store, parent, variant_name, || {
            store.get_type(parent).cloned()
        })
    }

    pub(super) fn reject_non_constructor_pattern(
        &mut self,
        identifier: &str,
        expected_ty: &Type,
        span: Span,
        kind: BindingKind,
        fields: &[Pattern],
    ) -> Pattern {
        let error_ty = TypeKind::Error(
            self.sink
                .delay_error("a rejected constructor pattern has no diagnostic"),
        );
        for field in fields {
            self.infer_pattern_inner(field.clone(), error_ty.clone().into(), kind, false);
        }
        if self.may_name_uninferred_export(self.store, identifier) {
            return self.reject_pattern(span);
        }
        if let Some(error) = self.unsupported_go_name_error(self.store, identifier, span) {
            self.sink.push(error);
            return self.reject_pattern(span);
        }

        let resolved_ty = expected_ty.resolve_in(&self.env);
        if self.names_self_outside_impl(identifier) {
            self.sink.push(resolve::self_value_not_supported(span));
        } else if matches!(identifier, "Some" | "None") && resolved_ty.is_value_and_bool() {
            self.sink.push(resolve::option_pattern_on_value_and_bool(
                &resolved_ty,
                identifier,
                span,
            ));
        } else if is_bare_constructor_name(identifier, fields, kind) {
            self.sink.push(infer::uppercase_binding(span, identifier));
        } else {
            let enum_info = self.enum_name_and_variants(expected_ty);
            self.sink.push(resolve::enum_variant_constructor_not_found(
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
        let resolved = self.resolved_enum(&expected_ty.resolve_in(&self.env))?;
        let TypeKind::Nominal { id, .. } = resolved.kind() else {
            return None;
        };
        let variant_name = unqualified_name(identifier);
        let variant = self.store.variant_of(id.as_str(), variant_name)?;
        let name_span = Span::new(span.file_id, span.byte_offset, identifier.len() as u32);
        if variant.fields.is_struct() {
            let enum_info = self.enum_name_and_variants(expected_ty);
            return Some(resolve::enum_variant_constructor_not_found(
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
        Some(infer::struct_pattern_on_tuple_variant(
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
        let display_id = match (resolved.spelling(), resolved.kind()) {
            (Some(spelling), _) => &spelling.alias,
            (None, TypeKind::Nominal { id, .. }) => id,
            (None, _) => return None,
        };
        let enum_ty = self.resolved_enum(&resolved)?;
        let TypeKind::Nominal { id: enum_id, .. } = enum_ty.kind() else {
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

    fn qualified_variant_type(&self, identifier: &str) -> Option<TypeScheme> {
        let store = self.store;
        let (owner, _, variant_name) = self.resolve_qualifier_owner(store, identifier)?;
        variant_value_type(store, &owner.target, variant_name, || {
            store
                .get_definition(&owner.target)
                .map(|definition| definition.ty.clone())
        })
    }

    fn constrain_pattern_owner(
        &mut self,
        identifier: &str,
        expected_ty: &Type,
        pattern_ty: &Type,
        shape: ConstructorShape,
        span: Span,
    ) -> Option<OwnerName> {
        let TypeKind::Nominal { id, .. } = pattern_ty.kind() else {
            return None;
        };
        let store = self.store;
        let names_struct = store.variants_of(id.as_str()).is_none();
        let (owner, owner_path, member) = match self.resolve_qualifier_owner(store, identifier) {
            Some((owner, owner_path, member)) => (owner, owner_path, Some(member)),
            None if names_struct => (
                self.resolve_type_owner_path(store, identifier)?,
                identifier,
                None,
            ),
            None => return None,
        };
        if owner.target != *id {
            return None;
        }
        self.constrain_construction(
            &owner,
            expected_ty,
            pattern_ty,
            Construction::new(owner_path, member, shape, span),
        );
        Some(owner.written)
    }

    fn resolved_enum(&self, ty: &Type) -> Option<Type> {
        let store = self.store;
        let resolved = ty.resolve_in(&self.env);
        match resolved.kind() {
            TypeKind::Nominal { id, .. } if store.variants_of(id.as_str()).is_some() => {
                Some(resolved)
            }
            _ => None,
        }
    }

    pub(super) fn resolve_bare_variant_type(
        &self,
        identifier: &str,
        expected_ty: &Type,
    ) -> Option<TypeScheme> {
        let store = self.store;
        if identifier.contains('.') || !identifier.chars().next().is_some_and(char::is_uppercase) {
            return None;
        }
        let resolved = self.resolved_enum(expected_ty)?;
        let TypeKind::Nominal { id, .. } = resolved.kind() else {
            return None;
        };
        variant_value_type(store, id, identifier, || {
            Some(TypeScheme::mono(resolved.clone()))
        })
    }

    fn struct_variant_constructor(
        &self,
        identifier: &str,
        expected_ty: &Type,
        kind: BindingKind,
    ) -> Option<TypeScheme> {
        kind.is_match_arm()
            .then(|| self.resolve_bare_variant_type(identifier, expected_ty))
            .flatten()
            .or_else(|| self.lookup_type(self.store, identifier))
            .or_else(|| self.qualified_variant_type(identifier))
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
        if let Some(reported) = self.report_generic_alias_qualifier(identifier, *span) {
            let Pattern::Struct { fields, .. } = pattern else {
                unreachable!("try_infer_enum_struct_variant called with non-Struct pattern");
            };
            let fields = fields
                .iter()
                .map(|field| (field.value.clone(), field.is_shorthand()));
            return Some(self.reject_pattern_with_fields(fields, reported, kind, *span));
        }
        let ty = self.struct_variant_constructor(identifier, expected_ty, kind)?;
        let variant_name = unqualified_name(identifier);

        let (value_constructor_type, map) = self.instantiate(&ty);

        let pattern_ty = match value_constructor_type.kind() {
            TypeKind::Function(f) => (*f.return_type).clone(),
            TypeKind::Nominal { .. } => value_constructor_type,
            _ => return None,
        };
        let unify_expected = expected_ty.resolve_in(&self.env);
        self.unify(&unify_expected.shallow_demoted(), &pattern_ty, span);
        let owner = self.constrain_pattern_owner(
            identifier,
            &unify_expected,
            &pattern_ty,
            ConstructorShape::Record,
            *span,
        );

        let resolved_ty = pattern_ty.resolve_in(&self.env);

        let TypeKind::Nominal { id, .. } = resolved_ty.kind() else {
            return None;
        };
        let variant = store.variant_of(id, variant_name)?;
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

        let variant_qualified = id.with_segment(variant_name);
        if let Some(definition_span) =
            TaskState::get_definition_name_span(store, &variant_qualified)
        {
            self.record_name_use(store, identifier, *span, definition_span);
        }
        let resolution = RecordPatternResolution::EnumVariant {
            enum_name: id.clone(),
            variant_name: variant_name.into(),
            owner: owner.unwrap_or_else(|| OwnerName::Type(id.clone())),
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

fn variant_value_type(
    store: &Store,
    enum_id: &str,
    variant_name: &str,
    enum_ty: impl FnOnce() -> Option<TypeScheme>,
) -> Option<TypeScheme> {
    let variant = store.variant_of(enum_id, variant_name)?;
    if let Some(ty) = store.get_type(&Symbol::from_parts(enum_id, variant_name)) {
        return Some(ty.clone());
    }
    variant.fields.is_empty().then(enum_ty).flatten()
}
