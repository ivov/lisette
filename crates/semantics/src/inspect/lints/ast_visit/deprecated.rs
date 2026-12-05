use diagnostics::LocalSink;
use rustc_hash::FxHashMap;
use syntax::ast::Span;

use crate::model::facts::Usage;
use crate::model::store::Store;

pub(super) fn deprecation_messages_by_span(store: &Store) -> FxHashMap<Span, String> {
    let mut index = FxHashMap::default();
    let definitions = store
        .packages()
        .values()
        .flat_map(|package| package.definitions.iter());
    for (symbol, definition) in definitions {
        if definition.ty.body.is_function()
            && let (Some(name_span), Some(doc)) = (definition.name_span, &definition.doc)
            && let Some(message) = deprecation_message(doc, symbol.last_segment())
        {
            index.insert(name_span, message);
        }

        let methods = definition
            .methods()
            .into_iter()
            .flat_map(|methods| methods.iter());
        for (name, method) in methods {
            if let (Some(name_span), Some(doc)) = (method.name_span, &method.doc)
                && let Some(message) = deprecation_message(doc, name)
            {
                index.insert(name_span, message);
            }
        }
    }
    index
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

fn deprecation_message(doc: &str, name: &str) -> Option<String> {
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

    let message = mark_code(&message, name);
    let mut chars = message.chars();
    let capitalized = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => message,
    };
    Some(capitalized)
}

fn mark_code(message: &str, name: &str) -> String {
    let mut sentence_start = true;
    let words: Vec<String> = message
        .split(' ')
        .map(|word| {
            let start = word
                .find(|c: char| c.is_alphanumeric() || c == '[')
                .unwrap_or(word.len());
            let end = word[start..]
                .rfind(|c: char| c.is_alphanumeric() || c == ']')
                .map_or(start, |index| start + index + 1);
            let (prefix, core, suffix) = (&word[..start], &word[start..end], &word[end..]);
            let link = core
                .strip_prefix('[')
                .and_then(|core| core.strip_suffix(']'));
            let is_own_name =
                core == name && name.starts_with(char::is_uppercase) && !sentence_start;
            let is_code = is_go_name(core) || is_own_name;
            sentence_start = suffix.ends_with(['.', ':']);
            match link.or(is_code.then_some(core)) {
                Some(code) if !word.contains('`') => format!("{prefix}`{code}`{suffix}"),
                _ => word.to_string(),
            }
        })
        .collect();
    words.join(" ")
}

fn is_go_name(word: &str) -> bool {
    let made_of = |part: &str, extra: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || extra.contains(c))
    };
    if let Some((host, _)) = word.split_once('/') {
        return host.contains('.') && word.split('/').all(|part| made_of(part, "._-"));
    }
    word.split_once('.').is_some_and(|(package, members)| {
        made_of(package, "")
            && !package.contains(char::is_uppercase)
            && members.starts_with(char::is_uppercase)
            && members.split('.').all(|part| made_of(part, "_"))
    })
}
