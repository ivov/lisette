use syntax::ast::{Expression, ExpressionId, Span};
use syntax::program::{
    CallOperation, CheckedCallee, ConformanceWitness, Definition, DefinitionBody, FieldKey,
    FieldSelection, InterfaceRequirement, NativeOperation, ValueUseKey, constructor_fields,
    supplying_requirement,
};
use syntax::resolution::{
    CalleeName, DotAccessResolution, MethodName, ReceiverCoercion, resolved_callee,
    resolved_instantiation,
};
use syntax::types::{SubstitutionMap, Symbol, Type, TypeKind, build_substitution_map};

use crate::infer::core::context::InferCtx;
use crate::model::facts::obligations::{
    CalleeObligation, ValueSourceKind, ValueUseMode, ValueUseObligation,
};
use crate::model::store::Store;
use crate::task::EnvResolve;
use crate::task::internal_error::report_internal_error;
use crate::types::promotion;

impl InferCtx<'_> {
    pub(crate) fn record_field_selection(
        &mut self,
        key: FieldKey,
        declared_ty: &Type,
        instance: &Type,
    ) {
        let TypeKind::Nominal { id, params, .. } = (instance.strip_refs()).into_kind() else {
            return;
        };
        let generics = self
            .store
            .get_definition(&id)
            .and_then(|definition| definition.body.generics())
            .unwrap_or_default();
        let substitutions = build_substitution_map(generics, &params);
        self.facts.add_field_selection(
            key,
            FieldSelection {
                owner: id,
                declared_ty: declared_ty.clone(),
                substitutions,
            },
        );
    }

    pub(crate) fn record_positional_fields(&mut self, call: ExpressionId, instance: &Type) {
        let instance = instance.resolve_in(&self.env);
        let store = self.store;
        let TypeKind::Nominal { id, .. } = (instance.strip_refs()).into_kind() else {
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
        let expression = expression.unwrap_parens();
        let Some(source) = expression.value_type() else {
            return;
        };
        let recorded = self.facts.add_value_use(ValueUseObligation {
            key: ValueUseKey::value(expression),
            source,
            slot: slot.clone(),
            witnesses,
            span: expression.get_span(),
            mode: ValueUseMode::Convert,
            source_kind: match expression {
                Expression::Lambda { .. } => ValueSourceKind::Closure,
                Expression::TryBlock { .. } | Expression::RecoverBlock { .. } => {
                    ValueSourceKind::FallibleBlock
                }
                _ => ValueSourceKind::Value,
            },
        });
        if let Err(key) = recorded {
            report_internal_error(
                &self.sink,
                None,
                &format!("two obligations share the key {key:?}"),
            );
        }
        if matches!(
            expression,
            Expression::Identifier { .. } | Expression::DotAccess { .. }
        ) {
            self.record_function_value(expression);
        }
    }

    pub(crate) fn record_value_use_with_source(
        &mut self,
        key: ValueUseKey,
        source: Type,
        slot: Type,
        witnesses: Vec<ConformanceWitness>,
        span: Span,
    ) {
        let recorded = self.facts.add_value_use(ValueUseObligation {
            key,
            source,
            slot,
            witnesses,
            span,
            mode: ValueUseMode::Convert,
            source_kind: ValueSourceKind::Value,
        });
        if let Err(key) = recorded {
            report_internal_error(
                &self.sink,
                None,
                &format!("two obligations share the key {key:?}"),
            );
        }
    }

    pub(crate) fn discard_value(&mut self, expression: &Expression) {
        self.facts
            .set_value_use_mode(ValueUseKey::value(expression), ValueUseMode::Discard);
    }

    pub(crate) fn require_unadapted_value(&mut self, expression: &Expression) {
        self.facts
            .set_value_use_mode(ValueUseKey::value(expression), ValueUseMode::Unadapted);
    }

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
        let go_call_label = name
            .as_ref()
            .is_some_and(CalleeName::is_go)
            .then(|| callee_label(callee));
        self.facts.add_callee(
            ValueUseKey::value(callee),
            CalleeObligation {
                selected: CheckedCallee {
                    operation,
                    name,
                    type_arguments,
                    copies_storage,
                    binds_receiver,
                    interface_method,
                    span: callee.get_span(),
                },
                is_call: true,
                go_call_label,
            },
        );
    }

    fn record_function_value(&mut self, expression: &Expression) {
        let ty = expression.get_type().resolve_in(&self.env);
        if !ty.is_variable() && self.store.resolve_to_function_type(&ty).is_none() {
            return;
        }
        let name = resolved_callee(expression).map(|name| unaliased_callee(self.store, name));
        let selected = CheckedCallee {
            operation: name
                .as_ref()
                .and_then(CalleeName::method)
                .map_or(CallOperation::Function, |method| {
                    method_value_operation(self.store, method)
                }),
            name,
            type_arguments: resolved_instantiation(expression)
                .cloned()
                .unwrap_or_default(),
            copies_storage: false,
            binds_receiver: false,
            interface_method: supplying_interface_method(self.store, expression, |ty| {
                ty.resolve_in(&self.env)
            }),
            span: expression.get_span(),
        };
        self.facts.add_callee(
            ValueUseKey::value(expression),
            CalleeObligation {
                selected,
                is_call: false,
                go_call_label: None,
            },
        );
    }

    pub(crate) fn record_receiver_coercion(
        &mut self,
        receiver: &Expression,
        change: Option<ReceiverCoercion>,
    ) {
        if let Some(change) = change {
            self.facts
                .add_receiver_coercion(ValueUseKey::value(receiver), change);
        }
    }

    pub(crate) fn selecting_witnesses<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> T,
    ) -> (T, Vec<ConformanceWitness>) {
        let start = self.facts.selected_witness_count();
        let result = f(self);
        let witnesses = self.facts.take_selected_witnesses_from(start);
        (result, witnesses)
    }

    pub(crate) fn attach_witnesses(
        &mut self,
        values: &[ValueUseKey],
        witnesses: &[ConformanceWitness],
    ) {
        if witnesses.is_empty() {
            return;
        }
        self.facts.attach_witnesses(values, witnesses);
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
    let receiver_ty = (resolve(&receiver.get_type())).receiver_shape();
    if !store.is_interface(&receiver_ty) && !promotion::has_direct_embed(store, &receiver_ty) {
        return None;
    }
    let promotion::SelectorResolution::Found(supplier) =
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

pub(crate) fn unaliased_callee(store: &Store, name: CalleeName) -> CalleeName {
    match name {
        CalleeName::Definition(definition) => {
            CalleeName::Definition(unaliased_definition_name(store, &definition))
        }
        CalleeName::Method(method) => CalleeName::Method(MethodName {
            owner: unaliased_type(store, method.owner),
            name: method.name,
        }),
    }
}

fn unaliased_type(store: &Store, id: Symbol) -> Symbol {
    store.nominal_name(&id).unwrap_or(id)
}

fn unaliased_definition_name(store: &Store, definition: &str) -> Symbol {
    if let Some(Definition {
        body: DefinitionBody::TypeAlias { .. },
        ..
    }) = store.get_definition(definition)
        && let Some(id) = store.nominal_name(definition)
    {
        return id;
    }
    let Some((owner, member)) = definition.rsplit_once('.') else {
        return Symbol::from_raw(definition);
    };
    unaliased_type(store, Symbol::from_raw(owner)).with_segment(member)
}

fn declares_receiver(store: &Store, method: &MethodName) -> bool {
    let (owner, member) = (method.owner.as_str(), method.name.as_str());
    store.get_definition(owner).is_some_and(|declaration| {
        !matches!(declaration.body, DefinitionBody::Interface { .. })
            && store.get_method(owner, member).is_some()
    })
}

fn method_value_operation(store: &Store, method: &MethodName) -> CallOperation {
    let (owner, member) = (method.owner.as_str(), method.name.as_str());
    let Some(method) = store.get_method(owner, member) else {
        return CallOperation::Function;
    };
    let takes_receiver = method
        .ty
        .body
        .get_function_params()
        .and_then(<[_]>::first)
        .is_some_and(|receiver| {
            matches!(receiver.ty.strip_refs().into_kind(), TypeKind::Nominal { id, .. } if id.as_str() == owner)
        });
    if !takes_receiver {
        CallOperation::Function
    } else if store.is_ufcs_method(owner, member) {
        CallOperation::UfcsFunction
    } else {
        CallOperation::ReceiverMethod {
            is_public: method.visibility.is_public(),
        }
    }
}

pub(crate) fn callee_label(expr: &Expression) -> String {
    match expr {
        Expression::Identifier { value, .. } => format!("`{}()`", value),
        Expression::DotAccess {
            expression, member, ..
        } => match expression.as_ref() {
            Expression::Identifier { value, .. } => format!("`{}.{}()`", value, member),
            _ => "the function".to_string(),
        },
        _ => "the function".to_string(),
    }
}
