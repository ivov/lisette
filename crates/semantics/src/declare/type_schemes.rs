use crate::declare::*;
use syntax::program::{Method, MethodOrigin};
use syntax::types::TypeKind;

pub(super) fn enum_variant_constructor_type(
    enum_variant: &EnumVariant,
    enum_ty: &TypeScheme,
    generics: &[Generic],
    enum_grants_write: bool,
) -> TypeScheme {
    if enum_variant.fields.is_empty() {
        if enum_grants_write {
            return TypeScheme {
                vars: enum_ty.vars.clone(),
                body: enum_ty.body.clone().make_writable(),
            };
        }
        return enum_ty.clone();
    }

    let fn_ty = Type::function(
        enum_variant
            .fields
            .iter()
            .map(|field| FunctionParameter::new(field.ty.clone()))
            .collect(),
        Default::default(),
        enum_ty.body.clone().into(),
    );

    scheme_over_generics(generics, fn_ty)
}

pub(crate) fn scheme_over_generics(generics: &[Generic], body: Type) -> TypeScheme {
    TypeScheme {
        vars: generics.iter().map(|g| g.name.clone()).collect(),
        body,
    }
}

pub(super) fn insert_synthesized_method(
    store: &mut Store,
    package_id: &str,
    qualified: &Symbol,
    name: &str,
    method_type: impl FnOnce(Type, &[Generic]) -> TypeScheme,
) {
    let Some(scheme) = store.get_type(qualified.as_str()) else {
        return;
    };
    let receiver_ty = scheme.body.clone();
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
    fn_ty: TypeScheme,
    generics: &[Generic],
    impl_bounds: &[Bound],
) -> TypeScheme {
    if generics.is_empty() {
        return fn_ty;
    }

    let TypeScheme { vars, body } = fn_ty;
    let body = match body.kind() {
        TypeKind::Function(f) => f.rebuild(
            f.params.clone(),
            impl_bounds
                .iter()
                .cloned()
                .chain(f.bounds.iter().cloned())
                .collect(),
            f.return_type.clone(),
        ),
        _ => body,
    };

    TypeScheme {
        vars: generics
            .iter()
            .map(|g| g.name.clone())
            .chain(vars)
            .collect(),
        body,
    }
}
