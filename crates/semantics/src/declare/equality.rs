use syntax::EcoString;
use syntax::ast::{EnumVariant, Generic, Span, StructFields, VariantFields};
use syntax::program::{DefinitionBody, EqualityRecipe};
use syntax::types::{FunctionParameter, Symbol, Type, TypeKind, TypeScheme};

use crate::declare::{
    Declarer, insert_synthesized_method, resolved_generic_bounds, wrap_with_impl_generics,
};
use crate::model::store::Store;
use crate::task::state::{DerivedAttribute, DerivedAttributeContext, DerivedAttributeTarget};
use crate::types::comparability::BuiltinBound;
use crate::types::comparability::{not_equatable_reason, select_equality};
use std::mem;
use syntax::program::MethodOrigin;
use syntax::types;

fn first_unbound_parameter(ty: &Type, is_unbound: &dyn Fn(&str) -> bool) -> Option<EcoString> {
    if let TypeKind::Parameter(name) = ty.kind()
        && is_unbound(name)
    {
        return Some(name.clone());
    }
    ty.children()
        .into_iter()
        .find_map(|child| first_unbound_parameter(child, is_unbound))
}

fn private_equals_package(store: &Store, id: &str) -> Option<String> {
    match store.get_method(id, "equals") {
        Some(method) if method.visibility.is_public() => None,
        _ => store.package_for_qualified_name(id).map(str::to_string),
    }
}

enum EqualsMethodKind {
    None,
    CoversEveryInstantiation,
    Specialized,
    Conflict,
}

impl Declarer<'_> {
    fn derive_equality(
        &mut self,
        store: &mut Store,
        context: &DerivedAttributeContext,
        candidate: &DerivedAttribute,
    ) -> Option<Symbol> {
        let name = match &candidate.target {
            DerivedAttributeTarget::Misplaced => {
                self.sink
                    .push(diagnostics::attribute::equality_not_a_struct_or_enum(
                        &candidate.span,
                    ));
                return None;
            }
            DerivedAttributeTarget::Struct { name } | DerivedAttributeTarget::Enum { name, .. } => {
                name
            }
        };

        if candidate.has_args {
            self.sink
                .push(diagnostics::attribute::equality_with_arguments(
                    &candidate.span,
                ));
            return None;
        }
        if context.in_typedef_file {
            self.sink
                .push(diagnostics::attribute::equality_in_typedef(&candidate.span));
            return None;
        }

        let qualified = Symbol::from_parts(&context.package_id, name);
        if is_tuple_struct(store, &qualified) {
            self.sink
                .push(diagnostics::attribute::equality_on_tuple_struct(
                    &candidate.span,
                ));
            return None;
        }

        match classify_equals_method(store, &qualified) {
            EqualsMethodKind::CoversEveryInstantiation => {
                if store.is_ufcs_method(qualified.as_str(), "equals") {
                    self.sink
                        .push(diagnostics::attribute::equality_specialized_equals(
                            &candidate.span,
                        ));
                    return None;
                }
                return None;
            }
            EqualsMethodKind::Conflict => {
                self.sink
                    .push(diagnostics::attribute::equality_conflicting_equals(
                        &candidate.span,
                    ));
                return None;
            }
            EqualsMethodKind::Specialized => {
                self.sink
                    .push(diagnostics::attribute::equality_specialized_equals(
                        &candidate.span,
                    ));
                return None;
            }
            EqualsMethodKind::None => {}
        }

        insert_synthesized_method(
            store,
            &context.package_id,
            &qualified,
            "equals",
            |receiver_ty, generics| {
                let fn_ty = Type::function(
                    vec![
                        FunctionParameter::new(receiver_ty.clone()),
                        FunctionParameter::new(receiver_ty),
                    ],
                    Default::default(),
                    Box::new(Type::bool()),
                );

                wrap_with_impl_generics(
                    TypeScheme::mono(fn_ty),
                    generics,
                    &resolved_generic_bounds(generics),
                )
            },
        );
        Some(qualified)
    }

    pub(super) fn derive_equality_and_build_index(&mut self, store: &mut Store) {
        let batches = mem::take(&mut self.pending.equality_attributes);
        let mut derivations = Vec::new();
        for batch in &batches {
            for candidate in &batch.candidates {
                if let Some(derivation) = self.derive_equality(store, &batch.context, candidate) {
                    derivations.push(derivation);
                }
            }
        }
        self.build_equality_index(store);
        self.check_derived_equality(store, &derivations);
    }

    fn check_derived_equality(&mut self, store: &Store, derivations: &[Symbol]) {
        for qualified in derivations {
            let id = qualified.as_str();
            let package_id = store
                .package_for_qualified_name(id)
                .map(str::to_string)
                .unwrap_or_default();
            let name = types::unqualified_name(id).to_string();
            self.report_unequatable_fields(store, &name, qualified, &package_id);
        }
    }

    fn report_unequatable_fields(
        &mut self,
        store: &Store,
        type_name: &str,
        qualified: &Symbol,
        package_id: &str,
    ) {
        let Some(definition) = store.get_definition(qualified.as_str()) else {
            return;
        };
        let (generics, fields): (Vec<Generic>, Vec<(EcoString, Span, Type)>) =
            match &definition.body {
                DefinitionBody::Struct {
                    generics, fields, ..
                } => (
                    generics.clone(),
                    fields
                        .iter()
                        .map(|f| (f.name.clone(), f.name_span, f.ty.clone()))
                        .collect(),
                ),
                DefinitionBody::Enum {
                    generics, variants, ..
                } => (
                    generics.clone(),
                    variants.into_iter().flat_map(variant_field_specs).collect(),
                ),
                _ => return,
            };

        self.with_scope(|this| {
            this.put_type_parameters_in_scope(&generics);
            this.put_generic_bounds_in_scope(&generics);

            for (field_name, field_span, field_ty) in &fields {
                let reason = not_equatable_reason(
                    &this.env,
                    store,
                    field_ty,
                    package_id,
                    &|name| this.type_param_is_equatable(store, name),
                    &|name| this.type_param_satisfies_bound(name, BuiltinBound::Comparable),
                );

                let Some(reason) = reason else { continue };
                let unbound = first_unbound_parameter(field_ty, &|name| {
                    !this.type_param_is_equatable(store, name)
                        && !this.type_param_satisfies_bound(name, BuiltinBound::Comparable)
                });
                let diagnostic = match unbound {
                    Some(parameter) => diagnostics::attribute::cannot_derive_equality_unbound(
                        type_name, field_name, field_span, &parameter,
                    ),
                    None => diagnostics::attribute::cannot_derive_equality(
                        type_name, field_name, field_span, reason,
                    ),
                };

                this.sink.push(diagnostic);
            }
        });
    }

    fn build_equality_index(&mut self, store: &mut Store) {
        let ids: Vec<Symbol> = store
            .packages()
            .values()
            .flat_map(|package| package.definitions.iter())
            .filter_map(|(qualified, definition)| match &definition.body {
                DefinitionBody::Struct { methods, .. } | DefinitionBody::Enum { methods, .. }
                    if methods.contains_key("equals") =>
                {
                    Some(qualified.clone())
                }
                _ => None,
            })
            .collect();

        for id in &ids {
            let id_str = id.as_str();
            let visibility = private_equals_package(store, id_str);
            let classification = classify_equals_method(store, id);
            if store.is_ufcs_method(id_str, "equals")
                && matches!(
                    classification,
                    EqualsMethodKind::CoversEveryInstantiation | EqualsMethodKind::Specialized
                )
            {
                store
                    .equality_index
                    .insert_ufcs_lowered(id.to_string(), visibility);
            } else if matches!(classification, EqualsMethodKind::CoversEveryInstantiation) {
                if store
                    .get_method(id_str, "equals")
                    .is_some_and(|method| method.origin == MethodOrigin::Synthesized)
                {
                    store
                        .equality_index
                        .insert_synthesized_method(id.to_string(), visibility);
                } else {
                    store
                        .equality_index
                        .insert_declared_method(id.to_string(), visibility);
                }
            }
        }
        for id in ids {
            if !store.equality_index.is_synthesized(id.as_str()) {
                continue;
            }
            let fields = synthesized_field_equalities(store, &id);
            store
                .equality_index
                .insert_synthesized_fields(id.to_string(), fields);
        }
    }
}

fn is_tuple_struct(store: &Store, qualified: &Symbol) -> bool {
    matches!(
        store.get_definition(qualified.as_str()).map(|d| &d.body),
        Some(DefinitionBody::Struct {
            fields: StructFields::Tuple(_),
            ..
        })
    )
}

fn classify_equals_method(store: &Store, qualified: &Symbol) -> EqualsMethodKind {
    let Some(definition) = store.get_definition(qualified.as_str()) else {
        return EqualsMethodKind::None;
    };
    let (methods, generics_len) = match &definition.body {
        DefinitionBody::Struct {
            methods, generics, ..
        }
        | DefinitionBody::Enum {
            methods, generics, ..
        } => (methods, generics.len()),
        _ => return EqualsMethodKind::None,
    };

    let Some(method_ty) = methods.get("equals") else {
        return EqualsMethodKind::None;
    };
    if method_ty
        .ty
        .equals_receiver_vars(qualified.as_str(), generics_len, |ty| ty.clone())
        .is_some()
    {
        EqualsMethodKind::CoversEveryInstantiation
    } else if method_ty.ty.body.is_equals_signature(|ty| ty.clone()) {
        EqualsMethodKind::Specialized
    } else {
        EqualsMethodKind::Conflict
    }
}

fn synthesized_field_equalities(store: &Store, id: &Symbol) -> Vec<EqualityRecipe> {
    let package = store
        .package_for_qualified_name(id.as_str())
        .unwrap_or_default();
    let Some(definition) = store.get_definition(id.as_str()) else {
        return Vec::new();
    };
    let select = |generics: &[Generic], ty: &Type| select_equality(store, ty, package, generics);
    match &definition.body {
        DefinitionBody::Struct {
            generics, fields, ..
        } => fields
            .iter()
            .map(|field| select(generics, &field.ty))
            .collect(),
        DefinitionBody::Enum {
            generics, variants, ..
        } => variants
            .iter()
            .flat_map(|variant| variant.fields.iter())
            .map(|field| select(generics, &field.ty))
            .collect(),
        _ => Vec::new(),
    }
}

fn variant_field_specs(variant: &EnumVariant) -> Vec<(EcoString, Span, Type)> {
    match &variant.fields {
        VariantFields::Tuple(fields) => fields
            .iter()
            .map(|field| (variant.name.clone(), variant.name_span, field.ty.clone()))
            .collect(),
        VariantFields::Struct(fields) => fields
            .iter()
            .map(|field| (field.name.clone(), field.name_span, field.ty.clone()))
            .collect(),
        VariantFields::Unit => Vec::new(),
    }
}
