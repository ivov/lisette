use super::ValueUseChecker;
use super::uninferred::{UninferredKind, has_unhinted_variable_or_uninferred};
use crate::model::facts::obligations::{ValueSourceKind, ValueUseMode};
use syntax::ast::Span;
use syntax::program::{Adaptation, ConformanceWitness, ValueUseKey};
use syntax::types::Type;

impl ValueUseChecker<'_> {
    pub(super) fn effective_slot(&mut self, key: ValueUseKey) -> Option<Type> {
        if let Some(slot) = self.slots.get(&key) {
            return slot.clone();
        }
        let obligation = self.obligations.get(&key).cloned()?;
        let source = &obligation.source;
        let slot = if self.receiver_coercions.contains_key(&key) {
            Some(source.clone())
        } else if let Some(parent) = self.destinations.get(&key).copied() {
            self.effective_slot(parent)
        } else {
            match obligation.mode {
                ValueUseMode::Discard => None,
                ValueUseMode::AsSource => Some(source.clone()),
                _ => Some(obligation.slot),
            }
        };
        let slot = slot.map(|slot| {
            if slot.is_error()
                || slot.is_never()
                || (slot.is_variable() && (source.is_never() || source.is_error()))
            {
                source.clone()
            } else if has_unhinted_variable_or_uninferred(&slot) {
                self.collect_uninferred(
                    obligation.span,
                    &slot,
                    UninferredKind::Value,
                    "this value goes into a slot of unresolved type",
                );
                source.clone()
            } else {
                slot
            }
        });
        self.slots.insert(key, slot.clone());
        slot
    }

    fn witnesses(&self, key: ValueUseKey) -> Vec<ConformanceWitness> {
        let mut witnesses = Vec::new();
        let mut current = Some(key);
        while let Some(key) = current {
            if let Some(obligation) = self.obligations.get(&key) {
                witnesses.extend(obligation.witnesses.iter().cloned());
            }
            current = self.destinations.get(&key).copied();
        }
        witnesses
    }

    pub(super) fn adaptation(&mut self, key: ValueUseKey) -> Adaptation {
        if let Some(adaptation) = self.adaptations.get(&key) {
            return adaptation.clone();
        }
        let Some(obligation) = self.obligations.get(&key).cloned() else {
            return Adaptation::Identity;
        };
        let source = &obligation.source;
        let slot = self.effective_slot(key);
        let adaptation = if source.is_error() {
            Adaptation::Identity
        } else if let Some(change) = self.receiver_coercions.get(&key) {
            Adaptation::Receiver(*change)
        } else if key == ValueUseKey::value_id(key.expression())
            && let Some(suppliers) = self.suppliers.get(&key.expression()).cloned()
        {
            let mut converts = false;
            for supplier in suppliers {
                converts |= self.adaptation(supplier).converts();
            }
            Adaptation::Delegated { converts }
        } else {
            let witnesses = self.witnesses(key);
            let source = if obligation.source_kind == ValueSourceKind::FallibleBlock {
                self.fallible_source(source, slot.as_ref(), obligation.span)
            } else {
                source.clone()
            };
            match &slot {
                Some(slot) => self.check_adaptation(
                    &source,
                    slot,
                    obligation.span,
                    &witnesses,
                    key == ValueUseKey::cast_operand(key.expression()),
                ),
                None => Adaptation::Identity,
            }
        };
        self.adaptations.insert(key, adaptation.clone());
        adaptation
    }

    fn fallible_source(&mut self, source: &Type, slot: Option<&Type>, span: Span) -> Type {
        let needs_context = |ty: &Type| ty.is_variable() || ty.is_uninferred();
        if needs_context(source) || needs_context(&source.ok_type()) {
            self.fail(span, "this block has no checked ok type");
        }
        match slot {
            Some(slot)
                if source.ok_type().is_never()
                    && ((slot.is_option() && source.is_option())
                        || (slot.is_result() && source.is_result())) =>
            {
                slot.clone()
            }
            _ => source.clone(),
        }
    }
}
