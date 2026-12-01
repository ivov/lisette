use diagnostics::LocalSink;
use syntax::ast::{Expression, IdentifierResolution};
use syntax::program::{DefinitionBody, NativeTypeKind};
use syntax::types::{CompoundKind, FunctionType, Symbol, Type, unqualified_name};

use semantics::store::Store;

pub(crate) fn run(typed_ast: &[Expression], package_id: &str, store: &Store, sink: &LocalSink) {
    for item in typed_ast {
        visit_expression(item, Position::Value, package_id, store, sink);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Position {
    Value,
    Callee,
}

fn visit_expression(
    expression: &Expression,
    position: Position,
    package_id: &str,
    store: &Store,
    sink: &LocalSink,
) {
    if matches!(expression, Expression::Identifier { .. }) && position != Position::Callee {
        check_one(expression, package_id, store, sink);
    }

    match expression {
        Expression::Call {
            expression: callee,
            args,
            spread,
            ..
        } => {
            visit_expression(callee, Position::Callee, package_id, store, sink);
            for arg in args {
                visit_expression(arg, Position::Value, package_id, store, sink);
            }
            if let Some(s) = spread.as_ref() {
                if let Some(builtin) = fixed_arity_go_builtin(callee) {
                    sink.push(diagnostics::infer::spread_into_go_builtin(
                        builtin,
                        s.get_span(),
                    ));
                }
                visit_expression(s, Position::Value, package_id, store, sink);
            }
        }
        Expression::Paren {
            expression: inner, ..
        } => {
            visit_expression(inner, position, package_id, store, sink);
        }
        Expression::DotAccess {
            expression: inner, ..
        } => {
            visit_expression(inner, Position::Value, package_id, store, sink);
        }
        _ => {
            expression.for_each_child(|child| {
                visit_expression(child, Position::Value, package_id, store, sink);
            });
        }
    }
}

fn check_one(identifier: &Expression, package_id: &str, store: &Store, sink: &LocalSink) {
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
        && !is_user_type(type_part, package_id, store)
    {
        let ret_ty = fn_signature(ty).map(|f| f.return_type.as_ref());
        if let Some(ret) = ret_ty {
            let is_native_ret = matches!(
                store.unaliased(ret).compound_kind(),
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
    let Some(first) = signature.params.first() else {
        return;
    };
    let stripped = first.ty.strip_refs();
    let is_self = matches!(&stripped, Type::Nominal { id, .. }
        if unqualified_name(id) == type_part);
    if !is_self {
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
    match ty {
        Type::Function(f) => Some(f),
        Type::Forall { body, .. } => match body.as_ref() {
            Type::Function(f) => Some(f),
            _ => None,
        },
        _ => None,
    }
}

fn is_user_type(type_part: &str, package_id: &str, store: &Store) -> bool {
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
