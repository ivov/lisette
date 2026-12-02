use crate::inspect::walk::FileVisitState;
use syntax::ast::Expression;
use syntax::casing::to_snake_case;

pub(crate) fn check_enum_variant_names(expression: &Expression, state: &FileVisitState) {
    if state.is_typedef_file() {
        return;
    }

    let Expression::Enum {
        name,
        name_span,
        variants,
        ..
    } = expression
    else {
        return;
    };

    if variants.len() < 2 {
        return;
    }

    let enum_words = snake_words(name);
    if enum_words.is_empty() {
        return;
    }

    let variant_words: Vec<Vec<String>> = variants.iter().map(|v| snake_words(&v.name)).collect();

    let is_prefix = variant_words
        .iter()
        .all(|words| words.len() > enum_words.len() && words[..enum_words.len()] == enum_words[..]);

    let is_suffix = !is_prefix
        && variant_words.iter().all(|words| {
            words.len() > enum_words.len()
                && words[words.len() - enum_words.len()..] == enum_words[..]
        });

    if !is_prefix && !is_suffix {
        return;
    }

    let enum_name_char_count: usize = enum_words.iter().map(|word| word.chars().count()).sum();
    let first_variant_name = variants[0].name.as_str();
    let first_variant_char_count = first_variant_name.chars().count();
    let first_variant_renamed: String = if is_prefix {
        first_variant_name
            .chars()
            .skip(enum_name_char_count)
            .collect()
    } else {
        first_variant_name
            .chars()
            .take(first_variant_char_count - enum_name_char_count)
            .collect()
    };

    state.sink.push(diagnostics::lint::enum_variant_names(
        name_span,
        name,
        is_prefix,
        first_variant_name,
        &first_variant_renamed,
    ));
}

fn snake_words(name: &str) -> Vec<String> {
    to_snake_case(name)
        .split('_')
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}
