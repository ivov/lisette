use crate::declare::*;
use syntax::program::{Method, MethodOrigin};
use syntax::types::TypeKind;

pub(super) fn enum_variant_constructor_type(
    enum_variant: &EnumVariant,
    enum_ty: &Type,
    generics: &[Generic],
    enum_grants_write: bool,
) -> Type {
    if enum_variant.fields.is_empty() {
        if enum_grants_write {
            return match enum_ty.kind() {
                TypeKind::Forall {
                    vars: variables,
                    body,
                } => TypeKind::Forall {
                    vars: variables.clone(),
                    body: Box::new(body.as_ref().clone().make_writable()),
                }
                .into(),
                _ => enum_ty.clone().make_writable(),
            };
        }
        return enum_ty.clone();
    }

    let return_type = enum_ty.unwrap_forall().clone();

    let fn_ty = Type::function(
        enum_variant
            .fields
            .iter()
            .map(|field| FunctionParameter::new(field.ty.clone()))
            .collect(),
        Default::default(),
        return_type.into(),
    );

    forall_over_generics(generics, fn_ty)
}

pub(crate) fn forall_over_generics(generics: &[Generic], body: Type) -> Type {
    if generics.is_empty() {
        body
    } else {
        TypeKind::Forall {
            vars: generics.iter().map(|g| g.name.clone()).collect(),
            body: Box::new(body),
        }
        .into()
    }
}

pub(super) fn insert_synthesized_method(
    store: &mut Store,
    package_id: &str,
    qualified: &Symbol,
    name: &str,
    method_type: impl FnOnce(Type, &[Generic]) -> Type,
) {
    let Some(scheme) = store.get_type(qualified.as_str()) else {
        return;
    };
    let receiver_ty = scheme.unwrap_forall().clone();
    let Some(definition) = store.get_definition(qualified.as_str()) else {
        return;
    };
    let (DefinitionBody::Struct { generics, .. } | DefinitionBody::Enum { generics, .. }) =
        &definition.body
    else {
        return;
    };
    let method_ty = method_type(receiver_ty, generics);
    let visibility = definition.visibility;
    let name_span = definition.name_span;

    let package = store.edit_package(package_id).expect("package must exist");
    if let Some(methods) = package
        .definitions
        .get_mut(qualified.as_str())
        .and_then(Definition::methods_mut)
    {
        methods.insert(
            name.into(),
            Method {
                source_name: name.into(),
                ty: method_ty,
                visibility,
                origin: MethodOrigin::Synthesized,
                name_span,
                doc: None,
                allowed_lints: vec![],
                go_hints: vec![],
                superseded_by: None,
            },
        );
    }
}

pub(super) fn wrap_with_impl_generics(
    fn_ty: &Type,
    generics: &[Generic],
    impl_bounds: &[Bound],
) -> Type {
    if generics.is_empty() {
        return fn_ty.clone();
    }

    let impl_variables: Vec<syntax::EcoString> = generics.iter().map(|g| g.name.clone()).collect();

    let add_impl_bounds = |existing_bounds: &[Bound]| -> Vec<Bound> {
        impl_bounds
            .iter()
            .cloned()
            .chain(existing_bounds.iter().cloned())
            .collect()
    };

    match fn_ty.kind() {
        TypeKind::Forall {
            vars: variables,
            body,
        } => {
            let new_body = match body.as_ref().kind() {
                TypeKind::Function(f) => f.rebuild(
                    f.params.clone(),
                    add_impl_bounds(&f.bounds),
                    f.return_type.clone(),
                ),
                _ => *body.clone(),
            };

            TypeKind::Forall {
                vars: impl_variables
                    .into_iter()
                    .chain(variables.clone())
                    .collect(),
                body: Box::new(new_body),
            }
            .into()
        }
        TypeKind::Function(f) => TypeKind::Forall {
            vars: impl_variables,
            body: Box::new(f.rebuild(
                f.params.clone(),
                add_impl_bounds(&f.bounds),
                f.return_type.clone(),
            )),
        }
        .into(),
        _ => TypeKind::Forall {
            vars: impl_variables,
            body: Box::new(fn_ty.clone()),
        }
        .into(),
    }
}
