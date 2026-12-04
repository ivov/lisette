use super::ValueUseChecker;
use super::uninferred::{UninferredKind, has_unhinted_variable_or_uninferred};
use crate::model::facts::obligations::{ValueSourceKind, ValueUseMode};
use syntax::ast::Span;
use syntax::program::{Adaptation, ConformanceWitness, ValueUseKey};
use syntax::types::Type;

impl ValueUseChecker<'_> {
    pub(super) fn effective_slot(&mut self, key: ValueUseKey) -> Type {
        if let Some(slot) = self.slots.get(&key) {
            return slot.clone();
        }
        let Some(obligation) = self.obligations.get(&key).cloned() else {
            return Type::ignored();
        };
        let source = &obligation.source;
        let slot = if self.receiver_coercions.contains_key(&key) {
            source.clone()
        } else if let Some(parent) = self.destinations.get(&key).copied() {
            self.effective_slot(parent)
        } else {
            match obligation.mode {
                ValueUseMode::Discard => Type::ignored(),
                ValueUseMode::AsSource => source.clone(),
                _ => obligation.slot,
            }
        };
        let slot = if self.store.unaliased(&slot).into_type().is_error()
            || slot.is_never()
            || (slot.is_variable() && (source.is_never() || source.is_error()))
        {
            source.clone()
        } else if !slot.is_ignored() && has_unhinted_variable_or_uninferred(&slot) {
            self.collect_uninferred(
                obligation.span,
                &slot,
                UninferredKind::Value,
                "this value goes into a slot of unresolved type",
            );
            source.clone()
        } else {
            slot
        };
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
                self.fallible_source(source, &slot, obligation.span)
            } else {
                source.clone()
            };
            self.check_adaptation(
                &source,
                &slot,
                obligation.span,
                &witnesses,
                key == ValueUseKey::cast_operand(key.expression()),
            )
        };
        self.adaptations.insert(key, adaptation.clone());
        adaptation
    }

    fn fallible_source(&mut self, source: &Type, slot: &Type, span: Span) -> Type {
        let resolved = self.store.unaliased(source);
        let needs_context = |ty: &Type| ty.is_variable() || ty.is_placeholder();
        if needs_context(resolved.ty()) || needs_context(&resolved.ty().ok_type()) {
            self.fail(span, "this block has no checked ok type");
        }
        let slot = self.store.unaliased(slot);
        if source.ok_type().is_never()
            && ((slot.is_option() && resolved.is_option())
                || (slot.is_result() && resolved.is_result()))
        {
            slot.into_type()
        } else {
            source.clone()
        }
    }
}
