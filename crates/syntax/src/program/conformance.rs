use super::InterfaceRequirement;
use crate::EcoString;
use crate::types::{Symbol, Type, TypeScheme};
use rustc_hash::FxHashMap;

pub type ConformanceKey = (Type, Type);

#[derive(Debug, Clone, Default)]
pub struct ConformanceIndex {
    witnesses: FxHashMap<ConformanceKey, ConformanceWitness>,
}

impl ConformanceIndex {
    pub fn insert(&mut self, witness: ConformanceWitness) -> ConformanceKey {
        let key = (
            conformance_key(&witness.receiver),
            conformance_key(&witness.interface),
        );
        self.witnesses.insert(key.clone(), witness);
        key
    }

    pub fn remove(&mut self, key: &ConformanceKey) -> Option<ConformanceWitness> {
        self.witnesses.remove(key)
    }

    pub fn get(&self, receiver: &Type, interface: &Type) -> Option<&ConformanceWitness> {
        self.witnesses
            .get(&(conformance_key(receiver), conformance_key(interface)))
    }

    pub fn merge(&mut self, other: Self) {
        self.witnesses.extend(other.witnesses);
    }
}

fn conformance_key(ty: &Type) -> Type {
    fn normalize(ty: &Type) -> Type {
        ty.map_children(normalize).shallow_demoted()
    }
    normalize(ty).strip_refs()
}

#[derive(Debug, Clone)]
pub struct CheckedMethod {
    pub required_interface: Symbol,
    pub required_name: EcoString,
    pub selected_owner: Symbol,
    pub selected_name: EcoString,
    pub selected_requirement: Option<InterfaceRequirement>,
    pub signature: TypeScheme,
    pub declared_signature: TypeScheme,
    pub instantiated_declared_signature: Type,
    pub is_exported: bool,
}
#[derive(Debug, Clone)]
pub struct ConformanceWitness {
    pub receiver: Type,
    pub interface: Type,
    pub methods: Vec<CheckedMethod>,
}
impl ConformanceWitness {
    pub fn method_for(&self, requirement: &InterfaceRequirement) -> &CheckedMethod {
        self.methods
            .iter()
            .find(|method| {
                method.required_interface == requirement.declaring_interface
                    && method.required_name == requirement.name
            })
            .expect("internal error: a checked conformance selects every required method")
    }

    pub fn visit_types_mut(&mut self, mut visit: impl FnMut(&mut Type)) {
        visit(&mut self.receiver);
        visit(&mut self.interface);
        for method in &mut self.methods {
            visit(&mut method.signature.body);
            visit(&mut method.declared_signature.body);
            visit(&mut method.instantiated_declared_signature);
            if let Some(requirement) = &mut method.selected_requirement {
                visit(&mut requirement.ty);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{TypeKind, TypeList};
    #[test]
    fn ref_alias_keys_match_after_freezing_at_every_type_depth() {
        use crate::types::{CompoundKind, Spelling};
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
        index.insert(witness);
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
        index.insert(ConformanceWitness {
            receiver: item,
            interface: expanded_interface,
            methods: vec![],
        });
        assert_eq!(index.witnesses.len(), 1);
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
        for receiver in [
            receiver.clone(),
            receiver.clone().make_writable(),
            receiver.clone(),
        ] {
            index.insert(ConformanceWitness {
                receiver,
                interface: interface.clone(),
                methods: vec![],
            });
        }
        assert_eq!(index.witnesses.len(), 1);
        assert!(index.get(&receiver, &interface).is_some());
        let other: Type = TypeKind::Nominal {
            id: Symbol::from_raw("b.Item"),
            params: TypeList::new(),
            writable: false,
        }
        .into();
        assert!(index.get(&other, &interface).is_none());
    }
}
