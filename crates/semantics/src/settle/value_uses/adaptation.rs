use crate::settle::value_uses::ValueUseChecker;
use crate::settle::value_uses::uninferred::{UninferredKind, has_unhinted_variable_or_uninferred};
use crate::types::relate::{self, Relation};
use syntax::ast::Span;
use syntax::program::{
    Adaptation, ConformanceWitness, InterfaceConversion, interface_requirements,
};
use syntax::types::Type;

pub(super) struct Mismatch {
    pub(super) source: Type,
    pub(super) slot: Type,
    pub(super) span: Span,
}

impl ValueUseChecker<'_> {
    pub(super) fn check_adaptation(
        &mut self,
        written_source: &Type,
        written_slot: &Type,
        span: Span,
        witnesses: &[ConformanceWitness],
        is_cast: bool,
    ) -> Adaptation {
        if written_source.is_ignored() || written_slot.is_ignored() {
            return Adaptation::Identity;
        }
        if written_source.is_never() {
            return Adaptation::Identity;
        }
        if written_source == written_slot && !has_unhinted_variable_or_uninferred(written_source) {
            return Adaptation::Identity;
        }
        if written_source.contains_error() || written_slot.contains_error() {
            return Adaptation::Identity;
        }
        if has_unhinted_variable_or_uninferred(written_source)
            || has_unhinted_variable_or_uninferred(written_slot)
        {
            let both = Type::Tuple(vec![written_source.clone(), written_slot.clone()]);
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
        let source = store.unaliased(written_source).into_type();
        let slot = store.unaliased(written_slot).into_type();
        let witness = witnesses
            .iter()
            .find(|witness| {
                store.unaliased(&witness.receiver).into_type() == source
                    && store.unaliased(&witness.interface).into_type() == slot
            })
            .cloned();
        if witness.is_none() && self.needs_witness(&source, &slot) {
            self.fail(span, "this interface conversion has no checked conformance");
        }
        Adaptation::Interface(Box::new(InterfaceConversion {
            source: written_source.clone(),
            target: written_slot.clone(),
            source_shape: store.receiver_shape(written_source),
            target_interface: store.is_interface(&slot).then(|| slot.clone()),
            witness,
        }))
    }

    fn needs_witness(&self, source: &Type, target: &Type) -> bool {
        let store = self.store;
        let stripped = store.unaliased(&source.strip_refs()).into_type();
        matches!(stripped, Type::Nominal { .. } | Type::Parameter(_))
            && !interface_requirements(target, |id| store.get_definition(id)).is_empty()
    }
}
