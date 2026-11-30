use syntax::ast::{Expression, ExpressionId};
use syntax::program::{
    CallOperation, CalleeName, CheckedCallee, ConformanceWitness, Definition, DefinitionBody,
    DotAccessResolution, FieldKey, FieldSelection, InterfaceRequirement, MethodName,
    NativeOperation, ReceiverCoercion, ValueUseKey, constructor_fields, resolved_callee,
    supplying_requirement,
};
use syntax::types::{SubstitutionMap, Symbol, Type, build_substitution_map};

use crate::infer::core::context::InferCtx;
use crate::model::facts::ValueUseObligation;
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::types::promotion;

impl InferCtx<'_> {
    pub(crate) fn record_field_selection(
        &mut self,
        key: FieldKey,
        declared_ty: &Type,
        instance: &Type,
    ) {
        let Type::Nominal { id, params, .. } = self.store.peel_alias(&instance.strip_refs()) else {
            return;
        };
        let generics = self
            .store
            .get_definition(&id)
            .and_then(|definition| definition.body.generics())
            .unwrap_or_default();
        let substitutions = build_substitution_map(generics, &params);
        self.facts.value_uses.field_selections.push((
            key,
            FieldSelection {
                owner: id,
                declared_ty: declared_ty.clone(),
                substitutions,
            },
        ));
    }

    pub(crate) fn record_positional_fields(&mut self, call: ExpressionId, instance: &Type) {
        let instance = instance.resolve_in(&self.env);
        let store = self.store;
        let Type::Nominal { id, .. } = store.peel_alias(&instance.strip_refs()) else {
            return;
        };
        let Some(constructor) =
            constructor_fields(&id, None, &instance, |id| store.get_definition(id))
        else {
            return;
        };
        for (index, field) in constructor.fields.iter().enumerate() {
            self.record_field_selection(
                FieldKey::Positional(call, index),
                field.declared_ty,
                &instance,
            );
        }
    }

    pub(crate) fn record_value_use(
        &mut self,
        expression: &Expression,
        slot: &Type,
        witnesses: Vec<ConformanceWitness>,
    ) {
        self.facts.value_uses.uses.push(ValueUseObligation {
            key: ValueUseKey::value(expression),
            source: None,
            slot: slot.clone(),
            witnesses,
        });
    }

    pub(crate) fn record_obligation(
        &mut self,
        key: ValueUseKey,
        source: Type,
        slot: Type,
        witnesses: Vec<ConformanceWitness>,
    ) {
        self.facts.value_uses.uses.push(ValueUseObligation {
            key,
            source: Some(source),
            slot,
            witnesses,
        });
    }

    /// Record what `callee` runs, with the type arguments it is instantiated with.
    pub(crate) fn record_callee(
        &mut self,
        callee: &Expression,
        operation: CallOperation,
        type_arguments: SubstitutionMap,
    ) {
        let callee = callee.unwrap_value_wrappers();
        let interface_method = match operation {
            CallOperation::BoundMethod { .. } => None,
            _ => supplying_interface_method(self.store, callee, |ty| ty.resolve_in(&self.env)),
        };
        let name = resolved_callee(callee).map(|name| unaliased_callee(self.store, name));
        let copies_storage = matches!(
            &operation,
            CallOperation::Native { kind, method } if NativeOperation::new(*kind, method).grows_slice()
        );
        let binds_receiver = is_instance_method_access(callee)
            && name
                .as_ref()
                .and_then(CalleeName::method)
                .is_some_and(|method| declares_receiver(self.store, method));
        self.facts.value_uses.callees.push((
            ValueUseKey::value(callee),
            CheckedCallee {
                operation,
                name,
                type_arguments,
                copies_storage,
                binds_receiver,
                interface_method,
                span: callee.get_span(),
            },
        ));
    }

    /// Record that the receiver of a method call changes its reference.
    pub(crate) fn record_receiver_change(
        &mut self,
        receiver: &Expression,
        change: Option<ReceiverCoercion>,
    ) {
        if let Some(change) = change {
            self.facts
                .value_uses
                .receivers
                .push((ValueUseKey::value(receiver), change));
        }
    }

    /// Run `f`, and take the conformances it selected that no nested value use took.
    pub(crate) fn selecting_witnesses<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> T,
    ) -> (T, Vec<ConformanceWitness>) {
        let start = self.facts.value_uses.selected_witnesses.len();
        let result = f(self);
        let witnesses = self.facts.value_uses.selected_witnesses.split_off(start);
        (result, witnesses)
    }

    /// Give the conformances that a later join selected to the value uses of one arm.
    pub(crate) fn attach_witnesses(
        &mut self,
        values: &[ValueUseKey],
        witnesses: &[ConformanceWitness],
    ) {
        if witnesses.is_empty() {
            return;
        }
        for obligation in &mut self.facts.value_uses.uses {
            if values.contains(&obligation.key) {
                obligation.witnesses.extend_from_slice(witnesses);
            }
        }
    }
}

pub(crate) fn is_instance_method_access(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::DotAccess {
            resolution: DotAccessResolution::InstanceMethod { .. },
            ..
        }
    )
}

pub(crate) fn supplying_interface_method(
    store: &Store,
    callee: &Expression,
    resolve: impl FnOnce(&Type) -> Type,
) -> Option<Box<InterfaceRequirement>> {
    let Expression::DotAccess {
        expression: receiver,
        member,
        resolution:
            DotAccessResolution::InstanceMethod { .. } | DotAccessResolution::InstanceMethodValue { .. },
        ..
    } = callee
    else {
        return None;
    };
    let receiver_ty = store.receiver_shape(&resolve(&receiver.get_type()));
    if !store.is_interface(&receiver_ty) && !promotion::has_direct_embed(store, &receiver_ty) {
        return None;
    }
    let promotion::Resolution::Found(supplier) =
        promotion::resolve_selector(store, &receiver_ty, member)
    else {
        return None;
    };
    if !store.is_interface(&supplier.declaring_instance) {
        return None;
    }
    supplying_requirement(&[*supplier.declaring_instance], member, None, |id| {
        store.get_definition(id)
    })
    .map(Box::new)
}

/// `definition` with an aliased owner type replaced by the type it names.
pub(crate) fn unaliased_callee(store: &Store, name: CalleeName) -> CalleeName {
    match name {
        CalleeName::Definition(definition) => {
            CalleeName::Definition(unaliased_owner(store, &definition))
        }
        CalleeName::Method(method) => CalleeName::Method(MethodName {
            owner: unaliased_type(store, method.owner),
            name: method.name,
        }),
    }
}

pub(super) fn unaliased_type(store: &Store, id: Symbol) -> Symbol {
    store.peel_alias_name(&id).unwrap_or(id)
}

pub(super) fn unaliased_owner(store: &Store, definition: &str) -> Symbol {
    if let Some(Definition {
        body: DefinitionBody::TypeAlias { .. },
        ..
    }) = store.get_definition(definition)
        && let Some(id) = store.peel_alias_name(definition)
    {
        return id;
    }
    let Some((owner, member)) = definition.rsplit_once('.') else {
        return Symbol::from_raw(definition);
    };
    unaliased_type(store, Symbol::from_raw(owner)).with_segment(member)
}

/// Whether the method `definition` lists its receiver as its first parameter, which interface methods do not.
pub(super) fn declares_receiver(store: &Store, method: &MethodName) -> bool {
    let (owner, member) = (method.owner.as_str(), method.name.as_str());
    store.get_definition(owner).is_some_and(|declaration| {
        !matches!(declaration.body, DefinitionBody::Interface { .. })
            && store.get_method(owner, member).is_some()
    })
}
