use crate::lookup::facts::emit_facts::EmitFacts;
use crate::target::types::return_abi::{
    CallableReturnAbi, LoweredReturnAbi, OptionReturnAbi, go_payload_layout,
};
use syntax::program::interface_method_is_tagged;
use syntax::program::{GoHint, GoReturnForm, Method, SlotOrigin};
use syntax::types::Type;

fn direct_return_abi(
    form: GoReturnForm,
    return_ty: &Type,
    allows_partial: bool,
) -> CallableReturnAbi {
    let payload = || go_payload_layout(&return_ty.ok_type());
    let lowered = match form {
        GoReturnForm::BareError => LoweredReturnAbi::BareError,
        GoReturnForm::Result => LoweredReturnAbi::Result { payload: payload() },
        GoReturnForm::NullableOption => LoweredReturnAbi::Option(OptionReturnAbi::Nullable),
        GoReturnForm::CommaOkOption => {
            LoweredReturnAbi::Option(OptionReturnAbi::CommaOk { payload: payload() })
        }
        GoReturnForm::Tuple(arity) => LoweredReturnAbi::Tuple { arity },
        GoReturnForm::Partial if allows_partial => LoweredReturnAbi::Partial { payload: payload() },
        GoReturnForm::Void => return CallableReturnAbi::Void,
        GoReturnForm::Partial | GoReturnForm::Value => return CallableReturnAbi::Value,
    };
    CallableReturnAbi::Lowered(lowered)
}

pub(crate) fn function_return_abi(facts: &EmitFacts<'_>, return_ty: &Type) -> CallableReturnAbi {
    direct_return_abi(facts.go_return_form(return_ty), return_ty, false)
}

pub(crate) fn method_return_abi(facts: &EmitFacts<'_>, return_ty: &Type) -> CallableReturnAbi {
    direct_return_abi(facts.go_return_form(return_ty), return_ty, true)
}

pub(crate) fn slot_return_abi(
    facts: &EmitFacts<'_>,
    return_ty: &Type,
    origin: SlotOrigin,
) -> CallableReturnAbi {
    if matches!(origin, SlotOrigin::GoAny) {
        return function_return_abi(facts, return_ty);
    }
    if !origin.declared_by_go() {
        return CallableReturnAbi::Value;
    }
    method_return_abi(facts, return_ty)
}

pub(crate) fn interface_method_return_abi(
    facts: &EmitFacts<'_>,
    method: &Method,
) -> CallableReturnAbi {
    let return_ty = &method
        .ty
        .body
        .as_function_type()
        .expect("an interface method must have a function type")
        .return_type;
    if interface_method_is_tagged(&method.ty.body) {
        return CallableReturnAbi::Value;
    }
    let abi = method_return_abi(facts, return_ty);
    if abi == CallableReturnAbi::Lowered(LoweredReturnAbi::Option(OptionReturnAbi::Nullable))
        && method.go_hints.contains(&GoHint::CommaOk)
    {
        return CallableReturnAbi::Lowered(LoweredReturnAbi::Option(OptionReturnAbi::CommaOk {
            payload: go_payload_layout(&return_ty.ok_type()),
        }));
    }
    abi
}
