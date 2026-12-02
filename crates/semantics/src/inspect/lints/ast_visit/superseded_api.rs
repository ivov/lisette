use diagnostics::LocalSink;
use rustc_hash::FxHashMap;
use syntax::ast::Span;

use crate::model::facts::Usage;
use crate::model::store::Store;

pub(super) fn successors_by_span(store: &Store) -> FxHashMap<Span, String> {
    let mut index = FxHashMap::default();
    for package in store.packages().values() {
        for definition in package.definitions.values() {
            if let (Some(name_span), Some(successor)) =
                (definition.name_span, definition.superseded_by())
            {
                index.insert(name_span, successor.to_string());
            }

            let Some(methods) = definition.methods() else {
                continue;
            };
            for method in methods.values() {
                let (Some(name_span), Some(successor)) =
                    (method.name_span, method.superseded_by.as_deref())
                else {
                    continue;
                };
                index.insert(name_span, successor.to_string());
            }
        }
    }
    index
}

pub(super) fn check_superseded_usages<'a>(
    usages: impl Iterator<Item = &'a Usage>,
    index: &FxHashMap<Span, String>,
    sink: &LocalSink,
) {
    for usage in usages {
        if let Some(successor) = index.get(&usage.definition_span) {
            sink.push(diagnostics::lint::superseded_api(
                &usage.usage_span,
                successor,
            ));
        }
    }
}
