use crate::declare::prelude_type;
use crate::infer::core::aliasing;
use crate::infer::core::aliasing::{PlaceKey, render_place};
use crate::task::EnvResolve;
use syntax::ast::{CallTypeArguments, Expression, IdentifierResolution, StructFields};
use syntax::program::{
    CallOperation, Definition, DefinitionBody, DotAccessResolution, NativeTypeKind, PRELUDE_PREFIX,
    ValueKind,
};
use syntax::program::{resolved_callee, resolved_instantiation};
use syntax::types::{
    FunctionParameter, RangeKind, SubstitutionMap, Symbol, Type, TypeList, peel_to_range_type,
};

use crate::infer::core::context::InferCtx;
use crate::infer::core::obligations::is_instance_method_access;
use syntax::program::AliasKind;
use syntax::walk::{Visit, Walk};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallKind {
    Regular,
    TupleStructConstructor,
    AssertType,
    Zero,
    UfcsFunction,
    NativeConstructor(NativeTypeKind),
    NativeMethod(NativeTypeKind),
    NativeMethodIdentifier(NativeTypeKind),
    MethodByTypePath { is_public: bool },
}

impl InferCtx<'_> {
    pub(super) fn writable_receiver_place(&self, callee: &Expression) -> Option<PlaceKey> {
        let Expression::DotAccess {
            expression: receiver,
            member,
            resolution: DotAccessResolution::InstanceMethod { .. },
            ..
        } = callee.unwrap_parens()
        else {
            return None;
        };
        let receiver_ty = receiver.get_type().resolve_in(&self.env).strip_refs();
        let store = self.store;
        let method = self.method_of_type(store, &receiver_ty, member)?;
        let Type::Function(function) = method.method.ty.unwrap_forall() else {
            return None;
        };
        if !self
            .store
            .parameter_grants_write(&function.params.first()?.ty)
        {
            return None;
        }
        aliasing::place_key(receiver.unwrap_parens())
    }

    pub(crate) fn classify_call(&self, callee: &Expression) -> CallKind {
        let store = self.store;
        let callee = callee.unwrap_parens();
        match callee {
            Expression::DotAccess {
                expression: receiver,
                member,
                ..
            } => {
                let receiver_ty = receiver.get_type().resolve_in(&self.env).strip_refs();
                let peeled = store.receiver_shape(&receiver_ty);

                let is_ufcs_member = |ty: &Type| {
                    matches!(ty, Type::Nominal { id, .. }
                        if store.is_ufcs_method(id, member))
                };
                if is_ufcs_member(&receiver_ty) || is_ufcs_member(&peeled) {
                    return CallKind::UfcsFunction;
                }

                if let Some(kind) = NativeTypeKind::from_type(&peeled) {
                    return CallKind::NativeMethod(kind);
                }

                if let Some(package_id) = receiver
                    .get_type()
                    .resolve_in(&self.env)
                    .as_import_namespace()
                {
                    let qualified = Symbol::from_parts(package_id, member);
                    if matches!(
                        store.get_definition(&qualified).map(|d| &d.body),
                        Some(DefinitionBody::Struct {
                            fields: StructFields::Tuple(_),
                            ..
                        })
                    ) {
                        return CallKind::TupleStructConstructor;
                    }
                }
            }
            Expression::Identifier {
                value, resolution, ..
            } => {
                let qualified = self.qualify_name(value);
                let definition = store.get_definition(&qualified);
                let shadowed = matches!(resolution, IdentifierResolution::Binding(_));
                if definition.is_none() && !shadowed {
                    match value.as_str() {
                        "assert_type" => return CallKind::AssertType,
                        "zero" => return CallKind::Zero,
                        _ => {}
                    }
                }
                if self.is_tuple_struct_definition(definition, callee) {
                    return CallKind::TupleStructConstructor;
                }

                if let Some(kind) = NativeTypeKind::from_constructor_path(value) {
                    return CallKind::NativeConstructor(kind);
                }

                if let Some((prefix, _method)) = value.split_once('.')
                    && let Some(kind) = NativeTypeKind::from_name(prefix)
                {
                    return CallKind::NativeMethodIdentifier(kind);
                }

                if let Some(kind) = self.classify_method_by_type_path(value) {
                    return kind;
                }
            }
            _ => {}
        }
        CallKind::Regular
    }

    fn tuple_struct_constructor(&self, callee: &Expression) -> Option<CallOperation> {
        let callee_ty = callee.get_type().resolve_in(&self.env);
        let return_ty = callee_ty.as_function_type()?.return_type.as_ref().clone();
        let Type::Nominal { id, .. } = self.store.unaliased(&return_ty).into_type() else {
            return None;
        };
        let is_newtype = self
            .store
            .get_definition(&id)
            .is_some_and(Definition::is_newtype);
        Some(CallOperation::TupleStructConstructor {
            owner: id,
            is_newtype,
        })
    }

    pub(super) fn select_call_operation(
        &self,
        callee: &Expression,
        call_kind: CallKind,
    ) -> Option<CallOperation> {
        let callee = callee.unwrap_value_wrappers();
        let native_method = || match callee {
            Expression::DotAccess { member, .. } => member.clone(),
            Expression::Identifier { value, .. } => value
                .split_once('.')
                .map_or_else(|| value.clone(), |(_, method)| method.into()),
            _ => Default::default(),
        };

        let local = matches!(
            callee,
            Expression::Identifier {
                resolution: IdentifierResolution::Binding(_),
                ..
            }
        );

        let declared_by_go = resolved_callee(callee).is_some_and(|name| name.is_go());
        let selected_by_access =
            || (!is_instance_method_access(callee)).then_some(CallOperation::Function);
        let operation = match call_kind {
            _ if local => CallOperation::Function,
            CallKind::TupleStructConstructor => self.tuple_struct_constructor(callee)?,
            _ if declared_by_go => return selected_by_access(),
            CallKind::AssertType => CallOperation::AssertType,
            CallKind::Zero => CallOperation::Zero,
            CallKind::NativeConstructor(kind) => CallOperation::NativeConstructor {
                kind,
                method: native_method(),
            },
            CallKind::NativeMethod(kind) | CallKind::NativeMethodIdentifier(kind) => {
                CallOperation::Native {
                    kind,
                    method: native_method(),
                }
            }
            CallKind::UfcsFunction => CallOperation::UfcsFunction,
            CallKind::MethodByTypePath { is_public } => CallOperation::ReceiverMethod { is_public },
            CallKind::Regular => return selected_by_access(),
        };

        Some(operation)
    }

    pub(super) fn call_type_arguments(
        &self,
        callee: &Expression,
        explicit: &CallTypeArguments,
        declared: &Type,
    ) -> SubstitutionMap {
        let mut type_arguments = resolved_instantiation(callee.unwrap_value_wrappers())
            .cloned()
            .unwrap_or_default();
        if let Type::Forall { vars, .. } = declared
            && let Some(explicit) = explicit.resolved_types()
            && let Some(offset) = vars.len().checked_sub(explicit.len())
        {
            for (name, argument) in vars[offset..].iter().zip(explicit.iter()) {
                type_arguments.insert(name.clone(), argument.clone());
            }
        }
        type_arguments
    }

    fn classify_method_by_type_path(&self, value: &str) -> Option<CallKind> {
        let store = self.store;
        let last_dot = value.rfind('.')?;
        let method = &value[last_dot + 1..];
        let type_part = &value[..last_dot];

        let qualified_name = self.lookup_qualified_name(store, type_part)?;

        let method_ty = store
            .get_definition(&qualified_name)
            .and_then(|definition| match &definition.body {
                DefinitionBody::Struct { methods, .. } => methods.get(method).cloned(),
                DefinitionBody::Enum { methods, .. } => methods.get(method).cloned(),
                DefinitionBody::TypeAlias { alias, methods, .. } => {
                    methods.get(method).cloned().or_else(|| {
                        let underlying = match alias {
                            AliasKind::Transparent { target, .. } => target,
                            AliasKind::Opaque(_) => return None,
                        };
                        let underlying_key: Option<String> = match underlying {
                            Type::Simple(kind) => {
                                Some(format!("{PRELUDE_PREFIX}{}", kind.leaf_name()))
                            }
                            Type::Compound { kind, .. } => {
                                Some(format!("{PRELUDE_PREFIX}{}", kind.leaf_name()))
                            }
                            _ => None,
                        };

                        underlying_key.and_then(|k| store.get_own_methods(&k)?.get(method).cloned())
                    })
                }
                _ => None,
            })?;

        let has_self = match &method_ty.ty {
            Type::Function(f) => !f.params.is_empty(),
            Type::Forall { body, .. } => {
                if let Type::Function(f) = body.as_ref() {
                    !f.params.is_empty()
                } else {
                    false
                }
            }
            _ => false,
        };

        if !has_self {
            return None;
        }

        if store.is_ufcs_method(&qualified_name, method) {
            return None;
        }

        let is_public = store
            .get_method(&qualified_name, method)
            .map(|method| method.visibility.is_public())
            .unwrap_or(false);

        Some(CallKind::MethodByTypePath { is_public })
    }

    fn is_tuple_struct_definition(
        &self,
        definition: Option<&Definition>,
        callee: &Expression,
    ) -> bool {
        let store = self.store;
        if matches!(
            definition.map(|d| &d.body),
            Some(DefinitionBody::Struct {
                fields: StructFields::Tuple(_),
                ..
            })
        ) {
            return true;
        }
        if matches!(
            definition.map(|d| &d.body),
            Some(DefinitionBody::TypeAlias { .. })
        ) {
            let ty = callee.get_type().resolve_in(&self.env);
            let return_ty = match ty.unwrap_forall() {
                Type::Function(f) => f.return_type.as_ref().clone(),
                _ => return false,
            };
            if let Type::Nominal { id, .. } = return_ty.resolve_in(&self.env) {
                return matches!(
                    store.get_definition(&id).map(|d| &d.body),
                    Some(DefinitionBody::Struct {
                        fields: StructFields::Tuple(_),
                        ..
                    })
                );
            }
        }
        false
    }

    pub(super) fn mark_receiver_mutated_by_native_call(&mut self, callee: &Expression) {
        let Expression::DotAccess {
            expression: receiver,
            member,
            ..
        } = callee
        else {
            return;
        };
        let receiver_ty = receiver.get_type().resolve_in(&self.env);

        let is_mutating = NativeTypeKind::from_type(&self.store.receiver_shape(&receiver_ty))
            .is_some_and(|kind| {
                syntax::program::NativeOperation::new(kind, member).mutates_receiver()
            });
        if !is_mutating {
            return;
        }
        if let Some(var_name) = receiver.get_var_name()
            && let Some(binding_id) = self.scopes.lookup_binding_id(&var_name)
        {
            self.facts.mark_alias_mutated(binding_id);
        }
    }

    pub(super) fn check_aliased_writable_arguments(
        &mut self,
        arguments: &[Expression],
        parameters: &[FunctionParameter],
        variadic: Option<&FunctionParameter>,
        writable_receiver: Option<PlaceKey>,
    ) {
        let places: Vec<Option<PlaceKey>> = arguments
            .iter()
            .map(|argument| {
                let argument = argument.unwrap_parens();
                if self.names_no_storage(argument) {
                    None
                } else {
                    aliasing::place_key(argument)
                }
            })
            .collect();

        let parameter_at = |i: usize| {
            parameters.get(i).or(if i >= parameters.len() {
                variadic
            } else {
                None
            })
        };

        let writable_positions: Vec<bool> = (0..arguments.len())
            .map(|i| {
                parameter_at(i).is_some_and(|param| {
                    self.store
                        .parameter_grants_write(&param.ty.resolve_in(&self.env))
                })
            })
            .collect();

        let mutating_positions: Vec<bool> = (0..arguments.len())
            .map(|i| {
                writable_positions[i]
                    || parameter_at(i).is_some_and(|param| {
                        let param_ty = param.ty.resolve_in(&self.env);
                        self.store.is_interface(&param_ty)
                            && self.interface_writes_through_receiver(
                                &arguments[i].get_type().resolve_in(&self.env),
                                &param_ty,
                            )
                    })
            })
            .collect();

        let mut reported_places: Vec<&PlaceKey> = Vec::new();
        for (i, argument) in arguments.iter().enumerate() {
            let writable_position = writable_positions[i];
            let Some(place) = places[i].as_ref() else {
                continue;
            };
            if mutating_positions[i] {
                self.mark_argument_mutation(argument);
            }

            let aliased_receiver = writable_receiver.as_ref().filter(|other| {
                other.overlaps(place)
                    && self.type_shares_storage(
                        &argument.get_type().resolve_in(&self.env),
                        &mut Default::default(),
                    )
            });

            let aliased_arguments = places.iter().enumerate().filter_map(|(j, other)| {
                let other = other.as_ref()?;
                (writable_position
                    && j != i
                    && other.overlaps(place)
                    && self.type_shares_storage(
                        &arguments[j].get_type().resolve_in(&self.env),
                        &mut Default::default(),
                    ))
                .then_some(other)
            });

            let aliased: Vec<&PlaceKey> = aliased_receiver
                .into_iter()
                .chain(aliased_arguments)
                .collect();
            if !aliased.is_empty() && !reported_places.contains(&place) {
                reported_places.push(place);
                let indices_may_differ =
                    !aliased.iter().any(|other| other.certainly_overlaps(place));
                self.sink
                    .push(diagnostics::infer::aliased_writable_argument(
                        &render_place(argument),
                        argument.get_span(),
                        indices_may_differ,
                    ));
            }
        }
    }

    fn mark_argument_mutation(&mut self, argument: &Expression) {
        let Some((binding_id, _)) = self.binding_for_place(argument) else {
            return;
        };
        if !matches!(argument.unwrap_parens(), Expression::Identifier { .. }) {
            self.facts.mark_alias_mutated(binding_id);
        } else if self.unaliased_resolved(&argument.get_type()).is_ref() {
            self.facts.mark_written_through(binding_id);
        } else {
            self.facts.mark_mutated_directly(binding_id);
        }
    }

    fn type_shares_storage(&self, ty: &Type, on_path: &mut Walk<(Symbol, TypeList)>) -> bool {
        use syntax::types::{build_substitution_map, substitute};
        match self.store.unaliased(ty).into_type() {
            Type::Compound { .. } | Type::Function(_) | Type::Parameter(_) | Type::Var { .. } => {
                true
            }
            Type::Tuple(elements) => elements
                .iter()
                .any(|ty| self.type_shares_storage(ty, on_path)),
            Type::Array { element, .. } => self.type_shares_storage(&element, on_path),
            Type::Nominal {
                id,
                params: parameters,
                ..
            } => {
                let instance = (id.clone(), parameters.clone());
                if on_path.path().contains(&instance) {
                    return false;
                }

                if on_path.path().iter().any(|(owner, arguments)| {
                    *owner == id
                        && !arguments.iter().any(|argument| {
                            argument.contains_type(&Type::Nominal {
                                id: id.clone(),
                                params: parameters.clone(),
                                writable: false,
                            })
                        })
                }) {
                    return true;
                }
                let Visit::First = on_path.enter(instance) else {
                    return false;
                };
                let shares = self.store.get_definition(&id).is_none_or(|definition| {
                    let map = build_substitution_map(
                        definition.body.generics().unwrap_or_default(),
                        &parameters,
                    );
                    let mut field_shares =
                        |ty: &Type| self.type_shares_storage(&substitute(ty, &map), on_path);
                    match &definition.body {
                        DefinitionBody::Struct { fields, .. } => fields
                            .as_slice()
                            .iter()
                            .any(|field| field_shares(&field.ty)),
                        DefinitionBody::Enum { variants, .. } => variants
                            .iter()
                            .flat_map(|variant| variant.fields.iter())
                            .any(|field| field_shares(&field.ty)),
                        DefinitionBody::Interface { .. } | DefinitionBody::TypeAlias { .. } => true,
                        DefinitionBody::Value { .. } => false,
                    }
                });

                on_path.backtrack();
                shares
            }
            Type::Forall { body, .. } => self.type_shares_storage(&body, on_path),
            Type::Simple(_)
            | Type::ImportNamespace(_)
            | Type::Uninferred
            | Type::Ignored
            | Type::Never
            | Type::Error(_)
            | Type::ReceiverPlaceholder => false,
        }
    }

    fn names_no_storage(&self, arg: &Expression) -> bool {
        let definition = match arg {
            Expression::Identifier {
                resolution: IdentifierResolution::Definition { name, .. },
                ..
            } => Some(name.as_str()),
            Expression::Identifier {
                resolution: IdentifierResolution::Method { .. },
                ..
            } => return true,
            Expression::DotAccess {
                resolution:
                    DotAccessResolution::EnumVariant { .. }
                    | DotAccessResolution::StaticMethod { .. }
                    | DotAccessResolution::InstanceMethodValue { .. },
                ..
            } => return true,
            Expression::DotAccess {
                resolution: DotAccessResolution::PackageMember { definition, .. },
                ..
            } => definition.as_ref().map(Symbol::as_str),
            _ => None,
        };

        definition.is_some_and(|name| {
            !matches!(
                self.store
                    .get_definition(name)
                    .map(|definition| &definition.body),
                Some(DefinitionBody::Value {
                    kind: ValueKind::Variable,
                    ..
                })
            )
        })
    }

    pub(super) fn infer_substring_range_arg(&mut self, arg: &Expression) {
        let arg_ty = arg.get_type().resolve_in(&self.env);
        let arg_span = arg.get_span();
        let int_ty = Type::int();

        if let Some(peeled) = peel_to_range_type(&arg_ty, |id| self.store.get_definition(id)) {
            if let Some(inner) = peeled.get_type_params().and_then(|p| p.first()) {
                self.unify(&int_ty, inner, &arg_span);
            }
        } else {
            let expected = prelude_type("Range", vec![int_ty]);
            self.unify(&expected, &arg_ty, &arg_span);
        }
        let resolved = arg.get_type().resolve_in(&self.env);
        if !arg.unwrap_parens().is_range()
            && let Some(kind) = peel_to_range_type(&resolved, |id| self.store.get_definition(id))
                .as_ref()
                .and_then(RangeKind::of)
        {
            self.facts.add_range_kind(arg.unwrap_parens().id(), kind);
        }
    }

    pub(super) fn substring_range_parameter_index(
        &self,
        call_kind: CallKind,
        callee: &Expression,
        parameters: &[FunctionParameter],
    ) -> Option<usize> {
        let callee = callee.unwrap_parens();
        if !matches!(
            call_kind,
            CallKind::NativeMethod(NativeTypeKind::String)
                | CallKind::NativeMethodIdentifier(NativeTypeKind::String)
        ) {
            return None;
        }
        let is_substring = match callee {
            Expression::DotAccess { member, .. } => member.as_str() == "substring",
            Expression::Identifier { value, .. } => value
                .rsplit_once('.')
                .is_some_and(|(_, method)| method == "substring"),
            _ => false,
        };

        if !is_substring {
            return None;
        }
        parameters.iter().position(|param| {
            param
                .ty
                .resolve_in(&self.env)
                .get_qualified_id()
                .is_some_and(|id| id == "prelude.Range")
        })
    }
}
