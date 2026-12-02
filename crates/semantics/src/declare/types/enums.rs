use crate::declare::{
    Declarer, PackageItem, PackageItemKind, collect_enum_attributes, enum_variant_constructor_type,
};
use crate::model::store::Store;
use crate::task::EnvResolve;
use rustc_hash::FxHashMap;
use syntax::ast::{EnumFieldDefinition, EnumVariant, Expression, Generic, Span, VariantFields};
use syntax::go_names;
use syntax::go_names::EnumFieldShape;
use syntax::program::{
    Definition, DefinitionBody, Methods, PRELUDE_PACKAGE_ID, ValueKind, Visibility,
};
use syntax::types::Type;

struct EnumFieldSlot<'a> {
    variant_name: &'a str,
    field_name: &'a str,
    shape: EnumFieldShape,
    field_type: &'a Type,
}

impl Declarer<'_> {
    pub(crate) fn populate_enum(&mut self, store: &mut Store, expression: &mut Expression) {
        let Expression::Enum {
            name,
            name_span,
            generics,
            variants,
            span,
            doc,
            attributes,
            ..
        } = expression
        else {
            unreachable!("populate_enum called with non-Enum expression");
        };
        let attributes = collect_enum_attributes(attributes);
        let qualified_name = self.qualify_name(name);
        let enum_ty = store
            .get_type(&qualified_name)
            .expect("enum type must exist")
            .clone();

        let (generics, new_variants) = self.with_scope(|this| {
            this.put_in_scope(generics);
            this.resolve_generic_bounds(&*store, generics, span);
            let new_variants: Vec<_> = variants
                .iter()
                .map(|variant| this.resolve_enum_variant_fields(&*store, variant, span))
                .collect();
            (generics.clone(), new_variants)
        });

        self.check_enum_field_slot_collisions(name, &new_variants);

        let default_variant = self.resolve_default_variant(&*store, &new_variants);

        let visibility = self
            .current_package(&*store)
            .definitions
            .get(qualified_name.as_str())
            .map(|definition| definition.visibility)
            .unwrap_or(Visibility::Private);

        self.define_package_item(
            store,
            PackageItem {
                kind: PackageItemKind::Enum,
                name,
                name_span: *name_span,
            },
            qualified_name.clone(),
            Definition {
                visibility,
                ty: enum_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::Enum {
                    generics,
                    variants: new_variants.into(),
                    methods: Methods::default(),
                    attributes,
                    default_variant,
                },
            },
        );
    }

    /// Runs after `normalize_registered_component_types`.
    pub(crate) fn derive_enum_constructor_values(
        &mut self,
        store: &mut Store,
        items: &[Expression],
    ) {
        for item in items {
            let Expression::Enum { name, .. } = item else {
                continue;
            };
            let qualified_name = self.qualify_name(name);
            let Some(definition) = store.get_definition(&qualified_name) else {
                continue;
            };
            let DefinitionBody::Enum {
                generics, variants, ..
            } = &definition.body
            else {
                continue;
            };
            let visibility = definition.visibility;
            let generics = generics.clone();
            let variants = variants.clone();
            let Some(enum_ty) = store.get_type(&qualified_name).cloned() else {
                continue;
            };
            let is_prelude = self.cursor.package_id() == PRELUDE_PACKAGE_ID;

            let enum_grants_write = variants.iter().any(|variant| match &variant.fields {
                VariantFields::Unit => false,
                VariantFields::Tuple(fields) | VariantFields::Struct(fields) => {
                    fields.iter().any(|field| store.demotion_changes(&field.ty))
                }
            });

            for variant in &variants {
                self.add_enum_variant_to_scope(
                    variant,
                    name,
                    &enum_ty,
                    &generics,
                    enum_grants_write,
                );
            }

            let variant_definitions: Vec<_> = variants
                .iter()
                .map(|v| {
                    let variant_ty =
                        enum_variant_constructor_type(v, &enum_ty, &generics, enum_grants_write);
                    let qualified_variant_name = qualified_name.with_segment(&v.name);
                    let simple_qualified_name = if is_prelude {
                        Some(self.qualify_name(&v.name))
                    } else {
                        None
                    };
                    (
                        qualified_variant_name,
                        simple_qualified_name,
                        variant_ty,
                        v.name_span,
                        v.doc.clone(),
                    )
                })
                .collect();

            let package = self.current_package_mut(store);

            for (qualified_variant_name, simple_name, variant_ty, variant_name_span, variant_doc) in
                variant_definitions
            {
                let definition = Definition {
                    visibility,
                    ty: variant_ty,
                    name_span: Some(variant_name_span),
                    doc: variant_doc,
                    body: DefinitionBody::Value {
                        kind: ValueKind::Runtime,
                        allowed_lints: vec![],
                        go_hints: vec![],
                        go_name: None,
                        go_type_param_recipe: None,
                        go_type_terms: Vec::new(),
                        superseded_by: None,
                        impl_receiver: None,
                    },
                };
                package
                    .definitions
                    .insert(qualified_variant_name, definition.clone());

                if let Some(simple_qualified_name) = simple_name {
                    package
                        .definitions
                        .insert_if_absent(simple_qualified_name, definition);
                }
            }
        }
    }

    /// Emit's layout dedupes by Go name, so a survivor would take the first type.
    fn check_enum_field_slot_collisions(&mut self, name: &str, variants: &[EnumVariant]) {
        if self.cursor.package_id() == PRELUDE_PACKAGE_ID {
            return;
        }

        let slots = go_names::enum_field_slots(name, variants);

        let mut seen: FxHashMap<String, EnumFieldSlot<'_>> = FxHashMap::default();

        for (vi, variant) in variants.iter().enumerate() {
            let Some(field_shape) = go_names::enum_field_shape(&variant.fields) else {
                continue;
            };

            for (fi, field) in variant.fields.iter().enumerate() {
                let go_name = slots[vi][fi].clone();

                let resolved = field.ty.resolve_in(&self.env);
                let annotation_span = field.annotation.get_span();
                let span = if !annotation_span.is_dummy() {
                    annotation_span
                } else {
                    variant.name_span
                };
                let Some(previous) = seen.get(&go_name) else {
                    seen.insert(
                        go_name,
                        EnumFieldSlot {
                            variant_name: &variant.name,
                            field_name: &field.name,
                            shape: field_shape,
                            field_type: &field.ty,
                        },
                    );
                    continue;
                };

                let ty_a_resolved = previous.field_type.resolve_in(&self.env);
                if matches!(ty_a_resolved, Type::Error(_))
                    || matches!(resolved, Type::Error(_))
                    || ty_a_resolved == resolved
                {
                    continue;
                }

                let loc_a = if previous.shape == EnumFieldShape::Struct {
                    format!("{}.{}.{}", name, previous.variant_name, previous.field_name)
                } else {
                    format!("{}.{}", name, previous.variant_name)
                };
                let loc_b = if field_shape == EnumFieldShape::Struct {
                    format!("{}.{}.{}", name, variant.name, field.name)
                } else {
                    format!("{}.{}", name, variant.name)
                };
                self.sink.push(diagnostics::infer::enum_field_type_conflict(
                    &loc_a,
                    &ty_a_resolved.to_string(),
                    &loc_b,
                    &resolved.to_string(),
                    &go_name,
                    span,
                ));
            }
        }
    }

    fn resolve_default_variant(
        &mut self,
        store: &Store,
        variants: &[EnumVariant],
    ) -> Option<usize> {
        let in_typedef = self.is_d_lis(store);
        let mut marked: Option<(usize, Span)> = None;
        for (index, variant) in variants.iter().enumerate() {
            for attribute in variant
                .attributes
                .iter()
                .filter(|attribute| attribute.name == "default")
            {
                if !attribute.args.is_empty() {
                    self.sink
                        .push(diagnostics::attribute::default_takes_no_arguments(
                            &attribute.span,
                        ));
                }
                if in_typedef {
                    self.sink
                        .push(diagnostics::attribute::default_variant_in_typedef(
                            &attribute.span,
                        ));
                    continue;
                }
                if let Some((_, first_span)) = marked {
                    self.sink
                        .push(diagnostics::attribute::duplicate_default_variant(
                            &attribute.span,
                            &first_span,
                        ));
                    continue;
                }
                if !matches!(variant.fields, VariantFields::Unit) {
                    self.sink
                        .push(diagnostics::attribute::default_variant_with_payload(
                            &variant.name_span,
                        ));
                    continue;
                }
                marked = Some((index, attribute.span));
            }
        }
        marked.map(|(index, _)| index)
    }

    fn resolve_enum_variant_fields(
        &mut self,
        store: &Store,
        enum_variant: &EnumVariant,
        span: &Span,
    ) -> EnumVariant {
        let new_fields = match &enum_variant.fields {
            VariantFields::Unit => VariantFields::Unit,
            VariantFields::Tuple(fields) => {
                let resolved_fields = self.resolve_enum_fields(store, fields, span);
                VariantFields::Tuple(resolved_fields)
            }
            VariantFields::Struct(fields) => {
                let resolved_fields = self.resolve_enum_fields(store, fields, span);
                VariantFields::Struct(resolved_fields)
            }
        };

        EnumVariant {
            doc: enum_variant.doc.clone(),
            attributes: enum_variant.attributes.clone(),
            name: enum_variant.name.clone(),
            name_span: enum_variant.name_span,
            fields: new_fields,
        }
    }

    fn resolve_enum_fields(
        &mut self,
        store: &Store,
        fields: &[EnumFieldDefinition],
        span: &Span,
    ) -> Vec<EnumFieldDefinition> {
        fields
            .iter()
            .map(|f| {
                let resolved_ty = self.convert_to_type(store, &f.annotation, span);
                if let Type::Var { id, .. } = &f.ty {
                    self.env.bind(*id, resolved_ty.clone());
                }
                EnumFieldDefinition {
                    ty: resolved_ty,
                    ..f.clone()
                }
            })
            .collect()
    }

    fn add_enum_variant_to_scope(
        &mut self,
        variant: &EnumVariant,
        enum_name: &str,
        enum_ty: &Type,
        generics: &[Generic],
        enum_grants_write: bool,
    ) {
        let enum_variant_constructor_ty =
            enum_variant_constructor_type(variant, enum_ty, generics, enum_grants_write);
        let qualified_name = format!("{}.{}", enum_name, variant.name);

        let scope = self.scopes.current_mut();

        scope.insert_value(qualified_name.clone(), enum_variant_constructor_ty.clone());

        scope.insert_value_if_absent(variant.name.to_string(), enum_variant_constructor_ty);
    }
}
