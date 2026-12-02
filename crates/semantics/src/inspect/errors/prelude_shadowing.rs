use diagnostics::LocalSink;
use syntax::ast::Expression;

use crate::model::store::Store;
use syntax::program::Package;
use syntax::program::{NativeTypeKind, PRELUDE_PACKAGE_ID, PRELUDE_PREFIX};

pub(crate) fn run(items: &[Expression], store: &Store, sink: &LocalSink) {
    let Some(prelude_package) = store.get_package(PRELUDE_PACKAGE_ID) else {
        return;
    };
    for item in items {
        check_function_shadowing(item, prelude_package, sink);
        check_type_shadowing(item, prelude_package, sink);
    }
}

fn check_function_shadowing(item: &Expression, prelude_package: &Package, sink: &LocalSink) {
    if let Expression::Function {
        name, name_span, ..
    } = item
    {
        let qualified = format!("{PRELUDE_PREFIX}{name}");
        if prelude_package.definitions.contains_key(qualified.as_str()) {
            sink.push(diagnostics::infer::prelude_function_shadowed(
                name, *name_span,
            ));
        }
    }
}

fn check_type_shadowing(expression: &Expression, prelude_package: &Package, sink: &LocalSink) {
    match expression {
        Expression::Enum {
            name, name_span, ..
        }
        | Expression::Struct {
            name, name_span, ..
        }
        | Expression::TypeAlias {
            name, name_span, ..
        }
        | Expression::Interface {
            name, name_span, ..
        } => {
            let qualified = format!("{PRELUDE_PREFIX}{name}");
            if prelude_package.definitions.contains_key(qualified.as_str())
                || NativeTypeKind::from_name(name).is_some()
            {
                sink.push(diagnostics::infer::prelude_type_shadowed(name, *name_span));
            }
        }
        _ => {}
    }

    expression.for_each_child(|child| {
        check_type_shadowing(child, prelude_package, sink);
    });
}
