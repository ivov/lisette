pub fn to_pascal_case(text: &str) -> String {
    let mut result = String::new();
    let mut capitalize_next = true;
    for character in text.chars() {
        if character == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            result.push(character.to_ascii_uppercase());
            capitalize_next = false;
        } else {
            result.push(character);
        }
    }
    result
}

pub fn to_snake_case(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }

    let chars: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len() + 4);

    for (index, &character) in chars.iter().enumerate() {
        if character == '_' {
            result.push('_');
            continue;
        }

        if character.is_uppercase() {
            let previous_upper = index > 0 && chars[index - 1].is_uppercase();
            let next_lower = index + 1 < chars.len() && chars[index + 1].is_lowercase();

            if (index > 0 && !previous_upper) || (index > 1 && previous_upper && next_lower) {
                result.push('_');
            }

            result.push(character.to_ascii_lowercase());
        } else {
            result.push(character);
        }
    }

    result
}

pub fn to_screaming_snake_case(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut result = String::with_capacity(text.len() + 4);
    for (index, &byte) in bytes.iter().enumerate() {
        if byte.is_ascii_uppercase() && index > 0 && bytes[index - 1].is_ascii_lowercase() {
            result.push('_');
        }
        result.push(byte.to_ascii_uppercase() as char);
    }
    result
}

pub fn is_snake_case(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let text = text.strip_prefix('_').unwrap_or(text);
    text.chars()
        .all(|character| character.is_lowercase() || character.is_ascii_digit() || character == '_')
}

pub fn is_screaming_snake_case(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let text = text.strip_prefix('_').unwrap_or(text);
    text.chars()
        .all(|character| character.is_uppercase() || character.is_ascii_digit() || character == '_')
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

pub fn snake_to_camel(text: &str) -> String {
    let camel: String = text.split('_').map(capitalize_first).collect();
    if camel.is_empty() || camel.starts_with(char::is_uppercase) {
        camel
    } else {
        format!("X{}", camel)
    }
}

fn split_underscore_prefix(text: &str) -> (&str, &str) {
    text.split_at(text.len() - text.trim_start_matches('_').len())
}

fn camel_segment(segment: &str) -> String {
    if segment.chars().any(char::is_lowercase) {
        return capitalize_first(segment);
    }
    let mut chars = segment.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect(),
    }
}

pub fn screaming_snake_to_camel(text: &str) -> String {
    let (prefix, rest) = split_underscore_prefix(text);
    let converted: String = rest.split('_').map(camel_segment).collect();
    format!("{}{}", prefix, converted)
}

pub fn to_lower_camel_case(text: &str) -> String {
    let (prefix, rest) = split_underscore_prefix(text);
    let camel = snake_to_lower_camel(rest);
    let mut chars = camel.chars();
    match chars.next() {
        Some(first) => format!("{prefix}{}{}", first.to_lowercase(), chars.as_str()),
        None => prefix.to_string(),
    }
}

pub fn snake_to_lower_camel(text: &str) -> String {
    let (prefix, rest) = split_underscore_prefix(text);
    let mut segments = rest.split('_');
    let mut out = String::from(prefix);
    if let Some(first) = segments.next() {
        out.push_str(first);
    }
    for segment in segments {
        out.push_str(&capitalize_first(segment));
    }
    out
}
