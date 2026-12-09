use syntax::program::{ConformanceIndex, ConformanceWitness};
use syntax::types::{CompoundKind, Spelling, Symbol, Type, TypeKind, TypeList};

#[test]
fn ref_alias_keys_match_after_freezing_at_every_type_depth() {
    let nominal = |id: &str, parameters| -> Type {
        TypeKind::Nominal {
            id: Symbol::from_raw(id),
            params: parameters,
            writable: false,
        }
        .into()
    };
    let item = nominal("a.Item", TypeList::new());
    let reference: Type = TypeKind::Compound {
        kind: CompoundKind::Ref,
        args: vec![item.clone()].into(),
        writable: false,
    }
    .into();
    let alias = Type::spelled(
        reference.kind().clone(),
        Spelling {
            alias: Symbol::from_raw("a.ItemRef"),
            args: TypeList::new(),
        },
    );
    let aliased_interface = nominal("api.View", vec![alias.clone()].into());
    let expanded_interface = nominal("api.View", vec![reference.clone()].into());
    let mut index = ConformanceIndex::default();
    let key = index.insert(ConformanceWitness {
        receiver: alias.clone(),
        interface: aliased_interface.clone(),
        methods: vec![],
    });
    assert!(index.get(&item, &expanded_interface).is_some());
    assert!(
        index
            .get(&reference.clone().make_writable(), &aliased_interface)
            .is_some()
    );
    let mut witness = index
        .remove(&key)
        .expect("the inserted witness is under its key");
    witness.visit_types_mut(|ty| {
        if ty.same_spelling_as(&alias) {
            *ty = reference.clone();
        }
        if ty.same_spelling_as(&aliased_interface) {
            *ty = expanded_interface.clone();
        }
    });
    let key = index.insert(witness);
    assert!(index.get(&alias, &aliased_interface).is_some());
    assert!(
        index
            .get(&item, &nominal("api.View", vec![item.clone()].into()))
            .is_none(),
        "nested references are significant"
    );
    assert!(
        index
            .get(&nominal("b.Item", TypeList::new()), &expanded_interface)
            .is_none(),
        "package identity is significant"
    );
    let same_key = index.insert(ConformanceWitness {
        receiver: item,
        interface: expanded_interface,
        methods: vec![],
    });
    assert_eq!(same_key, key);
    assert!(index.remove(&key).is_some());
    assert!(index.get(&alias, &aliased_interface).is_none());
}

#[test]
fn repeated_and_permission_qualified_checks_share_one_witness() {
    let receiver: Type = TypeKind::Nominal {
        id: Symbol::from_raw("a.Item"),
        params: TypeList::new(),
        writable: false,
    }
    .into();
    let interface: Type = TypeKind::Nominal {
        id: Symbol::from_raw("api.View"),
        params: vec![receiver.clone()].into(),
        writable: false,
    }
    .into();
    let mut index = ConformanceIndex::default();
    let keys: Vec<_> = [
        receiver.clone(),
        receiver.clone().make_writable(),
        receiver.clone(),
    ]
    .into_iter()
    .map(|receiver| {
        index.insert(ConformanceWitness {
            receiver,
            interface: interface.clone(),
            methods: vec![],
        })
    })
    .collect();
    assert!(keys.iter().all(|key| *key == keys[0]));
    assert!(index.get(&receiver, &interface).is_some());
    let other: Type = TypeKind::Nominal {
        id: Symbol::from_raw("b.Item"),
        params: TypeList::new(),
        writable: false,
    }
    .into();
    assert!(index.get(&other, &interface).is_none());
    assert!(index.remove(&keys[0]).is_some());
    assert!(index.get(&receiver, &interface).is_none());
}
