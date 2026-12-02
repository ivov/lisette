use crate::infer::core::context::InferCtx;
use crate::model::store::Store;
use crate::task::EnvResolve;
use syntax::EcoString;
use syntax::ast::{
    BindingKind, Pattern, RecordPatternResolution, Span, StructFieldDefinition, StructFieldPattern,
    StructFields,
};
use syntax::program::{Definition, DefinitionBody, FieldKey};
use syntax::types::{Type, substitute};

impl InferCtx<'_> {
    pub(super) fn resolve_struct_definition(&self, identifier: &str) -> Option<&Definition> {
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

    pub(super) fn reject_unresolved_struct_pattern(
        &mut self,
        identifier: &str,
        fields: &[StructFieldPattern],
        expected_ty: Option<&Type>,
        span: Span,
        kind: BindingKind,
    ) -> Pattern {
        let reported = if let Some(error) =
            self.unsupported_go_name_error(self.store, identifier, span)
        {
            self.sink.report(error)
        } else if self.may_name_uninferred_export(self.store, identifier) {
            self.sink
                .delay_error("a struct from a package that was not inferred has no diagnostic")
        } else {
            let diagnostic = self
                .struct_pattern_on_variant_diagnostic(identifier, fields, expected_ty, span, kind)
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
        self.reject_pattern(span)
    }

    pub(super) fn infer_record_pattern_fields(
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

    fn lookup_struct_pattern_definition<'s>(
        &self,
        store: &'s Store,
        identifier: &str,
    ) -> Option<(EcoString, &'s Type, &'s StructFields)> {
        let qualified_name = self.lookup_qualified_name(store, identifier)?;
        let qualified_name = store
            .unaliased_name(&qualified_name)
            .map_or(qualified_name, Into::into);
        let Definition {
            ty,
            body: DefinitionBody::Struct { fields, .. },
            ..
        } = store.get_definition(&qualified_name)?
        else {
            return None;
        };
        Some((qualified_name, ty, fields))
    }

    fn check_private_pattern_field(
        &mut self,
        field: &StructFieldPattern,
        definition: &StructFieldDefinition,
        qualified_name: &str,
    ) {
        let struct_package = self
            .store
            .package_for_qualified_name(qualified_name)
            .unwrap_or(qualified_name);
        if struct_package != self.cursor.package_id() && !definition.visibility.is_public() {
            self.sink.push(diagnostics::infer::private_field_access(
                &field.name,
                qualified_name,
                struct_package,
                field.value.get_span(),
            ));
        }
    }

    pub(super) fn infer_struct_pattern(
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

        let Some((qualified_name, struct_forall_ty, struct_fields)) =
            self.lookup_struct_pattern_definition(store, identifier)
        else {
            return self
                .try_infer_enum_struct_variant(&pattern, &expected_ty, kind)
                .unwrap_or_else(|| {
                    self.reject_unresolved_struct_pattern(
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
                this.check_private_pattern_field(field, definition, &qualified_name);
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
                        &this.field_type_through_owner(
                            &qualified_name,
                            &definition.ty,
                            &expected_ty,
                        ),
                        &map,
                    )
                })
            },
        );

        let resolved_ty = struct_ty.resolve_in(&self.env);
        let Type::Nominal { id, .. } = &resolved_ty else {
            return self.reject_pattern(span);
        };
        let resolution = RecordPatternResolution::Struct {
            struct_name: id.into(),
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
}
