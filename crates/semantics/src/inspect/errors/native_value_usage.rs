use diagnostics::LocalSink;
use diagnostics::infer;
use syntax::ast::{Expression, IdentifierResolution};
use syntax::program::DefinitionBody;
use syntax::resolution::{DotAccessResolution, NativeTypeKind};
use syntax::types::{CompoundKind, Type};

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
    if role != IdentifierRole::Callee {
        match expression {
            Expression::Identifier { .. } => check_identifier_value(expression, sink),
            Expression::DotAccess { resolution, .. } if resolution.is_type_member() => {
                check_type_member_value(expression, package_id, store, sink);
            }
            _ => {}
        }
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
                    sink.push(infer::spread_into_go_builtin(builtin, spread.get_span()));
                }
                check_native_value_uses(spread, IdentifierRole::Value, package_id, store, sink);
            }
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

fn check_identifier_value(identifier: &Expression, sink: &LocalSink) {
    let Expression::Identifier {
        value,
        span,
        resolution,
        ..
    } = identifier
    else {
        return;
    };
    if matches!(resolution, IdentifierResolution::Binding(_)) {
        return;
    }
    if let Some(builtin) = fixed_arity_go_builtin(identifier) {
        sink.push(infer::go_builtin_value(builtin, *span));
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
        sink.push(infer::native_constructor_value(value, *span));
    }
}

fn check_type_member_value(
    expression: &Expression,
    package_id: &str,
    store: &Store,
    sink: &LocalSink,
) {
    let Expression::DotAccess {
        expression: owner,
        member,
        resolution,
        ty,
        span,
        ..
    } = expression
    else {
        return;
    };
    let span = *span;
    let owner_ty = owner.get_type().strip_refs();
    if let Some(kind) = NativeTypeKind::from_type_owner(owner, &owner_ty) {
        if kind.constructs(member) {
            sink.push(infer::native_constructor_value(
                &format!("{}.{member}", kind.name()),
                span,
            ));
        } else {
            sink.push(infer::native_method_value(
                member,
                infer::NativeMethodForm::Static,
                span,
            ));
        }
        return;
    }

    if NativeTypeKind::is_constructor_method(member)
        && !is_struct_or_enum(&owner_ty, store)
        && ty.as_function_type().is_some_and(|function| {
            matches!(
                function.return_type.as_compound().map(|(kind, _)| kind),
                Some(CompoundKind::Channel | CompoundKind::Map | CompoundKind::Slice)
            )
        })
    {
        let written = format!("{}.{member}", owner.as_dotted_path().unwrap_or_default());
        sink.push(infer::native_constructor_value(&written, span));
        return;
    }

    let DotAccessResolution::InstanceMethodValue {
        method: Some(method),
        declared_on_owner: true,
        ..
    } = resolution
    else {
        return;
    };
    let in_package = store.package_for_qualified_name(&method.owner) == Some(package_id);
    let is_private = store
        .get_method(&method.owner, &method.name)
        .is_some_and(|method| !method.visibility.is_public());
    if in_package && is_private {
        sink.push(infer::private_method_expression(span));
    }
}

fn fixed_arity_go_builtin(callee: &Expression) -> Option<&'static str> {
    let Expression::Identifier { resolution, .. } = callee else {
        return None;
    };
    match resolution.definition()? {
        "prelude.min" => Some("min"),
        "prelude.max" => Some("max"),
        _ => None,
    }
}

fn is_struct_or_enum(ty: &Type, store: &Store) -> bool {
    matches!(
        store
            .nominal_definition(ty)
            .map(|definition| &definition.body),
        Some(DefinitionBody::Struct { .. } | DefinitionBody::Enum { .. })
    )
}
