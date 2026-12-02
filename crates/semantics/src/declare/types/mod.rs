use crate::declare::Declarer;
use crate::declare::types::embeds::embed_field_visibility;
use rustc_hash::FxHashSet;
use syntax::ast::{Expression, Span, StructFieldDefinition, StructFields};
use syntax::containment::{EnumPayloads, definition_contains_by_value, newtype_contains_itself};
use syntax::program::{
    AliasKind, Definition, DefinitionBody, PRELUDE_PACKAGE_ID, Visibility, is_go_import,
};
use syntax::types::{CompoundKind, SimpleKind, Type};
use syntax::walk::{Visit, Walk};

use crate::model::store::Store;

mod embeds;
mod enums;

impl Declarer<'_> {
    pub(super) fn declare_struct(&mut self, store: &mut Store, expression: &mut Expression) {
        let Expression::Struct {
            name,
            name_span,
            generics,
            fields,
            span,
            doc,
            attributes,
            ..
        } = expression
        else {
            unreachable!("declare_struct called with non-Struct expression");
        };
        let attributes = super::collect_struct_and_alias_attributes(attributes, generics);
        let qualified_name = self.qualify_name(name);
        let struct_ty = store
            .get_type(&qualified_name)
            .expect("struct type scheme must exist")
            .clone();

        let (generics, new_fields) = self.with_scope(|this| {
            this.put_type_parameters_in_scope(generics);
            this.convert_generic_bounds(&*store, generics, span);

            let new_fields = fields
                .iter()
                .map(|field| {
                    let field_ty = this.convert_to_type(&*store, &field.annotation, span);
                    let visibility = if field.is_embedded() {
                        embed_field_visibility(&*store, &field_ty)
                    } else {
                        field.visibility
                    };
                    StructFieldDefinition {
                        ty: field_ty,
                        visibility,
                        ..field.clone()
                    }
                })
                .collect();

            let new_fields = match fields {
                StructFields::Record(_) => StructFields::Record(new_fields),
                StructFields::Tuple(_) => StructFields::Tuple(new_fields),
            };
            (generics.clone(), new_fields)
        });

        let visibility = self
            .current_package(&*store)
            .definitions
            .get(qualified_name.as_str())
            .map(|definition| definition.visibility)
            .unwrap_or(Visibility::Private);

        self.define_package_item(
            store,
            super::PackageItem {
                kind: super::PackageItemKind::Struct,
                name,
                name_span: *name_span,
            },
            qualified_name.clone(),
            Definition {
                visibility,
                ty: struct_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::Struct {
                    generics,
                    fields: new_fields,
                    methods: Default::default(),
                    attributes,
                },
            },
        );
    }

    pub(super) fn check_package_recursive_types(&mut self, store: &Store, package_id: &str) {
        if is_go_import(package_id) {
            return;
        }
        let Some(package) = store.get_package(package_id) else {
            return;
        };

        let mut targets: Vec<(&str, &str, Span)> = package
            .definitions
            .iter()
            .filter(|(_, definition)| matches!(definition.body, DefinitionBody::Struct { .. }))
            .filter_map(|(qualified_name, definition)| {
                let span = definition.name_span?;
                if package.is_typedef(span.file_id) {
                    return None;
                }
                Some((qualified_name.as_str(), qualified_name.last_segment(), span))
            })
            .collect();
        targets.sort_by_key(|(_, _, span)| (span.file_id, span.byte_offset));

        let mut flagged: FxHashSet<String> = FxHashSet::default();
        for (qualified_name, name, span) in targets {
            if definition_contains_by_value(
                qualified_name,
                qualified_name,
                EnumPayloads::Skip,
                &flagged,
                |id| store.get_definition(id),
            ) {
                self.sink
                    .push(diagnostics::infer::recursive_type(name, span));
                flagged.insert(qualified_name.to_string());
            } else if let Some(field_ty) = store
                .get_definition(qualified_name)
                .and_then(Definition::newtype_field)
                && newtype_contains_itself(qualified_name, &flagged, |id| store.get_definition(id))
            {
                self.sink
                    .push(diagnostics::infer::recursive_newtype(name, field_ty, span));
                flagged.insert(qualified_name.to_string());
            }
        }
    }

    pub(super) fn declare_type_alias(&mut self, store: &mut Store, expression: &mut Expression) {
        self.with_scope(|this| this.declare_type_alias_inside_new_scope(store, expression));
    }

    fn declare_type_alias_inside_new_scope(
        &mut self,
        store: &mut Store,
        expression: &mut Expression,
    ) {
        let Expression::TypeAlias {
            name,
            name_span,
            generics,
            annotation,
            attributes,
            span,
            doc,
            ..
        } = expression
        else {
            unreachable!("declare_type_alias called with non-TypeAlias expression");
        };
        let qualified_name = self.qualify_name(name);

        self.put_type_parameters_in_scope(generics);
        self.convert_generic_bounds(&*store, generics, span);
        let generics = generics.clone();
        let attributes = super::collect_struct_and_alias_attributes(attributes, &generics);

        if annotation.is_opaque() {
            if !self.in_typedef_file(&*store) {
                self.sink
                    .push(diagnostics::infer::opaque_type_outside_typedef(*span));
            }

            let visibility = self
                .current_package(&*store)
                .definitions
                .get(qualified_name.as_str())
                .map(|definition| definition.visibility)
                .unwrap_or(Visibility::Private);

            let alias_ty = if name == "Never" && generics.is_empty() {
                Type::Never
            } else {
                let params: Vec<Type> = generics
                    .iter()
                    .map(|g| Type::Parameter(g.name.clone()))
                    .collect();

                let canonical_ty = if self.cursor.package_id() == PRELUDE_PACKAGE_ID {
                    if let Some(simple) = SimpleKind::from_name(name) {
                        Type::Simple(simple)
                    } else if let Some(compound) = CompoundKind::from_name(name) {
                        Type::Compound {
                            kind: compound,
                            args: params.into(),
                            writable: false,
                        }
                    } else {
                        Type::Nominal {
                            id: qualified_name.clone(),
                            params: params.into(),
                            writable: false,
                        }
                    }
                } else {
                    Type::Nominal {
                        id: qualified_name.clone(),
                        params: params.into(),
                        writable: false,
                    }
                };

                if generics.is_empty() {
                    canonical_ty
                } else {
                    Type::Forall {
                        vars: generics.iter().map(|g| g.name.clone()).collect(),
                        body: Box::new(canonical_ty),
                    }
                }
            };

            self.define_package_item(
                store,
                super::PackageItem {
                    kind: super::PackageItemKind::TypeAlias,
                    name,
                    name_span: *name_span,
                },
                qualified_name,
                Definition {
                    visibility,
                    ty: alias_ty,
                    name_span: Some(*name_span),
                    doc: doc.clone(),
                    body: DefinitionBody::TypeAlias {
                        generics,
                        alias: AliasKind::Opaque(annotation.clone()),
                        methods: Default::default(),
                        attributes,
                    },
                },
            );

            return;
        }

        let body_ty = self.convert_alias_target_to_type(&*store, annotation, span);
        let body_ty = if self.is_alias_body_circular(&*store, &body_ty, &qualified_name) {
            Type::Error(
                self.sink
                    .report(diagnostics::infer::circular_type_alias(name, *span)),
            )
        } else {
            body_ty
        };

        let params: Vec<Type> = generics
            .iter()
            .map(|g| Type::Parameter(g.name.clone()))
            .collect();
        let alias_reference = Type::Nominal {
            id: qualified_name.clone(),
            params: params.into(),
            writable: false,
        };
        let alias_ty = if generics.is_empty() {
            alias_reference
        } else {
            Type::Forall {
                vars: generics.iter().map(|g| g.name.clone()).collect(),
                body: Box::new(alias_reference),
            }
        };

        let visibility = self
            .current_package(&*store)
            .definitions
            .get(qualified_name.as_str())
            .map(|definition| definition.visibility)
            .unwrap_or(Visibility::Private);

        self.define_package_item(
            store,
            super::PackageItem {
                kind: super::PackageItemKind::TypeAlias,
                name,
                name_span: *name_span,
            },
            qualified_name,
            Definition {
                visibility,
                ty: alias_ty,
                name_span: Some(*name_span),
                doc: doc.clone(),
                body: DefinitionBody::TypeAlias {
                    generics,
                    alias: AliasKind::Transparent {
                        annotation: annotation.clone(),
                        target: body_ty,
                    },
                    methods: Default::default(),
                    attributes,
                },
            },
        );
    }

    fn is_alias_body_circular(&self, store: &Store, body_ty: &Type, qualified_name: &str) -> bool {
        alias_body_reaches(store, body_ty, qualified_name, &mut Walk::default())
    }
}

fn alias_body_reaches<'s>(
    store: &'s Store,
    ty: &'s Type,
    alias_id: &str,
    walk: &mut Walk<&'s str>,
) -> bool {
    if let Type::Nominal { id, .. } = ty {
        if id == alias_id {
            return true;
        }
        if let Visit::First = walk.enter(id.as_str()) {
            let reaches = match store.get_definition(id.as_str()) {
                Some(Definition {
                    body:
                        DefinitionBody::TypeAlias {
                            alias: AliasKind::Transparent { target, .. },
                            ..
                        },
                    ..
                }) => alias_body_reaches(store, target, alias_id, walk),
                _ => false,
            };
            walk.leave();
            if reaches {
                return true;
            }
        }
    }
    ty.children()
        .any(|child| alias_body_reaches(store, child, alias_id, walk))
}
