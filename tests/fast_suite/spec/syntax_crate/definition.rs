use rustc_hash::FxHashMap;
use syntax::EcoString;
use syntax::ast::{Generic, Span, StructFields};
use syntax::program::{
    Attributes, Definition, DefinitionBody, Interface, Method, MethodOrigin, Methods,
    TypeAttribute, Visibility, interface_declares_any_method, method_for_type, methods_for_type,
    type_has_any_method,
};
use syntax::types::{FunctionParameter, Symbol, Type, TypeKind, TypeList, TypeScheme};

#[test]
fn attributes_track_independent_flags() {
    let mut attributes = Attributes::default();

    attributes.insert(TypeAttribute::Display);
    attributes.insert(TypeAttribute::Serialized);

    assert_eq!(
        [
            attributes.contains(&TypeAttribute::Display),
            attributes.contains(&TypeAttribute::Serialized),
            attributes.contains(&TypeAttribute::HiddenFields),
        ],
        [true, true, false]
    );
}

#[test]
fn inserting_an_existing_attribute_reports_it_present() {
    let mut attributes = Attributes::default();

    assert!(attributes.insert(TypeAttribute::Display));
    assert!(!attributes.insert(TypeAttribute::Display));
}

fn generic(name: &str) -> Generic {
    Generic::new(name, vec![], Span::dummy())
}

fn receiver(params: Vec<Type>) -> Type {
    TypeKind::Nominal {
        id: Symbol::from_raw("m.Box"),
        params: params.into(),
        writable: false,
    }
    .into()
}

fn method(vars: &[&str], receiver: Type) -> TypeScheme {
    TypeScheme {
        vars: vars.iter().map(|name| EcoString::from(*name)).collect(),
        body: Type::function(
            vec![FunctionParameter::new(receiver)],
            Default::default(),
            Box::new(Type::unit()),
        ),
    }
}

fn definition(method_ty: TypeScheme) -> Definition {
    Definition {
        visibility: Visibility::Public,
        ty: TypeScheme {
            vars: vec!["T".into()],
            body: receiver(vec![Type::parameter("T".into())]),
        },
        name_span: None,
        doc: None,
        body: DefinitionBody::Struct {
            generics: vec![generic("T")],
            fields: StructFields::Record(vec![]),
            methods: Methods::from_iter([(
                "map".into(),
                Method {
                    source_name: "map".into(),
                    ty: method_ty,
                    visibility: Visibility::Public,
                    origin: MethodOrigin::Declared,
                    name_span: None,
                    doc: None,
                    allowed_lints: vec![],
                    go_hints: vec![],
                    superseded_by: None,
                },
            )]),
            attributes: Attributes::default(),
        },
    }
}

#[test]
fn full_generic_receiver_is_a_selector_method() {
    let definition = definition(method(&["T"], receiver(vec![Type::parameter("T".into())])));

    assert!(!definition.is_ufcs_method("m.Box", "map"));
}

#[test]
fn extra_method_generic_requires_ufcs() {
    let definition = definition(method(
        &["T", "U"],
        receiver(vec![Type::parameter("T".into())]),
    ));

    assert!(definition.is_ufcs_method("m.Box", "map"));
}

#[test]
fn specialized_receiver_requires_ufcs() {
    let definition = definition(method(&["T"], receiver(vec![Type::int()])));

    assert!(definition.is_ufcs_method("m.Box", "map"));
}

#[test]
fn go_type_method_never_requires_ufcs() {
    let definition = definition(method(
        &["T", "U"],
        receiver(vec![Type::parameter("T".into())]),
    ));

    assert!(!definition.is_ufcs_method("go:example.com/m.Box", "map"));
}

fn nominal(id: &str) -> Type {
    TypeKind::Nominal {
        id: Symbol::from_raw(id),
        params: TypeList::new(),
        writable: false,
    }
    .into()
}

fn named_method(name: &str, return_type: Type) -> (EcoString, Method) {
    let ty = Type::function(
        vec![FunctionParameter::new(nominal("m.Receiver"))],
        Default::default(),
        Box::new(return_type),
    );
    (
        name.into(),
        Method {
            source_name: name.into(),
            ty: TypeScheme::mono(ty),
            visibility: Visibility::Public,
            origin: MethodOrigin::Declared,
            name_span: None,
            doc: None,
            allowed_lints: vec![],
            go_hints: vec![],
            superseded_by: None,
        },
    )
}

fn interface_definition(id: &str, parents: Vec<Type>, methods: Methods) -> Definition {
    Definition {
        visibility: Visibility::Public,
        ty: TypeScheme::mono(nominal(id)),
        name_span: None,
        doc: None,
        body: DefinitionBody::Interface {
            definition: Interface {
                generics: vec![],
                parents,
                methods,
                attributes: Attributes::default(),
            },
        },
    }
}

fn table(entries: Vec<(&str, Definition)>) -> FxHashMap<String, Definition> {
    entries
        .into_iter()
        .map(|(id, definition)| (id.to_string(), definition))
        .collect()
}

fn assert_narrow_matches_broad(
    table: &FxHashMap<String, Definition>,
    trait_bounds: &FxHashMap<Symbol, Vec<Type>>,
    ty: &Type,
    name: &str,
) {
    let lookup = |id: &str| table.get(id);
    let broad = methods_for_type(ty, trait_bounds, lookup)
        .get(name)
        .cloned();
    let narrow = method_for_type(ty, trait_bounds, lookup, name);

    assert_eq!(narrow, broad);
}

#[test]
fn a_parent_interface_method_shadows_the_child_declaration() {
    let table = table(vec![
        (
            "m.Child",
            interface_definition(
                "m.Child",
                vec![nominal("m.Parent")],
                Methods::from_iter([named_method("run", Type::int())]),
            ),
        ),
        (
            "m.Parent",
            interface_definition(
                "m.Parent",
                vec![],
                Methods::from_iter([named_method("run", Type::string())]),
            ),
        ),
    ]);

    assert_narrow_matches_broad(&table, &FxHashMap::default(), &nominal("m.Child"), "run");
}

#[test]
fn the_last_bound_that_declares_a_method_wins() {
    let table = table(vec![
        (
            "m.First",
            interface_definition(
                "m.First",
                vec![],
                Methods::from_iter([named_method("run", Type::int())]),
            ),
        ),
        (
            "m.Second",
            interface_definition(
                "m.Second",
                vec![],
                Methods::from_iter([named_method("run", Type::string())]),
            ),
        ),
    ]);
    let trait_bounds = FxHashMap::from_iter([(
        Symbol::from_raw("m.T"),
        vec![nominal("m.First"), nominal("m.Second")],
    )]);

    assert_narrow_matches_broad(&table, &trait_bounds, &nominal("m.T"), "run");
}

fn generic_interface_definition(id: &str, methods: Methods) -> Definition {
    Definition {
        visibility: Visibility::Public,
        ty: TypeScheme::mono(nominal(id)),
        name_span: None,
        doc: None,
        body: DefinitionBody::Interface {
            definition: Interface {
                generics: vec![generic("T")],
                parents: vec![],
                methods,
                attributes: Attributes::default(),
            },
        },
    }
}

fn instantiated(id: &str, argument: Type) -> Type {
    TypeKind::Nominal {
        id: Symbol::from_raw(id),
        params: vec![argument].into(),
        writable: false,
    }
    .into()
}

#[test]
fn bounds_that_share_a_nominal_key_agree_with_the_whole_method_set() {
    let table = table(vec![(
        "m.Boxed",
        generic_interface_definition(
            "m.Boxed",
            Methods::from_iter([named_method("run", Type::parameter("T".into()))]),
        ),
    )]);
    let trait_bounds = FxHashMap::from_iter([(
        Symbol::from_raw("m.T"),
        vec![
            instantiated("m.Boxed", Type::int()),
            instantiated("m.Boxed", Type::string()),
        ],
    )]);

    assert_narrow_matches_broad(&table, &trait_bounds, &nominal("m.T"), "run");
}

#[test]
fn a_self_referential_bound_terminates() {
    let table = table(vec![]);
    let trait_bounds = FxHashMap::from_iter([(Symbol::from_raw("m.T"), vec![nominal("m.T")])]);

    assert_narrow_matches_broad(&table, &trait_bounds, &nominal("m.T"), "run");
}

#[test]
fn an_interface_declares_a_method_through_its_parent() {
    let table = table(vec![
        (
            "m.Child",
            interface_definition("m.Child", vec![nominal("m.Parent")], Methods::default()),
        ),
        (
            "m.Parent",
            interface_definition(
                "m.Parent",
                vec![],
                Methods::from_iter([named_method("run", Type::int())]),
            ),
        ),
    ]);
    let lookup = |id: &str| table.get(id);

    assert!(interface_declares_any_method(&nominal("m.Child"), lookup));
    assert!(type_has_any_method(&nominal("m.Child"), lookup));
}

#[test]
fn an_interface_without_any_declared_method_is_reported_empty() {
    let table = table(vec![
        (
            "m.Child",
            interface_definition("m.Child", vec![nominal("m.Parent")], Methods::default()),
        ),
        (
            "m.Parent",
            interface_definition("m.Parent", vec![], Methods::default()),
        ),
    ]);
    let lookup = |id: &str| table.get(id);

    assert!(!interface_declares_any_method(&nominal("m.Child"), lookup));
    assert!(!type_has_any_method(&nominal("m.Child"), lookup));
}
