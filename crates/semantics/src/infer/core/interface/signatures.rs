use crate::infer::core::context::InferCtx;
use crate::infer::core::interface::ConformanceSite;
use crate::model::store::Store;
use syntax::ast::Span;
use syntax::program::{GoInteropContract, is_go_import};
use syntax::types::{Type, TypeKind};

pub(super) enum SignatureMatch {
    Matched,
    ReceiverMismatch,
    Incompatible { expected: Type, actual: Type },
}

fn impl_with_lifted_nullable_return(
    interface_qualified_id: &str,
    method_name: &str,
    interface_method: &Type,
    impl_method: &Type,
    store: &Store,
) -> Option<Type> {
    if !is_go_import(interface_qualified_id) {
        return None;
    }

    let (TypeKind::Function(iface_f), TypeKind::Function(impl_f)) =
        (interface_method.kind(), impl_method.kind())
    else {
        return None;
    };
    let iface_ret = &iface_f.return_type;
    let impl_ret = &impl_f.return_type;

    let declared = store.get_method(interface_qualified_id, method_name)?;
    let contract = GoInteropContract::new(&declared.ty, interface_method, &declared.go_hints);
    if !contract.permits_nullable_lift(impl_ret, |id| store.get_definition(id)) {
        return None;
    }

    Some(impl_f.rebuild(
        impl_f.params.clone(),
        impl_f.bounds.clone(),
        iface_ret.clone(),
    ))
}

pub(super) fn permission_gap_only_at_type_parameters(
    declared: &Type,
    expected: &Type,
    actual: &Type,
) -> bool {
    let declared = declared.unwrap_forall();
    match (
        erase_at_parameters(declared, expected.unwrap_forall()),
        erase_at_parameters(declared, actual.unwrap_forall()),
    ) {
        (Some(expected), Some(actual)) => expected == actual,
        _ => false,
    }
}

fn erase_at_parameters(declared: &Type, ty: &Type) -> Option<Type> {
    match (declared.kind(), ty.kind()) {
        (TypeKind::Parameter(_), _) => Some(without_function_bounds(&ty.without_permissions())),
        (TypeKind::Function(declared), TypeKind::Function(f)) => {
            if declared.params.len() != f.params.len() {
                return None;
            }
            let params = declared
                .params
                .iter()
                .zip(&f.params)
                .map(|(declared, param)| {
                    erase_at_parameters(&declared.ty, &param.ty).map(|ty| param.with_type(ty))
                })
                .collect::<Option<Vec<_>>>()?;
            let return_type = erase_at_parameters(&declared.return_type, &f.return_type)?;
            Some(f.rebuild(params, Vec::new(), Box::new(return_type)))
        }
        (
            TypeKind::Compound { args: declared, .. },
            TypeKind::Compound {
                kind,
                args,
                writable,
            },
        ) if declared.len() == args.len() => {
            let args = declared
                .iter()
                .zip(args)
                .map(|(declared, arg)| erase_at_parameters(declared, arg))
                .collect::<Option<Vec<_>>>()?;
            Some(
                TypeKind::Compound {
                    kind: *kind,
                    args: args.into(),
                    writable: *writable,
                }
                .into(),
            )
        }
        (
            TypeKind::Nominal {
                params: declared, ..
            },
            TypeKind::Nominal {
                id,
                params,
                writable,
            },
        ) if declared.len() == params.len() => {
            let params = declared
                .iter()
                .zip(params)
                .map(|(declared, param)| erase_at_parameters(declared, param))
                .collect::<Option<Vec<_>>>()?;
            Some(
                TypeKind::Nominal {
                    id: id.clone(),
                    params: params.into(),
                    writable: *writable,
                }
                .into(),
            )
        }
        (TypeKind::Tuple(declared), TypeKind::Tuple(elements))
            if declared.len() == elements.len() =>
        {
            let elements = declared
                .iter()
                .zip(elements)
                .map(|(declared, element)| erase_at_parameters(declared, element))
                .collect::<Option<Vec<_>>>()?;
            Some(Type::tuple(elements))
        }
        (
            TypeKind::Array {
                element: declared, ..
            },
            TypeKind::Array { length, element },
        ) => Some(
            TypeKind::Array {
                length: *length,
                element: Box::new(erase_at_parameters(declared, element)?),
            }
            .into(),
        ),
        _ => Some(ty.clone()),
    }
}

fn signature_to_match(ty: &Type, clear_parameter_permissions: bool) -> Type {
    let TypeKind::Function(function) = ty.kind() else {
        return ty.clone();
    };
    let parameters = if clear_parameter_permissions {
        function
            .params
            .iter()
            .map(|parameter| {
                parameter.with_type(without_function_bounds(&parameter.ty.without_permissions()))
            })
            .collect()
    } else {
        function.params.clone()
    };

    function.rebuild(parameters, vec![], function.return_type.clone())
}

fn without_function_bounds(ty: &Type) -> Type {
    let ty = ty.map_children(without_function_bounds);
    match ty.kind() {
        TypeKind::Function(function) => function.rebuild(
            function.params.clone(),
            vec![],
            function.return_type.clone(),
        ),
        _ => ty,
    }
}

impl InferCtx<'_> {
    pub(super) fn check_method_signature(
        &mut self,
        site: &ConformanceSite<'_>,
        method_name: &str,
        method_ty: &Type,
        symbol_method: &Type,
    ) -> SignatureMatch {
        let store = self.store;

        let instantiated_method = match symbol_method.kind() {
            TypeKind::Forall { .. } => self.instantiate(symbol_method).0,
            _ => symbol_method.clone(),
        };
        let receiver_to_pin = match symbol_method.kind() {
            TypeKind::Forall { .. } => match instantiated_method.kind() {
                TypeKind::Function(f) => f
                    .params
                    .first()
                    .map(|param| &param.ty)
                    .filter(|ty| !ty.is_receiver_placeholder())
                    .map(Type::strip_refs),
                _ => None,
            },
            _ => None,
        };

        let impl_method_without_receiver = Self::function_without_receiver(&instantiated_method);

        let impl_for_unify = impl_with_lifted_nullable_return(
            site.interface_qualified_id,
            method_name,
            method_ty,
            &impl_method_without_receiver,
            store,
        )
        .unwrap_or_else(|| impl_method_without_receiver.clone());

        let go_interface = is_go_import(site.interface_qualified_id);

        enum Mismatch {
            Receiver,
            Signature,
        }

        let candidate_ty = self.conformance_receiver(site.ty);
        let mut resolved_impl_method = None;
        #[expect(
            clippy::map_err_ignore,
            reason = "a speculative unification needs only which part failed, not why"
        )]
        let sig_match = self.in_invariant_position(|context| {
            context.unify_speculatively(|this| {
                if let Some(receiver) = &receiver_to_pin {
                    this.try_unify(receiver, &candidate_ty, &Span::dummy())
                        .map_err(|_| Mismatch::Receiver)?;
                }
                let required = signature_to_match(method_ty, go_interface);
                let provided = signature_to_match(&impl_for_unify, go_interface);
                this.try_unify(&required, &provided, &Span::dummy())
                    .map_err(|_| {
                        resolved_impl_method = Some(this.resolve(&impl_method_without_receiver));
                        Mismatch::Signature
                    })
            })
        });

        match sig_match {
            Ok(()) => SignatureMatch::Matched,
            Err(Mismatch::Receiver) => SignatureMatch::ReceiverMismatch,
            Err(Mismatch::Signature) => SignatureMatch::Incompatible {
                expected: method_ty.clone(),
                actual: resolved_impl_method.unwrap_or(impl_method_without_receiver),
            },
        }
    }

    fn function_without_receiver(ty: &Type) -> Type {
        match ty.kind() {
            TypeKind::Function(f) => f.without_receiver(),
            _ => ty.clone(),
        }
    }
}
