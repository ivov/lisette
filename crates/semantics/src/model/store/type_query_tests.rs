use super::*;
use syntax::ast::{
    Annotation, Generic, Span, StructFieldDefinition, StructFieldKind, StructFields,
};
use syntax::program::{AliasKind, Attributes, ConstantValue, TypeAttribute, ValueKind, Visibility};
use syntax::types::{CompoundKind, Symbol, TypeList};

fn nominal_int(id: &str) -> Type {
    Type::Nominal {
        id: Symbol::from_raw(id),
        params: TypeList::new(),
        writable: false,
    }
}

#[test]
fn test_classification_is_derived_from_the_stored_file() {
    let mut store = Store::new();
    store.add_package("m");
    store.store_file(File::new_cached("m", "sample.test.lis", "", "", 42));

    assert!(store.is_test_file(42));

    store.store_file(File::new_cached("m", "sample.lis", "", "", 42));

    assert!(!store.is_test_file(42));
}

fn struct_definition(ty: Type, closed_domain: bool) -> Definition {
    let mut attributes = Attributes::default();
    if closed_domain {
        attributes.insert(TypeAttribute::ClosedDomain);
    }
    Definition {
        visibility: Visibility::Public,
        ty,
        name_span: None,
        doc: None,
        body: DefinitionBody::Struct {
            generics: vec![],
            fields: StructFields::Tuple(vec![StructFieldDefinition {
                doc: None,
                name: "0".into(),
                name_span: Span::dummy(),
                annotation: Annotation::Unknown,
                visibility: Visibility::Private,
                ty: Type::Simple(SimpleKind::Int),
                kind: StructFieldKind::Named { attributes: vec![] },
            }]),
            methods: Default::default(),
            attributes,
        },
    }
}

#[test]
fn tuple_struct_constructor_is_derived_from_fields_and_type() {
    let definition = struct_definition(nominal_int("m.Point"), false);

    let constructor = definition
        .constructor_type()
        .expect("tuple structs have constructors");
    let function = constructor
        .as_function_type()
        .expect("constructor should be callable");

    assert_eq!(function.params.len(), 1);
    assert_eq!(function.params[0].ty, Type::Simple(SimpleKind::Int));
    assert_eq!(function.return_type.as_ref(), &definition.ty);
}

fn int_const(ty: Type, value: u64) -> Definition {
    Definition {
        visibility: Visibility::Public,
        ty,
        name_span: None,
        doc: None,
        body: DefinitionBody::Value {
            kind: ValueKind::Constant(ConstantValue::Integer { value, text: None }),
            allowed_lints: vec![],
            go_hints: vec![],
            go_name: None,
            go_type_param_recipe: None,
            go_type_terms: Vec::new(),
            superseded_by: None,
            impl_receiver: None,
        },
    }
}

fn insert(store: &mut Store, package: &str, name: &str, definition: Definition) {
    store.add_package(package);
    store
        .edit_package(package)
        .unwrap()
        .definitions
        .insert(Symbol::from_raw(name), definition);
}

#[test]
fn tagged_type_with_members_is_derived_and_sorted() {
    let mut store = Store::new();
    let ty = nominal_int("m.Weekday");
    insert(
        &mut store,
        "m",
        "m.Weekday",
        struct_definition(ty.clone(), true),
    );
    insert(&mut store, "m", "m.Saturday", int_const(ty.clone(), 6));
    insert(&mut store, "m", "m.Sunday", int_const(ty.clone(), 0));

    let domain = store
        .closed_domain("m.Weekday")
        .expect("tagged type with members should have a derived domain");
    assert_eq!(domain.base(), SimpleKind::Int);
    assert_eq!(domain.type_display(), "Weekday");
    let names: Vec<&str> = domain
        .members()
        .iter()
        .map(ClosedMember::display_name)
        .collect();
    assert_eq!(names, vec!["Sunday", "Saturday"]);
}

#[test]
fn untagged_type_is_absent() {
    let mut store = Store::new();
    let ty = nominal_int("m.Plain");
    insert(
        &mut store,
        "m",
        "m.Plain",
        struct_definition(ty.clone(), false),
    );
    insert(&mut store, "m", "m.One", int_const(ty, 1));

    assert!(store.closed_domain("m.Plain").is_none());
}

#[test]
fn tagged_type_without_members_records_no_domain() {
    let mut store = Store::new();
    insert(
        &mut store,
        "m",
        "m.Empty",
        struct_definition(nominal_int("m.Empty"), true),
    );

    assert!(store.closed_domain("m.Empty").is_none());
}

#[test]
fn const_in_other_package_does_not_widen_domain() {
    let mut store = Store::new();
    let ty = nominal_int("lib.Weekday");
    insert(
        &mut store,
        "lib",
        "lib.Weekday",
        struct_definition(ty.clone(), true),
    );
    insert(&mut store, "lib", "lib.Sunday", int_const(ty.clone(), 0));
    insert(&mut store, "user", "user.Bad", int_const(ty, 99));

    let domain = store.closed_domain("lib.Weekday").unwrap();
    let names: Vec<&str> = domain
        .members()
        .iter()
        .map(ClosedMember::display_name)
        .collect();
    assert_eq!(names, vec!["Sunday"]);
}

#[test]
fn generic_alias_target_is_instantiated_from_its_definition() {
    let mut store = Store::new();
    let generic = Generic::new("T", Vec::new(), Span::dummy());
    let alias_ref = Type::Nominal {
        id: Symbol::from_raw("m.Items"),
        params: vec![Type::Parameter("T".into())].into(),
        writable: false,
    };
    insert(
        &mut store,
        "m",
        "m.Items",
        Definition {
            visibility: Visibility::Public,
            ty: Type::Forall {
                vars: vec!["T".into()],
                body: Box::new(alias_ref),
            },
            name_span: None,
            doc: None,
            body: DefinitionBody::TypeAlias {
                generics: vec![generic],
                alias: AliasKind::Transparent {
                    annotation: Annotation::Unknown,
                    target: Type::Compound {
                        kind: CompoundKind::Slice,
                        args: vec![Type::Parameter("T".into())].into(),
                        writable: false,
                    },
                },
                methods: Default::default(),
                attributes: Default::default(),
            },
        },
    );

    let occurrence = Type::Nominal {
        id: Symbol::from_raw("m.Items"),
        params: vec![Type::int()].into(),
        writable: false,
    };
    let expected = Type::Compound {
        kind: CompoundKind::Slice,
        args: vec![Type::int()].into(),
        writable: false,
    };

    assert_eq!(store.underlying_type(&occurrence), Some(expected.clone()));
    assert_eq!(store.unaliased(&occurrence).into_type(), expected);
}

#[test]
fn alias_peeling_transfers_the_occurrence_qualifier() {
    let mut store = Store::new();
    insert(
        &mut store,
        "m",
        "m.Bytes",
        Definition {
            visibility: Visibility::Public,
            ty: Type::Nominal {
                id: Symbol::from_raw("m.Bytes"),
                params: TypeList::new(),
                writable: false,
            },
            name_span: None,
            doc: None,
            body: DefinitionBody::TypeAlias {
                generics: vec![],
                alias: AliasKind::Transparent {
                    annotation: Annotation::Unknown,
                    target: Type::compound(CompoundKind::Slice, vec![Type::int()]),
                },
                methods: Default::default(),
                attributes: Default::default(),
            },
        },
    );

    let writable_occurrence = Type::Nominal {
        id: Symbol::from_raw("m.Bytes"),
        params: TypeList::new(),
        writable: true,
    };
    let expected = Type::qualified_compound(CompoundKind::Slice, vec![Type::int()], true);
    assert_eq!(store.unaliased(&writable_occurrence).into_type(), expected);
    assert_eq!(store.underlying_type(&writable_occurrence), Some(expected));

    let plain_occurrence = Type::Nominal {
        id: Symbol::from_raw("m.Bytes"),
        params: TypeList::new(),
        writable: false,
    };
    assert!(!store.unaliased(&plain_occurrence).into_type().is_writable());
}

#[test]
fn newtype_underlying_applies_the_projection_meet() {
    fn newtype_wrapping(name: &str, field_ty: Type) -> Definition {
        Definition {
            visibility: Visibility::Public,
            ty: nominal_int(name),
            name_span: None,
            doc: None,
            body: DefinitionBody::Struct {
                generics: vec![],
                fields: StructFields::Tuple(vec![StructFieldDefinition {
                    doc: None,
                    name: "0".into(),
                    name_span: Span::dummy(),
                    annotation: Annotation::Unknown,
                    visibility: Visibility::Private,
                    ty: field_ty,
                    kind: StructFieldKind::Named { attributes: vec![] },
                }]),
                methods: Default::default(),
                attributes: Default::default(),
            },
        }
    }

    let writable_slice = Type::qualified_compound(CompoundKind::Slice, vec![Type::int()], true);
    let plain_slice = Type::compound(CompoundKind::Slice, vec![Type::int()]);

    let mut store = Store::new();
    insert(
        &mut store,
        "m",
        "m.Writable",
        newtype_wrapping("m.Writable", writable_slice.clone()),
    );
    insert(
        &mut store,
        "m",
        "m.Plain",
        newtype_wrapping("m.Plain", plain_slice.clone()),
    );

    let occurrence = |id: &str, writable: bool| Type::Nominal {
        id: Symbol::from_raw(id),
        params: TypeList::new(),
        writable,
    };

    assert_eq!(
        store.peel_underlying(&occurrence("m.Writable", true)),
        writable_slice,
    );
    assert_eq!(
        store.peel_underlying(&occurrence("m.Writable", false)),
        plain_slice,
    );
    assert_eq!(
        store.peel_underlying(&occurrence("m.Plain", true)),
        plain_slice,
    );
}

fn transparent_alias(name: &str, target: Type) -> Definition {
    Definition {
        visibility: Visibility::Public,
        ty: nominal_int(name),
        name_span: None,
        doc: None,
        body: DefinitionBody::TypeAlias {
            generics: vec![],
            alias: AliasKind::Transparent {
                annotation: Annotation::Unknown,
                target,
            },
            methods: Default::default(),
            attributes: Default::default(),
        },
    }
}

#[test]
fn newtype_underlying_demotes_permission_hidden_by_an_alias() {
    let writable_slice = Type::qualified_compound(CompoundKind::Slice, vec![Type::int()], true);
    let plain_slice = Type::compound(CompoundKind::Slice, vec![Type::int()]);

    let mut store = Store::new();
    insert(
        &mut store,
        "m",
        "m.Items",
        transparent_alias("m.Items", writable_slice.clone()),
    );
    insert(
        &mut store,
        "m",
        "m.Wrapper",
        Definition {
            visibility: Visibility::Public,
            ty: nominal_int("m.Wrapper"),
            name_span: None,
            doc: None,
            body: DefinitionBody::Struct {
                generics: vec![],
                fields: StructFields::Tuple(vec![StructFieldDefinition {
                    doc: None,
                    name: "0".into(),
                    name_span: Span::dummy(),
                    annotation: Annotation::Unknown,
                    visibility: Visibility::Private,
                    ty: nominal_int("m.Items"),
                    kind: StructFieldKind::Named { attributes: vec![] },
                }]),
                methods: Default::default(),
                attributes: Default::default(),
            },
        },
    );

    let occurrence = |writable: bool| Type::Nominal {
        id: Symbol::from_raw("m.Wrapper"),
        params: TypeList::new(),
        writable,
    };

    assert_eq!(store.peel_underlying(&occurrence(false)), plain_slice);
    assert_eq!(store.peel_underlying(&occurrence(true)), writable_slice);
}

#[test]
fn binding_demotion_stays_shallow_behind_an_alias() {
    let writable_slice = Type::qualified_compound(CompoundKind::Slice, vec![Type::int()], true);
    let plain_slice = Type::compound(CompoundKind::Slice, vec![Type::int()]);

    let mut store = Store::new();
    insert(
        &mut store,
        "m",
        "m.Pair",
        transparent_alias(
            "m.Pair",
            Type::Tuple(vec![writable_slice.clone(), Type::int()]),
        ),
    );
    insert(
        &mut store,
        "m",
        "m.Rows",
        transparent_alias("m.Rows", writable_slice),
    );

    assert_eq!(
        store.demoted_at_binding(&nominal_int("m.Pair")),
        nominal_int("m.Pair"),
    );
    assert_eq!(
        store.demoted_at_binding(&nominal_int("m.Rows")),
        plain_slice,
    );
}

#[test]
fn generic_alias_peeling_keeps_writable_type_arguments() {
    let mut store = Store::new();
    let generic = Generic::new("T", Vec::new(), Span::dummy());
    let alias_ref = Type::Nominal {
        id: Symbol::from_raw("m.Rows"),
        params: vec![Type::Parameter("T".into())].into(),
        writable: false,
    };
    insert(
        &mut store,
        "m",
        "m.Rows",
        Definition {
            visibility: Visibility::Public,
            ty: Type::Forall {
                vars: vec!["T".into()],
                body: Box::new(alias_ref),
            },
            name_span: None,
            doc: None,
            body: DefinitionBody::TypeAlias {
                generics: vec![generic],
                alias: AliasKind::Transparent {
                    annotation: Annotation::Unknown,
                    target: Type::compound(CompoundKind::Slice, vec![Type::Parameter("T".into())]),
                },
                methods: Default::default(),
                attributes: Default::default(),
            },
        },
    );

    let writable_argument = Type::qualified_compound(CompoundKind::Slice, vec![Type::int()], true);
    let occurrence = Type::Nominal {
        id: Symbol::from_raw("m.Rows"),
        params: vec![writable_argument.clone()].into(),
        writable: true,
    };
    let expected = Type::qualified_compound(CompoundKind::Slice, vec![writable_argument], true);
    assert_eq!(store.unaliased(&occurrence).into_type(), expected);
}

#[test]
fn newtype_representation_comes_from_its_definition() {
    let mut store = Store::new();
    let occurrence = nominal_int("m.Count");
    insert(
        &mut store,
        "m",
        "m.Count",
        struct_definition(occurrence.clone(), false),
    );

    assert_eq!(store.peel_underlying(&occurrence), Type::int());
}

#[test]
fn peeling_references_and_aliases_terminates_on_recursive_aliases() {
    fn recursive_alias(name: &str, target: &str) -> Definition {
        Definition {
            visibility: Visibility::Public,
            ty: nominal_int(name),
            name_span: None,
            doc: None,
            body: DefinitionBody::TypeAlias {
                generics: vec![],
                alias: AliasKind::Transparent {
                    annotation: Annotation::Unknown,
                    target: Type::Compound {
                        kind: CompoundKind::Ref,
                        args: vec![nominal_int(target)].into(),
                        writable: false,
                    },
                },
                methods: Default::default(),
                attributes: Default::default(),
            },
        }
    }

    let mut store = Store::new();
    insert(&mut store, "m", "m.A", recursive_alias("m.A", "m.B"));
    insert(&mut store, "m", "m.B", recursive_alias("m.B", "m.A"));

    let (peeled, behind_ref) = store.peel_refs_and_aliases(&nominal_int("m.A"));

    assert!(behind_ref);
    assert_eq!(peeled, nominal_int("m.B"));
}
#[test]
fn annotation_normalization_reaches_array_elements() {
    let mut store = Store::new();
    let nominal = nominal_int("m.Count");
    insert(
        &mut store,
        "m",
        "m.Count",
        struct_definition(nominal.clone(), false),
    );
    let input = Type::Array {
        length: 2,
        element: Box::new(nominal.clone().make_writable()),
    };
    let expected = Type::Array {
        length: 2,
        element: Box::new(nominal),
    };
    assert_eq!(
        store.normalized_annotation_type(&input, &mut FxHashMap::default()),
        expected
    );
}
