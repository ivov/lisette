use crate::infer::core::context::InferCtx;
use crate::infer::expressions::dot_access::DotAccessResolutionArgs;
use crate::input::loader;
use crate::task::EnvResolve;
use crate::types::promotion::{self, MemberKind, Resolution};
use syntax::ast::{Expression, StructKind, tuple_field_name};
use syntax::go_names;
use syntax::program::{
    Definition, DefinitionBody, DotAccessResolution, FieldKey, go_import_default_name,
};
use syntax::types::{SubstitutionMap, Symbol, Type, substitute};

impl InferCtx<'_> {
    pub(super) fn as_struct_field(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let store = self.store;
        let Type::Nominal {
            id: qualified_name, ..
        } = &args.deref_ty
        else {
            return None;
        };
        let resolved_struct_ty = store.unaliased(&args.deref_ty).into_type();
        let Type::Nominal {
            id: struct_name, ..
        } = &resolved_struct_ty
        else {
            return None;
        };
        let struct_name = struct_name.clone();

        let Some(Definition {
            ty: struct_type,
            body:
                DefinitionBody::Struct {
                    fields: struct_fields,
                    generics,
                    ..
                },
            ..
        }) = store.get_definition(&struct_name)
        else {
            return None;
        };

        let struct_kind = struct_fields.kind();
        let struct_type = struct_type.clone();
        let is_newtype =
            struct_kind == StructKind::Tuple && struct_fields.len() == 1 && generics.is_empty();

        let field_name = if struct_kind == StructKind::Tuple {
            if let Ok(index) = args.member_name.parse::<usize>() {
                tuple_field_name(index).to_string()
            } else {
                args.member_name.to_string()
            }
        } else {
            args.member_name.to_string()
        };

        let (index, field) = struct_fields
            .iter()
            .enumerate()
            .find(|(_, f)| f.name == field_name)?;

        self.mark_component_grant(args.expression, args.expression_ty, &field.ty);
        let field_type = self.granted_field_type(&struct_name, &field.ty, args.expression_ty);
        let field_is_pub = field.visibility.is_public();

        self.facts.add_usage(*args.span, field.name_span);

        let struct_package = store
            .package_for_qualified_name(&struct_name)
            .unwrap_or(&struct_name);
        let is_cross_package = struct_package != self.cursor.package_id();

        if is_cross_package && !field_is_pub {
            self.sink.push(diagnostics::infer::private_field_access(
                args.member_name,
                qualified_name,
                struct_package,
                *args.span,
            ));
        }

        let (struct_ty, map) = self.instantiate(&struct_type);
        let field_ty = substitute(&field_type, &map);
        self.record_field_selection(FieldKey::Access(args.id), &field.ty, &struct_ty);

        self.unify(&args.deref_ty.shallow_demoted(), &struct_ty, args.span);
        self.unify(args.expected_ty, &field_ty, args.span);

        let is_exported = field_is_pub || is_cross_package;
        let resolution = if struct_kind == StructKind::Tuple {
            DotAccessResolution::TupleStructField { index, is_newtype }
        } else {
            DotAccessResolution::StructField {
                is_exported,
                declaring_type: None,
            }
        };

        Some(args.build_dot_access(field_ty, resolution))
    }

    pub(super) fn as_promoted_field(
        &mut self,
        args: &DotAccessResolutionArgs,
    ) -> Option<Expression> {
        let store = self.store;
        let Type::Nominal {
            id: qualified_name, ..
        } = &args.deref_ty
        else {
            return None;
        };
        if !promotion::has_direct_embed(store, &args.deref_ty) {
            return None;
        }

        let Resolution::Found(member) =
            promotion::resolve_selector(store, &args.deref_ty, args.member_name)
        else {
            return None;
        };
        let MemberKind::Field {
            ty: field_ty,
            visibility,
        } = member.kind
        else {
            return None;
        };
        self.mark_component_grant(args.expression, args.expression_ty, &field_ty);
        let member_field_ty = field_ty.clone();
        let field_ty =
            self.granted_field_type(&member.declaring_type, &field_ty, args.expression_ty);

        let declared_field = store
            .fields_of(member.declaring_type.as_str())
            .and_then(|fields| fields.iter().find(|f| f.name == args.member_name));
        self.record_field_selection(
            FieldKey::Access(args.id),
            declared_field.map_or(&member_field_ty, |field| &field.ty),
            &member.declaring_instance,
        );
        if let Some(field) = declared_field {
            self.facts.add_usage(*args.span, field.name_span);
        }

        // Go names the field where it is declared, not at the receiver.
        let emits_exported_name = match declared_field {
            Some(field) => {
                let forces_export = store
                    .get_definition(&member.declaring_type)
                    .is_some_and(Definition::is_serialized);
                go_names::struct_field_is_exported(field, forces_export)
            }
            None => visibility.is_public(),
        };

        let declaring_package = store
            .package_for_qualified_name(member.declaring_type.as_str())
            .unwrap_or_else(|| member.declaring_type.as_str());
        let is_cross_package = declaring_package != self.cursor.package_id();
        if is_cross_package && !visibility.is_public() {
            self.sink.push(diagnostics::infer::private_field_access(
                args.member_name,
                qualified_name.as_str(),
                declaring_package,
                *args.span,
            ));
        }

        self.unify(args.expected_ty, &field_ty, args.span);

        Some(args.build_dot_access(
            field_ty,
            DotAccessResolution::StructField {
                is_exported: emits_exported_name || is_cross_package,
                declaring_type: Some(member.declaring_type),
            },
        ))
    }

    pub(super) fn as_tuple_element(
        &mut self,
        args: &DotAccessResolutionArgs,
    ) -> Option<Expression> {
        let index: usize = args.member_name.parse().ok()?;

        let peeled = self.store.unaliased(&args.deref_ty).into_type();
        let Type::Tuple(elements) = &peeled else {
            return None;
        };

        if index >= elements.len() {
            return None;
        }

        let element_ty = elements[index].clone();
        self.unify(args.expected_ty, &element_ty, args.span);

        Some(args.build_dot_access(element_ty, DotAccessResolution::TupleElement { index }))
    }

    pub(super) fn as_package_member(
        &mut self,
        args: &DotAccessResolutionArgs,
    ) -> Option<Expression> {
        let store = self.store;
        let type_name = args.deref_ty.namespace_name()?;
        let namespace_id = args.deref_ty.as_import_namespace();

        // Look up by type-derived name first (works for non-aliased imports).
        // For aliased imports (e.g. `import u "utils"`), the map key is "u" but
        // the type name is "utils", so fall back to matching by import package id.
        let package_id = self
            .imports
            .namespace(type_name)
            .filter(|package_id| {
                namespace_id.is_none_or(|namespace_id| *package_id == namespace_id)
            })
            .or_else(|| {
                let package_id = namespace_id?;
                self.imports
                    .namespaces()
                    .find(|imported_package_id| *imported_package_id == package_id)
            })?;
        let package_id = package_id.to_string();
        let display_package = loader::import_display_name(type_name);
        let package_ty = Type::ImportNamespace(package_id.clone().into());

        let resolved_definition = Symbol::from_parts(&package_id, args.member_name);
        let Some(definition) = store
            .get_package(&package_id)
            .and_then(|package| package.definitions.get(resolved_definition.as_str()))
            .filter(|definition| {
                definition.visibility.is_public() && !store.is_test_definition(definition)
            })
        else {
            let reported = if store.uninferred_package_may_export(&package_id, args.member_name) {
                let reported = self
                    .sink
                    .delay_error("a member of a package that was not inferred has no diagnostic");
                self.unify(args.expected_ty, &Type::Error(reported), args.span);
                reported
            } else if let Some(reason) = store.unsupported_go_symbol(&package_id, args.member_name)
            {
                self.sink.report(diagnostics::infer::unsupported_go_symbol(
                    args.member_name,
                    go_import_default_name(&package_id),
                    reason,
                    *args.span,
                ))
            } else {
                self.sink
                    .report(diagnostics::infer::function_or_value_not_found_in_package(
                        args.member_name,
                        display_package,
                        *args.span,
                    ))
            };
            return Some(args.build_dot_access(
                Type::Error(reported),
                DotAccessResolution::PackageMember {
                    definition: None,
                    instantiation: SubstitutionMap::default(),
                },
            ));
        };
        let member_type = self
            .type_named_as_base(definition)
            .unwrap_or_else(|| self.resolve_definition_value_type(store, definition));

        if let Some(definition_span) = self.get_definition_name_span(store, &resolved_definition) {
            self.facts.add_usage(*args.span, definition_span);
        }

        self.check_value_reference(
            store.get_definition(&resolved_definition),
            &member_type,
            &format!("{}.{}", display_package, args.member_name),
            *args.span,
        );

        let (package_ty, _) = self.instantiate(&package_ty);
        let (member_ty, instantiation) = self.instantiate(&member_type);

        let expected = args.expected_ty.resolve_in(&self.env);
        if !self.is_callee_context()
            && !self.is_dot_access_base()
            && (expected.is_variable() || expected.is_unknown())
        {
            self.function_values_without_context.insert(*args.span);
        }

        self.unify(&args.deref_ty, &package_ty, args.span);
        self.unify(args.expected_ty, &member_ty, args.span);

        Some(args.build_dot_access(
            member_ty,
            DotAccessResolution::PackageMember {
                definition: Some(resolved_definition),
                instantiation,
            },
        ))
    }

    pub(super) fn as_enum_variant(&mut self, args: &DotAccessResolutionArgs) -> Option<Expression> {
        let store = self.store;
        let Type::Nominal { id, .. } = store.unaliased(&args.deref_ty).into_type() else {
            return None;
        };

        let definition = store.get_definition(&id)?;

        let is_enum_variant = match &definition.body {
            DefinitionBody::Enum { variants, .. } => variants.contains_name(args.member_name),
            _ => return None,
        };

        if !is_enum_variant {
            return None;
        }

        let variant_qualified_name = id.with_segment(args.member_name);
        let variant_definition = store.get_definition(&variant_qualified_name)?;

        let Definition {
            ty: variant_ty,
            visibility,
            name_span,
            body: DefinitionBody::Value { .. },
            ..
        } = variant_definition
        else {
            return None;
        };

        let is_foreign = self.is_foreign_type(&id);
        if is_foreign && !visibility.is_public() {
            return None;
        }

        let name_span = *name_span;
        let variant_ty = variant_ty.clone();
        if let Some(definition_span) = name_span {
            self.facts.add_usage(*args.span, definition_span);
        }

        let (variant_ty, instantiation) = self.instantiate(&variant_ty);
        self.unify(args.expected_ty, &variant_ty, args.span);
        Some(args.build_dot_access(
            variant_ty,
            DotAccessResolution::EnumVariant {
                definition: variant_qualified_name,
                instantiation,
            },
        ))
    }
}
