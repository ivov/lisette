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
