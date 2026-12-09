use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::iter;
use syntax::package_id::PRELUDE_PACKAGE_ID;
use syntax::types::{
    Bound, ErrorReported, FunctionParameter, SimpleKind, Symbol, Type, TypeKind, TypeVarId,
};

fn hash(ty: &Type) -> u64 {
    let mut state = DefaultHasher::new();
    ty.hash(&mut state);
    state.finish()
}

#[test]
fn error_type_equals_itself() {
    let nominal_over_error = || -> Type {
        TypeKind::Nominal {
            id: Symbol::from_parts(PRELUDE_PACKAGE_ID, "Option"),
            params: vec![Type::error(ErrorReported::unchecked())].into(),
            writable: false,
        }
        .into()
    };

    assert_eq!(
        TypeKind::Error(ErrorReported::unchecked()),
        TypeKind::Error(ErrorReported::unchecked())
    );
    assert_eq!(nominal_over_error(), nominal_over_error());
}

#[test]
fn function_equality_ignores_param_names() {
    let named = Type::function(
        vec![FunctionParameter::named(Type::int(), Some("width".into()))],
        vec![],
        Box::new(Type::bool()),
    );
    let differently_named = Type::function(
        vec![FunctionParameter::named(Type::int(), Some("height".into()))],
        vec![],
        Box::new(Type::bool()),
    );
    let unnamed = Type::function(
        vec![FunctionParameter::new(Type::int())],
        vec![],
        Box::new(Type::bool()),
    );

    assert_eq!(named, differently_named);
    assert_eq!(named, unnamed);
}

#[test]
fn equal_function_types_have_equal_hashes() {
    let named = Type::function(
        vec![FunctionParameter::named(Type::int(), Some("width".into()))],
        vec![],
        Box::new(Type::bool()),
    );
    let unnamed = Type::function(
        vec![FunctionParameter::new(Type::int())],
        vec![],
        Box::new(Type::bool()),
    );

    assert_eq!(hash(&named), hash(&unnamed));
}

#[test]
fn equal_type_variables_have_equal_hashes() {
    let named: Type = TypeKind::Var {
        id: TypeVarId::new(1),
        hint: Some("value".into()),
    }
    .into();
    let unnamed: Type = TypeKind::Var {
        id: TypeVarId::new(1),
        hint: None,
    }
    .into();

    assert_eq!(hash(&named), hash(&unnamed));
}

#[test]
fn signature_queries_ignore_function_bound_types() {
    let variable: Type = TypeKind::Var {
        id: TypeVarId::new(1),
        hint: Some("value".into()),
    }
    .into();
    let signature = Type::function(
        vec![FunctionParameter::new(Type::int())],
        vec![Bound {
            param_name: "T".into(),
            generic: variable.clone(),
            ty: TypeKind::Tuple(vec![
                variable.clone(),
                Type::error(ErrorReported::unchecked()),
            ])
            .into(),
        }],
        Box::new(Type::bool()),
    );
    let mut variables = Vec::new();
    signature.collect_unbound_variables(&mut variables);

    assert!(!signature.contains_error());
    assert!(!signature.has_unbound_variables());
    assert!(!signature.contains_type(&variable));
    assert!(!signature.contains_type(&Type::error(ErrorReported::unchecked())));
    assert!(variables.is_empty());
}

#[test]
fn signature_queries_find_errors_in_nested_return_types() {
    let signature = Type::function(
        vec![FunctionParameter::new(Type::int())],
        vec![],
        Box::new(
            TypeKind::Array {
                length: 1,
                element: Box::new(Type::error(ErrorReported::unchecked())),
            }
            .into(),
        ),
    );

    assert!(signature.contains_error());
    assert!(signature.contains_type(&Type::error(ErrorReported::unchecked())));
}

fn alpha_index(index: usize) -> String {
    let count = u32::try_from(index).expect("a small index") + 1;
    let function = Type::function(
        (0..count)
            .map(unhinted_var)
            .map(FunctionParameter::new)
            .collect(),
        vec![],
        Box::new(Type::unit()),
    );
    let (resolved, _) = Type::remove_vars(&[&function]);
    let TypeKind::Function(function) = resolved[0].kind() else {
        panic!("expected function type");
    };
    match function.params[index].ty.kind() {
        TypeKind::Parameter(name) => name.to_string(),
        other => panic!("expected parameter, got {other:?}"),
    }
}

#[test]
fn alpha_index_single() {
    assert_eq!(alpha_index(0), "A");
    assert_eq!(alpha_index(5), "F");
    assert_eq!(alpha_index(25), "Z");
}

#[test]
fn alpha_index_double() {
    assert_eq!(alpha_index(26), "AA");
    assert_eq!(alpha_index(27), "AB");
    assert_eq!(alpha_index(51), "AZ");
    assert_eq!(alpha_index(52), "BA");
    assert_eq!(alpha_index(701), "ZZ");
}

#[test]
fn alpha_index_triple() {
    assert_eq!(alpha_index(702), "AAA");
}

fn unhinted_var(id: u32) -> Type {
    TypeKind::Var {
        id: TypeVarId::new(id),
        hint: None,
    }
    .into()
}

#[test]
fn remove_vars_handles_more_than_six_unhinted_vars() {
    let func = Type::function(
        (0..6)
            .map(unhinted_var)
            .map(FunctionParameter::new)
            .collect(),
        vec![],
        Box::new(unhinted_var(6)),
    );

    let (resolved, generics) = Type::remove_vars(&[&func]);

    assert_eq!(generics.len(), 7);
    let TypeKind::Function(f) = resolved[0].kind() else {
        panic!("expected function type");
    };
    let names: Vec<_> = f
        .params
        .iter()
        .map(|param| &param.ty)
        .chain(iter::once(f.return_type.as_ref()))
        .map(|p| match p.kind() {
            TypeKind::Parameter(name) => name.to_string(),
            other => panic!("expected parameter, got {:?}", other),
        })
        .collect();
    assert_eq!(names, vec!["A", "B", "C", "D", "E", "F", "G"]);
}

#[test]
fn remove_vars_handles_dozens_of_unhinted_vars() {
    let params: Vec<Type> = (0..30).map(unhinted_var).collect();
    let func = Type::function(
        params.iter().cloned().map(FunctionParameter::new).collect(),
        vec![],
        Box::new(Type::simple(SimpleKind::Unit)),
    );
    let (_, generics) = Type::remove_vars(&[&func]);
    assert_eq!(generics.len(), 30);
}
