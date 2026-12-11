use crate::infer::core::access::AccessOperation;
use crate::infer::core::context::InferCtx;
use crate::infer::expressions::dot_access::DotAccess;
use crate::infer::expressions::qualified_path::{Construction, ConstructorShape};
use crate::input::loader;
use crate::task::{EnvResolve, TaskState};
use crate::types::promotion::{self, MemberKind, SelectorResolution};
use diagnostics::resolve;
use syntax::ast::{Expression, StructKind, tuple_field_name};
use syntax::go_names;
use syntax::package_id::go_import_default_name;
use syntax::program::{Definition, DefinitionBody, FieldKey};
use syntax::resolution::DotAccessResolution;
use syntax::types::{SubstitutionMap, Symbol, Type, TypeKind, substitute};

impl InferCtx<'_> {
    pub(super) fn as_struct_field(&mut self, args: &DotAccess) -> Option<Expression> {
        let store = self.store;
        let TypeKind::Nominal {
            id: qualified_name, ..
        } = args.deref_ty.kind()
        else {
            return None;
        };
        let resolved_struct_ty = args.deref_ty.clone();
        let TypeKind::Nominal {
            id: struct_name, ..
        } = resolved_struct_ty.kind()
        else {
            return None;
        };
        let struct_name = struct_name.clone();

        let Some(
            definition @ Definition {
                ty: struct_type,
                body:
                    DefinitionBody::Struct {
                        fields: struct_fields,
                        ..
                    },
                ..
            },
        ) = store.get_definition(&struct_name)
        else {
            return None;
        };

        let struct_kind = struct_fields.kind();
        let struct_type = struct_type.clone();
        let is_newtype = definition.newtype_field().is_some();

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

        self.mark_owner_mutated_for_writable_component(
            args.expression,
            args.expression_ty,
            &field.ty,
        );
        let field_type = self.field_type_through_owner(&struct_name, &field.ty, args.expression_ty);
        let field_is_pub = field.visibility.is_public();

        self.record_member_use(args, field.name_span);

        let struct_package = self.other_package(&struct_name);
        if let Some(struct_package) = struct_package
            && !field_is_pub
        {
            self.sink.push(resolve::private_field_access(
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
        let is_exported = field_is_pub || struct_package.is_some();
        let resolution = if struct_kind == StructKind::Tuple {
            DotAccessResolution::TupleStructField { index, is_newtype }
        } else {
            DotAccessResolution::StructField {
                is_exported,
                declaring_type: None,
            }
        };

        Some(self.finish_field_access(args, field_ty, resolution))
    }

    pub(super) fn as_promoted_field(&mut self, args: &DotAccess) -> Option<Expression> {
        let store = self.store;
        let TypeKind::Nominal {
            id: qualified_name, ..
        } = args.deref_ty.kind()
        else {
            return None;
        };
        if !promotion::has_direct_embed(store, &args.deref_ty) {
            return None;
        }

        let SelectorResolution::Found(member) =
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
        self.mark_owner_mutated_for_writable_component(
            args.expression,
            args.expression_ty,
            &field_ty,
        );
        let member_field_ty = field_ty.clone();
        let field_ty =
            self.field_type_through_owner(&member.declaring_type, &field_ty, args.expression_ty);

        let declared_field = store
            .fields_of(member.declaring_type.as_str())
            .and_then(|fields| fields.iter().find(|f| f.name == args.member_name));
        self.record_field_selection(
            FieldKey::Access(args.id),
            declared_field.map_or(&member_field_ty, |field| &field.ty),
            &member.declaring_instance,
        );
        if let Some(field) = declared_field {
            self.record_member_use(args, field.name_span);
        }

        let emits_exported_name = match declared_field {
            Some(field) => {
                let forces_export = store
                    .get_definition(&member.declaring_type)
                    .is_some_and(Definition::is_serialized);
                go_names::struct_field_is_exported(field, forces_export)
            }
            None => visibility.is_public(),
        };

        let declaring_package = self.other_package(&member.declaring_type);
        if let Some(declaring_package) = declaring_package
            && !visibility.is_public()
        {
            self.sink.push(resolve::private_field_access(
                args.member_name,
                qualified_name.as_str(),
                declaring_package,
                *args.span,
            ));
        }

        Some(self.finish_field_access(
            args,
            field_ty,
            DotAccessResolution::StructField {
                is_exported: emits_exported_name || declaring_package.is_some(),
                declaring_type: Some(member.declaring_type),
            },
        ))
    }

    pub(super) fn as_tuple_element(&mut self, args: &DotAccess) -> Option<Expression> {
        let index: usize = args.member_name.parse().ok()?;

        let peeled = args.deref_ty.clone();
        let TypeKind::Tuple(elements) = peeled.kind() else {
            return None;
        };

        if index >= elements.len() {
            return None;
        }

        let element_ty = elements[index].clone();
        Some(self.finish_field_access(
            args,
            element_ty,
            DotAccessResolution::TupleElement { index },
        ))
    }

    fn finish_field_access(
        &mut self,
        args: &DotAccess,
        ty: Type,
        resolution: DotAccessResolution,
    ) -> Expression {
        let expression = self.normalize_receiver(args.build_dot_access(ty.clone(), resolution));
        self.record_access(&expression, AccessOperation::Read);
        if let Some(mut expectation) = self.expectation_at(args.span).cloned() {
            expectation.write_context = self
                .value_write_context(&expression)
                .or(expectation.write_context);
            self.with_expectation(expectation, |this| {
                this.unify(args.expected_ty, &ty, args.span)
            });
        } else {
            self.unify(args.expected_ty, &ty, args.span);
        }
        expression
    }

    pub(super) fn as_package_member(&mut self, args: &DotAccess) -> Option<Expression> {
        let store = self.store;
        let type_name = args.deref_ty.namespace_name()?;
        let namespace_id = args.deref_ty.as_import_namespace();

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
        let package_ty: Type = TypeKind::ImportNamespace(package_id.clone().into()).into();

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
                self.unify(args.expected_ty, &Type::error(reported), args.span);
                reported
            } else if let Some(reason) = store.unsupported_go_symbol(&package_id, args.member_name)
            {
                self.sink.report(resolve::unsupported_go_symbol(
                    args.member_name,
                    go_import_default_name(&package_id),
                    reason,
                    *args.span,
                ))
            } else {
                self.sink.report(resolve::not_found_in_package(
                    args.member_name,
                    display_package,
                    *args.span,
                ))
            };
            return Some(args.build_dot_access(
                Type::error(reported),
                DotAccessResolution::PackageMember {
                    definition: None,
                    instantiation: SubstitutionMap::default(),
                },
            ));
        };
        let member_type = self
            .type_named_as_base(definition)
            .unwrap_or_else(|| TaskState::definition_value_type(store, definition));

        if let Some(definition_span) =
            TaskState::get_definition_name_span(store, &resolved_definition)
        {
            self.record_member_use(args, definition_span);
        }

        self.check_value_reference(
            store.get_definition(&resolved_definition),
            &member_type,
            &format!("{}.{}", display_package, args.member_name),
            *args.span,
        );

        let (member_ty, instantiation) = self.instantiate(&member_type);

        let expected = args.expected_ty.resolve_in(&self.env);
        if !self.is_callee_context()
            && !self.is_dot_access_base()
            && (expected.is_variable() || expected.is_unknown())
        {
            self.record_function_value_obligations(args.member_name, &member_ty, *args.span);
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

    pub(super) fn as_enum_variant(&mut self, args: &DotAccess) -> Option<Expression> {
        let store = self.store;
        let TypeKind::Nominal { id, .. } = args.deref_ty.clone().into_kind() else {
            return None;
        };

        store.variant_of(&id, args.member_name)?;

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

        let is_foreign = self.is_other_lisette_package_type(&id);
        if is_foreign && !visibility.is_public() {
            return None;
        }

        let name_span = *name_span;
        let variant_ty = variant_ty.clone();
        if let Some(definition_span) = name_span {
            self.record_member_use(args, definition_span);
        }

        let (variant_ty, instantiation) = self.instantiate(&variant_ty);
        let enum_ty = variant_ty.get_function_ret().unwrap_or(&variant_ty).clone();
        let owner = self
            .resolve_type_owner(store, args.expression)
            .filter(|owner| owner.fixes_arguments);
        match &owner {
            None => {
                self.unify(&args.deref_ty, &enum_ty, args.span);
            }
            Some(_) if self.is_callee_context() => {}
            Some(owner) => {
                let expected = self.expected_constructed_type(args.expected_ty, &variant_ty);
                let owner_path = args.expression.as_dotted_path().unwrap_or_default();
                self.constrain_construction(
                    owner,
                    &expected,
                    &enum_ty,
                    Construction::new(
                        &owner_path,
                        Some(args.member_name),
                        ConstructorShape::Unit,
                        *args.span,
                    ),
                );
            }
        }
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
