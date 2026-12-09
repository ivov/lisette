use crate::model::store::Store;
use crate::settle::value_uses::Findings;
use crate::settle::value_uses::uninferred::{UninferredKind, has_unhinted_variable_or_uninferred};
use crate::types::relate::{self, Relation};
use syntax::ast::Span;
use syntax::package_id::is_go_import;
use syntax::program::{
    Adaptation, ConformanceWitness, InterfaceConversion, interface_requirements,
};
use syntax::types::{Symbol, Type, TypeKind};

fn go_function_type_name<'t>(store: &'t Store, ty: &'t Type) -> Option<&'t Symbol> {
    if !ty.is_function() {
        return None;
    }
    store
        .alias_chain(ty)
        .into_iter()
        .find(|alias| is_go_import(alias))
}

pub(super) struct Mismatch {
    pub(super) source: Type,
    pub(super) slot: Type,
    pub(super) span: Span,
}

impl Findings<'_> {
    pub(super) fn check_adaptation(
        &mut self,
        written_source: &Type,
        written_slot: &Type,
        span: Span,
        witnesses: &[ConformanceWitness],
        is_cast: bool,
    ) -> Adaptation {
        if written_source.is_never() {
            return Adaptation::Identity;
        }
        if written_source == written_slot && !has_unhinted_variable_or_uninferred(written_source) {
            if let (Some(source), Some(slot)) = (
                go_function_type_name(self.store, written_source),
                go_function_type_name(self.store, written_slot),
            ) && source != slot
            {
                return Adaptation::NamedGoFunction;
            }
            return Adaptation::Identity;
        }
        if written_source.contains_error() || written_slot.contains_error() {
            return Adaptation::Identity;
        }
        if has_unhinted_variable_or_uninferred(written_source)
            || has_unhinted_variable_or_uninferred(written_slot)
        {
            let both = Type::tuple(vec![written_source.clone(), written_slot.clone()]);
            self.collect_uninferred(
                span,
                &both,
                UninferredKind::Value,
                "this value use has an unresolved type",
            );
            return Adaptation::Identity;
        }
        let relation = relate::relation(self.store, written_source, written_slot);
        self.check_relation_adaptation(relation, span, witnesses, is_cast)
    }

    fn check_relation_adaptation(
        &mut self,
        relation: Relation,
        span: Span,
        witnesses: &[ConformanceWitness],
        is_cast: bool,
    ) -> Adaptation {
        match relation {
            Relation::Identical | Relation::Assignable => Adaptation::Identity,
            Relation::Newtype => Adaptation::Newtype,
            Relation::Tuple(elements) => {
                let elements: Vec<Adaptation> = elements
                    .into_iter()
                    .map(|element| {
                        self.check_relation_adaptation(element, span, witnesses, is_cast)
                    })
                    .collect();
                if elements.iter().any(Adaptation::converts) {
                    Adaptation::Tuple(elements)
                } else {
                    Adaptation::Identity
                }
            }
            Relation::Array(element) => {
                let element = self.check_relation_adaptation(*element, span, witnesses, is_cast);
                if element.converts() {
                    Adaptation::Array(Box::new(element))
                } else {
                    Adaptation::Identity
                }
            }
            Relation::ImplicitSome(payload) => Adaptation::ImplicitSome {
                payload: Box::new(
                    self.check_relation_adaptation(*payload, span, witnesses, is_cast),
                ),
            },
            Relation::Interface { source, slot } => {
                self.check_interface_adaptation(&source, &slot, span, witnesses)
            }
            Relation::Mismatch { .. } if is_cast => Adaptation::Identity,
            Relation::Mismatch { source, slot } => {
                if self.error_depth == 0 {
                    self.mismatches.push(Mismatch { source, slot, span });
                }
                Adaptation::Identity
            }
        }
    }

    fn check_interface_adaptation(
        &mut self,
        written_source: &Type,
        written_slot: &Type,
        span: Span,
        witnesses: &[ConformanceWitness],
    ) -> Adaptation {
        let store = self.store;
        let source = written_source.without_spelling();
        let slot = written_slot.without_spelling();
        let witness = witnesses
            .iter()
            .find(|witness| witness.receiver == source && witness.interface == slot)
            .cloned();
        if witness.is_none() && self.needs_witness(&source, &slot) {
            self.fail(span, "this interface conversion has no checked conformance");
        }
        Adaptation::Interface(Box::new(InterfaceConversion {
            source: written_source.clone(),
            target: written_slot.clone(),
            source_shape: written_source.receiver_shape(),
            target_interface: store.is_interface(&slot).then_some(slot),
            witness,
        }))
    }

    fn needs_witness(&self, source: &Type, target: &Type) -> bool {
        let store = self.store;
        let stripped = source.strip_refs();
        matches!(
            stripped.kind(),
            TypeKind::Nominal { .. } | TypeKind::Parameter(_)
        ) && !interface_requirements(target, |id| store.get_definition(id)).is_empty()
    }
}
