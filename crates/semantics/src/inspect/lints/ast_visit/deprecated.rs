use diagnostics::LocalSink;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::types::{Type, TypeKind};

use crate::model::facts::Usage;
use crate::model::store::Store;

pub(super) fn deprecation_messages_by_span(store: &Store) -> FxHashMap<Span, String> {
    let mut index = FxHashMap::default();
    let definitions = store
        .packages()
        .values()
        .flat_map(|package| package.definitions.values());
    for definition in definitions {
        if is_function_type(&definition.ty)
            && let (Some(name_span), Some(doc)) = (definition.name_span, &definition.doc)
            && let Some(message) = deprecation_message(doc)
        {
            index.insert(name_span, message);
        }

        let methods = definition
            .methods()
            .into_iter()
            .flat_map(|methods| methods.values());
        for method in methods {
            if let (Some(name_span), Some(doc)) = (method.name_span, &method.doc)
                && let Some(message) = deprecation_message(doc)
            {
                index.insert(name_span, message);
            }
        }
    }
    index
}

fn is_function_type(ty: &Type) -> bool {
    match ty.kind() {
        TypeKind::Function(_) => true,
        TypeKind::Forall { body, .. } => is_function_type(body),
        _ => false,
    }
}

pub(super) fn check<'a>(
    usages: impl Iterator<Item = &'a Usage>,
    index: &FxHashMap<Span, String>,
    sink: &LocalSink,
) {
    for usage in usages {
        if let Some(message) = index.get(&usage.definition_span) {
            sink.push(diagnostics::lint::deprecated_api(
                &usage.usage_span,
                message,
            ));
        }
    }
}

fn deprecation_message(doc: &str) -> Option<String> {
    if !doc.contains("Deprecated:") {
        return None;
    }

    let mut paragraph = doc
        .lines()
        .map(str::trim)
        .skip_while(|line| !line.starts_with("Deprecated:"))
        .take_while(|line| !line.is_empty());

    let mut message = paragraph
        .next()?
        .trim_start_matches("Deprecated:")
        .trim()
        .to_string();
    for line in paragraph {
        message.push(' ');
        message.push_str(line);
    }

    if message.is_empty() {
        return None;
    }

    let mut chars = message.chars();
    let capitalized = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => message,
    };
    Some(capitalized)
}
