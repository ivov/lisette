use super::uninferred::{UninferredKind, has_unhinted_variable_or_uninferred};
use super::{Findings, ValueUseChecker};
use crate::model::facts::obligations::{ValueSourceKind, ValueUseMode};
use std::borrow::Cow;
use syntax::ast::Span;
use syntax::program::{Adaptation, ValueUseKey};
use syntax::types::Type;

impl ValueUseChecker<'_> {
    fn effective_slot(&mut self, index: usize) -> Option<&Type> {
        if self.settled[index].slot.is_none() {
            let slot = self.find_slot(index);
            self.settled[index].slot = Some(slot);
        }
        self.settled[index].slot.as_ref().and_then(Option::as_ref)
    }

    fn find_slot(&mut self, index: usize) -> Option<Type> {
        let obligation = &self.obligations[index];
        let slot = if self.settled[index].receiver_coercion.is_some() {
            obligation.source.clone()
        } else if let Some(parent) = self.destinations.get(&obligation.key) {
            let parent = self.use_indices.get(parent).copied()?;
            self.effective_slot(parent)?.clone()
        } else {
            match obligation.mode {
                ValueUseMode::Discard => return None,
                ValueUseMode::AsSource => obligation.source.clone(),
                _ => obligation.slot.clone(),
            }
        };
        let obligation = &self.obligations[index];
        let source = &obligation.source;
        if slot.is_error()
            || slot.is_never()
            || (slot.is_variable() && (source.is_never() || source.is_error()))
        {
            Some(source.clone())
        } else if has_unhinted_variable_or_uninferred(&slot) {
            self.findings.collect_uninferred(
                obligation.span,
                &slot,
                UninferredKind::Value,
                "this value goes into a slot of unresolved type",
            );
            Some(source.clone())
        } else {
            Some(slot)
        }
    }

    pub(super) fn adaptation(&mut self, index: usize) -> Adaptation {
        if let Some(adaptation) = &self.settled[index].adaptation {
            return adaptation.clone();
        }
        self.effective_slot(index);
        let obligation = &self.obligations[index];
        let settled = &self.settled[index];
        let key = obligation.key;
        let source = &obligation.source;
        let adaptation = if source.is_error() {
            Adaptation::Identity
        } else if let Some(change) = settled.receiver_coercion {
            Adaptation::Receiver(change)
        } else if key == ValueUseKey::value_id(key.expression())
            && let Some(suppliers) = self.suppliers.remove(&key.expression())
        {
            let mut converts = false;
            for supplier in suppliers {
                converts |= self
                    .use_indices
                    .get(&supplier)
                    .copied()
                    .is_some_and(|supplier| self.adaptation(supplier).converts());
            }
            Adaptation::Delegated { converts }
        } else {
            let mut witnesses = Cow::Borrowed(obligation.witnesses.as_slice());
            let mut current = self.destinations.get(&key);
            while let Some(destination) = current {
                if let Some(destination_index) = self.use_indices.get(destination) {
                    let inherited = &self.obligations[*destination_index].witnesses;
                    witnesses.to_mut().extend(inherited.iter().cloned());
                }
                current = self.destinations.get(destination);
            }
            let slot = settled.slot.as_ref().and_then(Option::as_ref);
            let span = obligation.span;
            let source = if obligation.source_kind == ValueSourceKind::FallibleBlock {
                Cow::Owned(self.findings.fallible_source(source, slot, span))
            } else {
                Cow::Borrowed(source)
            };
            match slot {
                Some(slot) => self.findings.check_adaptation(
                    &source,
                    slot,
                    span,
                    &witnesses,
                    key == ValueUseKey::cast_operand(key.expression()),
                ),
                None => Adaptation::Identity,
            }
        };
        self.settled[index].adaptation = Some(adaptation.clone());
        adaptation
    }
}

impl Findings<'_> {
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
