use syntax::program::{
    GoOptionRepresentation, GoTypeRecipe, SlotOrigin, go_boundary_converts_container,
    go_option_representation,
};
use syntax::types::{CompoundKind, Symbol, Type, TypeKind, TypeList};

#[test]
fn option_conversion_respects_slot_origin_and_payload_representation() {
    let reference: Type = TypeKind::Compound {
        kind: CompoundKind::Ref,
        args: vec![Type::int()].into(),
        writable: false,
    }
    .into();
    for origin in [
        SlotOrigin::GoParameter,
        SlotOrigin::GoReturn,
        SlotOrigin::GoField,
    ] {
        assert_eq!(
            go_option_representation(&Type::option_of(reference.clone()), origin, |_| None),
            GoOptionRepresentation::Nullable
        );
        assert_eq!(
            go_option_representation(&Type::option_of(Type::int()), origin, |_| None),
            GoOptionRepresentation::Pointer
        );
        assert_eq!(
            go_option_representation(
                &Type::option_of(
                    TypeKind::Nominal {
                        id: Symbol::from_raw("prelude.Unknown"),
                        params: TypeList::new(),
                        writable: false
                    }
                    .into()
                ),
                origin,
                |_| None
            ),
            GoOptionRepresentation::Tagged
        );
    }
    for origin in [SlotOrigin::Lisette, SlotOrigin::GoAny] {
        assert_eq!(
            go_option_representation(&Type::option_of(reference.clone()), origin, |_| None),
            GoOptionRepresentation::Tagged
        );
    }
    let container: Type = TypeKind::Compound {
        kind: CompoundKind::Slice,
        args: vec![Type::option_of(reference)].into(),
        writable: true,
    }
    .into();
    assert!(go_boundary_converts_container(
        &container,
        SlotOrigin::GoField,
        |_| None
    ));
    assert!(!go_boundary_converts_container(
        &container,
        SlotOrigin::Lisette,
        |_| None
    ));
}

#[test]
fn nested_recipes_are_checked_at_registration_boundary() {
    let recipe = GoTypeRecipe::parse_list("Map<K, Slice<Array<V, 2>>>, K, V").unwrap();
    assert_eq!(recipe.len(), 3);
    assert!(
        matches!(&recipe[0], GoTypeRecipe::Map(_, value) if matches!(value.as_ref(), GoTypeRecipe::Slice(_)))
    );
    assert_eq!(GoTypeRecipe::parse_list(""), Some(Vec::new()));
    for invalid in [
        "Map<K>",
        "Slice<T>>",
        "Array<T, -1>",
        "Unknown<T>",
        "T,",
        "Slice<>",
    ] {
        assert!(GoTypeRecipe::parse_list(invalid).is_none(), "{invalid}");
    }
}
