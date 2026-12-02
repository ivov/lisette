use syntax::ast::Expression;
use syntax::types::{CompoundKind, Symbol, Type};

use crate::model::store::Store;

pub(super) fn callee_allowed_lints(
    expression: &Expression,
    package_id: &str,
    store: &Store,
) -> Vec<String> {
    let Expression::Call {
        expression: callee, ..
    } = expression
    else {
        return vec![];
    };

    if let Expression::Identifier {
        value, resolution, ..
    } = callee.as_ref()
    {
        if let Some(qualified_name) = resolution.definition()
            && let Some(definition) = store.get_definition(qualified_name)
        {
            return definition.allowed_lints().to_vec();
        }
        if let Some(method) = resolution.method()
            && let Some(method) = store.get_method(&method.owner, &method.name)
        {
            return method.allowed_lints.clone();
        }
        let qualified_guess = if value.contains('.') {
            value.to_string()
        } else {
            Symbol::from_parts(package_id, value).to_string()
        };
        if let Some(definition) = store.get_definition(&qualified_guess) {
            return definition.allowed_lints().to_vec();
        }
    }

    if let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.as_ref()
    {
        let receiver_ty = receiver.get_type().strip_refs();
        if let Type::Nominal { id, .. } = &receiver_ty
            && let Some(method) = store.get_method(id, member)
        {
            return method.allowed_lints.clone();
        }
        if let Some(package) = receiver.get_type().as_import_namespace() {
            let method_key = Symbol::from_parts(package, member);
            if let Some(definition) = store.get_definition(&method_key) {
                return definition.allowed_lints().to_vec();
            }
        }
    }

    vec![]
}

pub(super) fn is_channel_send(expression: &Expression, store: &Store) -> bool {
    let Expression::Call {
        expression: callee,
        args,
        ..
    } = expression
    else {
        return false;
    };
    let Expression::DotAccess {
        expression: receiver,
        member,
        ..
    } = callee.as_ref()
    else {
        return false;
    };
    if member != "send" || args.len() != 1 {
        return false;
    }
    let unaliased = store.unaliased(&receiver.get_type().strip_refs());
    matches!(
        unaliased.compound_kind(),
        Some(CompoundKind::Channel | CompoundKind::Sender)
    )
}

pub(super) fn get_call_return_type(expression: &Expression) -> Option<Type> {
    let Expression::Call {
        expression: callee, ..
    } = expression
    else {
        return None;
    };
    callee
        .get_type()
        .unwrap_forall()
        .get_function_ret()
        .cloned()
}
