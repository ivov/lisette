use diagnostics::LocalSink;
use syntax::ast::{Expression, IdentifierResolution};
use syntax::program::{DefinitionBody, NativeTypeKind};
use syntax::types::{CompoundKind, FunctionType, Symbol, Type, TypeKind, unqualified_name};

use crate::model::store::Store;

pub(crate) fn run(items: &[Expression], package_id: &str, store: &Store, sink: &LocalSink) {
    for item in items {
        check_native_value_uses(item, IdentifierRole::Value, package_id, store, sink);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IdentifierRole {
    Value,
    Callee,
}

fn check_native_value_uses(
    expression: &Expression,
    role: IdentifierRole,
    package_id: &str,
    store: &Store,
    sink: &LocalSink,
) {
    if matches!(expression, Expression::Identifier { .. }) && role != IdentifierRole::Callee {
        check_identifier_value(expression, package_id, store, sink);
    }

    match expression {
        Expression::Call {
            expression: callee,
            args,
            spread,
            ..
        } => {
            check_native_value_uses(callee, IdentifierRole::Callee, package_id, store, sink);
            for arg in args {
                check_native_value_uses(arg, IdentifierRole::Value, package_id, store, sink);
            }
            if let Some(spread) = spread.as_ref() {
                if let Some(builtin) = fixed_arity_go_builtin(callee) {
                    sink.push(diagnostics::infer::spread_into_go_builtin(
                        builtin,
                        spread.get_span(),
                    ));
                }
                check_native_value_uses(spread, IdentifierRole::Value, package_id, store, sink);
            }
        }
        Expression::Paren {
            expression: inner, ..
        } => {
            check_native_value_uses(inner, role, package_id, store, sink);
        }
        Expression::DotAccess {
            expression: inner, ..
        } => {
            check_native_value_uses(inner, IdentifierRole::Value, package_id, store, sink);
        }
        _ => {
            expression.for_each_child(|child| {
                check_native_value_uses(child, IdentifierRole::Value, package_id, store, sink);
            });
        }
    }
}

fn check_identifier_value(
    identifier: &Expression,
    package_id: &str,
    store: &Store,
    sink: &LocalSink,
) {
    let Expression::Identifier {
        value,
        ty,
        span,
        resolution,
        ..
    } = identifier
    else {
        return;
    };
    let value = value.as_str();
    let span = *span;
    if matches!(resolution, IdentifierResolution::Binding(_)) {
        return;
    }
    if let Some(builtin) = fixed_arity_go_builtin(identifier) {
        sink.push(diagnostics::infer::go_builtin_value(builtin, span));
        return;
    }
    if matches!(
        resolution.definition(),
        Some(
            "prelude.imaginary"
                | "prelude.assert_type"
                | "prelude.complex"
                | "prelude.real"
                | "prelude.panic"
                | "prelude.zero"
        )
    ) {
        sink.push(diagnostics::infer::native_constructor_value(value, span));
        return;
    }

    let Some((type_part, method_part)) = value.split_once('.') else {
        return;
    };
    if method_part.contains('.') {
        return;
    }

    let is_native = matches!(
        type_part,
        "Slice"
            | "EnumeratedSlice"
            | "Map"
            | "Channel"
            | "Sender"
            | "Receiver"
            | "string"
            | "Array"
    );

    if is_native {
        if NativeTypeKind::is_constructor_method(method_part) {
            sink.push(diagnostics::infer::native_constructor_value(value, span));
        } else {
            sink.push(diagnostics::infer::native_method_value(
                method_part,
                diagnostics::infer::NativeMethodForm::Static,
                span,
            ));
        }
        return;
    }

    if NativeTypeKind::is_constructor_method(method_part)
        && !is_struct_or_enum(type_part, package_id, store)
    {
        let ret_ty = fn_signature(ty).map(|f| f.return_type.as_ref());
        if let Some(ret) = ret_ty {
            let is_native_ret = matches!(
                ret.as_compound().map(|(kind, _)| kind),
                Some(CompoundKind::Channel | CompoundKind::Map | CompoundKind::Slice)
            );
            if is_native_ret {
                sink.push(diagnostics::infer::native_constructor_value(value, span));
                return;
            }
        }
    }

    let Some(signature) = fn_signature(ty) else {
        return;
    };
    let Some(first_param) = signature.params.first() else {
        return;
    };
    let first_param_ty = first_param.ty.strip_refs();
    let takes_self = matches!(first_param_ty.kind(), TypeKind::Nominal { id, .. }
        if unqualified_name(id) == type_part);
    if !takes_self {
        return;
    }

    let is_public = store
        .get_method(&format!("{package_id}.{type_part}"), method_part)
        .map(|method| method.visibility.is_public())
        .unwrap_or(true);

    if !is_public {
        sink.push(diagnostics::infer::private_method_expression(span));
    }
}

fn fixed_arity_go_builtin(callee: &Expression) -> Option<&'static str> {
    let Expression::Identifier { resolution, .. } = callee.unwrap_parens() else {
        return None;
    };
    match resolution.definition()? {
        "prelude.min" => Some("min"),
        "prelude.max" => Some("max"),
        _ => None,
    }
}

fn fn_signature(ty: &Type) -> Option<&FunctionType> {
    match ty.kind() {
        TypeKind::Function(f) => Some(f),
        TypeKind::Forall { body, .. } => match body.as_ref().kind() {
            TypeKind::Function(f) => Some(f),
            _ => None,
        },
        _ => None,
    }
}

fn is_struct_or_enum(type_part: &str, package_id: &str, store: &Store) -> bool {
    let qualified = if type_part.contains('.') {
        type_part.to_string()
    } else {
        Symbol::from_parts(package_id, type_part).to_string()
    };
    matches!(
        store.get_definition(&qualified).map(|d| &d.body),
        Some(DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. })
    )
}
