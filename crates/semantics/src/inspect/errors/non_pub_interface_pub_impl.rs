use diagnostics::LocalSink;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::program::{Definition, DefinitionBody, Visibility};

use crate::model::store::Store;

pub(super) fn run_package(package_id: &str, store: &Store, sink: &LocalSink) {
    let Some(package) = store.get_package(package_id) else {
        return;
    };

    let package_prefix = format!("{}.", package_id);

    let non_pub_interfaces: FxHashMap<String, FxHashSet<String>> = package
        .definitions
        .iter()
        .filter(|(key, _)| key.starts_with(&package_prefix))
        .filter(|(_, definition)| !store.is_test_definition(definition))
        .filter_map(|(qualified_name, definition)| {
            if let Definition {
                visibility: Visibility::Private,
                body:
                    DefinitionBody::Interface {
                        definition: interface_data,
                    },
                ..
            } = definition
            {
                let method_names = interface_data
                    .methods
                    .keys()
                    .map(|k| k.to_string())
                    .collect();
                Some((qualified_name.last_segment().to_string(), method_names))
            } else {
                None
            }
        })
        .collect();

    if non_pub_interfaces.is_empty() {
        return;
    }

    for (key, definition) in package
        .definitions
        .iter()
        .filter(|(key, _)| key.starts_with(&package_prefix))
        .filter(|(_, definition)| !store.is_test_definition(definition))
    {
        let Definition {
            name_span: Some(name_span),
            body: DefinitionBody::Struct { methods, .. },
            ..
        } = definition
        else {
            continue;
        };
        let leaked_interface = methods
            .iter()
            .filter(|(_, method)| method.visibility.is_public())
            .find_map(|(method_name, _)| {
                non_pub_interfaces
                    .iter()
                    .find(|(_, interface_methods)| interface_methods.contains(method_name.as_str()))
            });
        if let Some((interface_name, _)) = leaked_interface {
            sink.push(diagnostics::infer::non_pub_interface_with_pub_impl(
                interface_name,
                key.last_segment(),
                *name_span,
            ));
            return;
        }
    }
}
