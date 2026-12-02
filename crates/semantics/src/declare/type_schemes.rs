use crate::declare::*;

pub(super) fn enum_variant_constructor_type(
    enum_variant: &EnumVariant,
    enum_ty: &Type,
    generics: &[Generic],
    enum_grants_write: bool,
) -> Type {
    if enum_variant.fields.is_empty() {
        if enum_grants_write {
            return match enum_ty {
                Type::Forall {
                    vars: variables,
                    body,
                } => Type::Forall {
                    vars: variables.clone(),
                    body: Box::new(body.as_ref().clone().make_writable()),
                },
                other => other.clone().make_writable(),
            };
        }
        return enum_ty.clone();
    }

    let return_type = match enum_ty {
        Type::Forall { body, .. } => body.as_ref().clone(),
        _ => enum_ty.clone(),
    };

    let fn_ty = Type::function(
        enum_variant
            .fields
            .iter()
            .map(|field| FunctionParameter::new(field.ty.clone()))
            .collect(),
        Default::default(),
        return_type.into(),
    );

    if generics.is_empty() {
        fn_ty
    } else {
        Type::Forall {
            vars: generics.iter().map(|g| g.name.clone()).collect(),
            body: Box::new(fn_ty),
        }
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

    match fn_ty {
        Type::Forall {
            vars: variables,
            body,
        } => {
            let new_body = match body.as_ref() {
                Type::Function(f) => f.rebuild(
                    f.params.clone(),
                    add_impl_bounds(&f.bounds),
                    f.return_type.clone(),
                ),
                _ => *body.clone(),
            };
            Type::Forall {
                vars: impl_variables
                    .into_iter()
                    .chain(variables.clone())
                    .collect(),
                body: Box::new(new_body),
            }
        }
        Type::Function(f) => Type::Forall {
            vars: impl_variables,
            body: Box::new(f.rebuild(
                f.params.clone(),
                add_impl_bounds(&f.bounds),
                f.return_type.clone(),
            )),
        },
        _ => Type::Forall {
            vars: impl_variables,
            body: Box::new(fn_ty.clone()),
        },
    }
}
