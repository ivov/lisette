use super::*;
use syntax::ast::{Annotation, Span, StructFieldDefinition, StructFieldKind, StructFields};
use syntax::program::Visibility as ProgVis;
use syntax::program::{Attributes, Definition, DefinitionBody, Interface, MethodOrigin};
use syntax::types::{FunctionParameter, TypeList};

const PACKAGE: &str = "m";

fn nominal(name: &str) -> Type {
    Type::Nominal {
        id: Symbol::from_parts(PACKAGE, name),
        params: TypeList::new(),
        writable: false,
    }
}

fn value_method(owner: &str) -> Type {
    Type::function(
        vec![FunctionParameter::new(nominal(owner))],
        vec![],
        Box::new(Type::string()),
    )
}

fn pointer_method(owner: &str) -> Type {
    Type::function(
        vec![FunctionParameter::new(ref_of(&nominal(owner)))],
        vec![],
        Box::new(Type::string()),
    )
}

fn interface_method() -> Type {
    Type::function(vec![], vec![], Box::new(Type::string()))
}

fn field(name: &str, ty: Type, embedded: bool) -> StructFieldDefinition {
    StructFieldDefinition {
        doc: None,
        name: name.into(),
        name_span: Span::dummy(),
        annotation: Annotation::Unknown,
        visibility: Visibility::Public,
        ty,
        kind: if embedded {
            StructFieldKind::Embedded
        } else {
            StructFieldKind::Named { attributes: vec![] }
        },
    }
}

struct Builder {
    store: Store,
}

impl Builder {
    fn new() -> Self {
        let mut store = Store::new();
        store.add_package(PACKAGE);
        Builder { store }
    }

    fn insert(&mut self, name: &str, body: DefinitionBody) -> &mut Self {
        let def = Definition {
            visibility: ProgVis::Public,
            ty: nominal(name),
            name_span: None,
            doc: None,
            body,
        };
        self.store
            .edit_package(PACKAGE)
            .unwrap()
            .definitions
            .insert(Symbol::from_parts(PACKAGE, name), def);
        self
    }

    fn struct_(
        &mut self,
        name: &str,
        fields: Vec<StructFieldDefinition>,
        methods: Vec<(&str, Type)>,
    ) -> &mut Self {
        let mut method_map = Methods::default();
        for (n, t) in methods {
            method_map.insert(
                n.into(),
                Method {
                    source_name: n.into(),
                    ty: t,
                    visibility: ProgVis::Public,
                    origin: MethodOrigin::Declared,
                    name_span: None,
                    doc: None,
                    allowed_lints: vec![],
                    go_hints: vec![],
                    superseded_by: None,
                },
            );
        }
        self.insert(
            name,
            DefinitionBody::Struct {
                generics: vec![],
                fields: StructFields::Record(fields),
                methods: method_map,
                attributes: Attributes::default(),
            },
        )
    }

    fn generic_struct(
        &mut self,
        name: &str,
        generics: Vec<&str>,
        fields: Vec<StructFieldDefinition>,
        methods: Vec<(&str, Type)>,
    ) -> &mut Self {
        let mut method_map = Methods::default();
        for (n, t) in methods {
            method_map.insert(
                n.into(),
                Method {
                    source_name: n.into(),
                    ty: t,
                    visibility: ProgVis::Public,
                    origin: MethodOrigin::Declared,
                    name_span: None,
                    doc: None,
                    allowed_lints: vec![],
                    go_hints: vec![],
                    superseded_by: None,
                },
            );
        }
        self.insert(
            name,
            DefinitionBody::Struct {
                generics: generics
                    .into_iter()
                    .map(|g| Generic::new(g, vec![], Span::dummy()))
                    .collect(),
                fields: StructFields::Record(fields),
                methods: method_map,
                attributes: Attributes::default(),
            },
        )
    }

    fn interface(&mut self, name: &str, methods: Vec<&str>, parents: Vec<&str>) -> &mut Self {
        let mut method_map = Methods::default();
        for n in methods {
            method_map.insert(
                n.into(),
                Method {
                    source_name: n.into(),
                    ty: interface_method(),
                    visibility: ProgVis::Public,
                    origin: MethodOrigin::Declared,
                    name_span: None,
                    doc: None,
                    allowed_lints: vec![],
                    go_hints: vec![],
                    superseded_by: None,
                },
            );
        }
        self.insert(
            name,
            DefinitionBody::Interface {
                definition: Interface {
                    generics: vec![],
                    parents: parents.into_iter().map(nominal).collect(),
                    methods: method_map,
                    attributes: Attributes::default(),
                },
            },
        )
    }
}

fn vembed(target: &str) -> StructFieldDefinition {
    field(target, nominal(target), true)
}

fn pembed(target: &str) -> StructFieldDefinition {
    field(target, ref_of(&nominal(target)), true)
}

fn param(name: &str) -> Type {
    Type::Parameter(name.into())
}

fn generic_nominal(name: &str, args: Vec<Type>) -> Type {
    Type::Nominal {
        id: Symbol::from_parts(PACKAGE, name),
        params: args.into(),
        writable: false,
    }
}

fn generic_value_method(owner: &str, impl_var: &str, ret: Type) -> Type {
    Type::Forall {
        vars: vec![impl_var.into()],
        body: Box::new(Type::function(
            vec![FunctionParameter::new(generic_nominal(
                owner,
                vec![param(impl_var)],
            ))],
            vec![],
            Box::new(ret),
        )),
    }
}

fn found(resolution: Resolution) -> ResolvedMember {
    match resolution {
        Resolution::Found(member) => member,
        other => panic!("expected Found, got {other:?}"),
    }
}

fn is_pointer_receiver(member: &ResolvedMember) -> bool {
    match &member.kind {
        MemberKind::Method(method) => method.ty.get_function_params().unwrap()[0].ty.is_ref(),
        other => panic!("expected a method, got {other:?}"),
    }
}

#[test]
fn direct_method_at_depth_zero() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    let member = found(resolve_selector(&b.store, &nominal("N0"), "m"));
    assert_eq!(member.depth, 0);
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn value_embed_promotes_value_method() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N1"), "m"));
    assert_eq!(member.depth, 1);
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn value_embed_of_pointer_method_is_pointer_only() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("pm", pointer_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N1"), "pm"));
    assert!(is_pointer_receiver(&member));
}

#[test]
fn pointer_embed_puts_pointer_method_in_value_set() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("pm", pointer_method("N0"))]);
    b.struct_("N1", vec![pembed("N0")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N1"), "pm"));
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn pointer_embed_of_value_method_is_value() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![pembed("N0")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N1"), "m"));
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn three_value_edges_keep_pointer_method_pointer_only() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("pm", pointer_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    b.struct_("N2", vec![vembed("N1")], vec![]);
    b.struct_("N3", vec![vembed("N2")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N3"), "pm"));
    assert_eq!(member.depth, 3);
    assert!(is_pointer_receiver(&member));
}

#[test]
fn pointer_edge_mid_three_level_path_puts_pointer_method_in_value_set() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("pm", pointer_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    b.struct_("N2", vec![pembed("N1")], vec![]);
    b.struct_("N3", vec![vembed("N2")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N3"), "pm"));
    assert_eq!(member.depth, 3);
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn value_method_promotes_through_three_value_edges() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    b.struct_("N2", vec![vembed("N1")], vec![]);
    b.struct_("N3", vec![vembed("N2")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N3"), "m"));
    assert_eq!(member.depth, 3);
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn diamond_is_ambiguous() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    b.struct_("N2", vec![vembed("N0")], vec![]);
    b.struct_("N3", vec![vembed("N1"), vembed("N2")], vec![]);
    assert!(matches!(
        resolve_selector(&b.store, &nominal("N3"), "m"),
        Resolution::Ambiguous { .. }
    ));
}

#[test]
fn shallower_path_shadows_deeper_diamond() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    b.struct_("N3", vec![vembed("N0"), vembed("N1")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N3"), "m"));
    assert_eq!(member.depth, 1);
}

#[test]
fn own_member_shadows_promoted() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![("m", value_method("N1"))]);
    let member = found(resolve_selector(&b.store, &nominal("N1"), "m"));
    assert_eq!(member.depth, 0);
    assert_eq!(member.declaring_type.as_str(), "m.N1");
}

#[test]
fn field_promotes() {
    let mut b = Builder::new();
    b.struct_("N0", vec![field("f", Type::int(), false)], vec![]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N1"), "f"));
    assert_eq!(member.depth, 1);
    assert!(matches!(member.kind, MemberKind::Field { .. }));
}

#[test]
fn field_and_method_collide_across_embeds() {
    let mut b = Builder::new();
    b.struct_("A", vec![field("x", Type::int(), false)], vec![]);
    b.struct_("B", vec![], vec![("x", value_method("B"))]);
    b.struct_("N2", vec![vembed("A"), vembed("B")], vec![]);
    assert!(matches!(
        resolve_selector(&b.store, &nominal("N2"), "x"),
        Resolution::Ambiguous { .. }
    ));
}

#[test]
fn pointer_cycle_terminates_and_resolves() {
    let mut b = Builder::new();
    b.struct_("N0", vec![pembed("N1")], vec![("a", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![("bb", value_method("N1"))]);
    assert_eq!(
        found(resolve_selector(&b.store, &nominal("N0"), "a")).depth,
        0
    );
    assert_eq!(
        found(resolve_selector(&b.store, &nominal("N0"), "bb")).depth,
        1
    );
    assert_eq!(
        found(resolve_selector(&b.store, &nominal("N1"), "a")).depth,
        1
    );
    assert!(matches!(
        resolve_selector(&b.store, &nominal("N0"), "absent"),
        Resolution::NotFound
    ));
}

#[test]
fn embedded_interface_promotes_value_callable() {
    let mut b = Builder::new();
    b.interface("I", vec!["speak"], vec![]);
    b.struct_("N2", vec![vembed("I")], vec![]);
    let member = found(resolve_selector(&b.store, &nominal("N2"), "speak"));
    assert_eq!(member.depth, 1);
    assert!(!is_pointer_receiver(&member));
}

#[test]
fn struct_embedding_interface_and_struct_with_same_method_is_ambiguous() {
    let mut b = Builder::new();
    b.interface("I", vec!["speak"], vec![]);
    b.struct_("S", vec![], vec![("speak", value_method("S"))]);
    b.struct_("N2", vec![vembed("I"), vembed("S")], vec![]);
    assert!(matches!(
        resolve_selector(&b.store, &nominal("N2"), "speak"),
        Resolution::Ambiguous { .. }
    ));
    assert!(!promoted_method_set(&b.store, &nominal("N2")).contains_key("speak"));
}

#[test]
fn method_set_includes_promoted_excludes_ambiguous() {
    let mut b = Builder::new();
    b.struct_(
        "N0",
        vec![],
        vec![("m", value_method("N0")), ("pm", pointer_method("N0"))],
    );
    b.struct_("N1", vec![vembed("N0")], vec![("o", value_method("N1"))]);
    let set = promoted_method_set(&b.store, &nominal("N1"));
    assert!(set.contains_key("o"));
    assert!(set.contains_key("m"));
    assert!(set.contains_key("pm"));
    assert!(
        !set.get("m").unwrap().ty.get_function_params().unwrap()[0]
            .ty
            .is_ref()
    );
    assert!(
        set.get("pm").unwrap().ty.get_function_params().unwrap()[0]
            .ty
            .is_ref()
    );
}

#[test]
fn method_set_drops_ambiguous_diamond_member() {
    let mut b = Builder::new();
    b.struct_("N0", vec![], vec![("m", value_method("N0"))]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    b.struct_("N2", vec![vembed("N0")], vec![]);
    b.struct_("N3", vec![vembed("N1"), vembed("N2")], vec![]);
    assert!(!promoted_method_set(&b.store, &nominal("N3")).contains_key("m"));
}

#[test]
fn has_direct_embed_detects_embeds() {
    let mut b = Builder::new();
    b.struct_("N0", vec![field("f", Type::int(), false)], vec![]);
    b.struct_("N1", vec![vembed("N0")], vec![]);
    assert!(!has_direct_embed(&b.store, &nominal("N0")));
    assert!(has_direct_embed(&b.store, &nominal("N1")));
    assert!(has_direct_embed(&b.store, &ref_of(&nominal("N1"))));
}

fn method_return(member: &ResolvedMember) -> Type {
    match &member.kind {
        MemberKind::Method(method) => method.ty.get_function_ret().unwrap().clone(),
        other => panic!("expected a method, got {other:?}"),
    }
}

#[test]
fn generic_embed_promotes_field_at_instantiation() {
    let mut b = Builder::new();
    b.generic_struct(
        "Box",
        vec!["T"],
        vec![field("value", param("T"), false)],
        vec![],
    );
    b.struct_(
        "Outer",
        vec![field(
            "Box",
            generic_nominal("Box", vec![Type::int()]),
            true,
        )],
        vec![],
    );
    let member = found(resolve_selector(&b.store, &nominal("Outer"), "value"));
    match member.kind {
        MemberKind::Field { ty, .. } => assert_eq!(ty, Type::int()),
        other => panic!("expected a field, got {other:?}"),
    }
}

#[test]
fn generic_embed_promotes_method_at_instantiation() {
    let mut b = Builder::new();
    b.generic_struct(
        "Box",
        vec!["T"],
        vec![],
        vec![("get", generic_value_method("Box", "T", param("T")))],
    );
    b.struct_(
        "Outer",
        vec![field(
            "Box",
            generic_nominal("Box", vec![Type::string()]),
            true,
        )],
        vec![],
    );
    let member = found(resolve_selector(&b.store, &nominal("Outer"), "get"));
    assert_eq!(method_return(&member), Type::string());
}

#[test]
fn generic_embedder_flows_its_param_into_the_target() {
    let mut b = Builder::new();
    b.generic_struct(
        "Box",
        vec!["T"],
        vec![],
        vec![("get", generic_value_method("Box", "T", param("T")))],
    );
    b.generic_struct(
        "Outer",
        vec!["U"],
        vec![field("Box", generic_nominal("Box", vec![param("U")]), true)],
        vec![],
    );
    let member = found(resolve_selector(
        &b.store,
        &generic_nominal("Outer", vec![Type::int()]),
        "get",
    ));
    assert_eq!(method_return(&member), Type::int());
}

#[test]
fn renamed_impl_param_is_captured() {
    // struct param is `T`, but the method's impl var is `V` (`impl<V> Box<V>`).
    let mut b = Builder::new();
    b.generic_struct(
        "Box",
        vec!["T"],
        vec![],
        vec![("get", generic_value_method("Box", "V", param("V")))],
    );
    b.struct_(
        "Outer",
        vec![field(
            "Box",
            generic_nominal("Box", vec![Type::int()]),
            true,
        )],
        vec![],
    );
    let member = found(resolve_selector(&b.store, &nominal("Outer"), "get"));
    assert_eq!(method_return(&member), Type::int());
}

#[test]
fn specialized_impl_method_is_skipped() {
    let specialized = Type::Forall {
        vars: vec!["V".into()],
        body: Box::new(Type::function(
            vec![FunctionParameter::new(generic_nominal(
                "Box",
                vec![Type::Compound {
                    kind: CompoundKind::Slice,
                    args: vec![param("V")].into(),
                    writable: false,
                }],
            ))],
            vec![],
            Box::new(param("V")),
        )),
    };
    let mut b = Builder::new();
    b.generic_struct("Box", vec!["T"], vec![], vec![("weird", specialized)]);
    b.struct_(
        "Outer",
        vec![field(
            "Box",
            generic_nominal("Box", vec![Type::int()]),
            true,
        )],
        vec![],
    );
    assert!(matches!(
        resolve_selector(&b.store, &nominal("Outer"), "weird"),
        Resolution::NotFound
    ));
}

/// A concrete `impl Box<int> { fn only_int(self: Box<int>) -> int }`, stored
/// without a `Forall` because it binds no type variables.
fn concrete_int_method() -> Type {
    Type::function(
        vec![FunctionParameter::new(generic_nominal(
            "Box",
            vec![Type::int()],
        ))],
        vec![],
        Box::new(Type::int()),
    )
}

#[test]
fn specialized_impl_does_not_promote_onto_other_instantiation() {
    let mut b = Builder::new();
    b.generic_struct(
        "Box",
        vec!["T"],
        vec![],
        vec![("only_int", concrete_int_method())],
    );
    b.struct_(
        "Outer",
        vec![field(
            "Box",
            generic_nominal("Box", vec![Type::string()]),
            true,
        )],
        vec![],
    );
    assert!(matches!(
        resolve_selector(&b.store, &nominal("Outer"), "only_int"),
        Resolution::NotFound
    ));
}

#[test]
fn specialized_impl_method_not_promoted_onto_matching_instantiation() {
    let mut b = Builder::new();
    b.generic_struct(
        "Box",
        vec!["T"],
        vec![],
        vec![("only_int", concrete_int_method())],
    );
    b.struct_(
        "Outer",
        vec![field(
            "Box",
            generic_nominal("Box", vec![Type::int()]),
            true,
        )],
        vec![],
    );
    assert!(matches!(
        resolve_selector(&b.store, &nominal("Outer"), "only_int"),
        Resolution::NotFound
    ));
}
