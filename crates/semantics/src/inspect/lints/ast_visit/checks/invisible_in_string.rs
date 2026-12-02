use crate::inspect::walk::FileVisitState;
use syntax::ast::{Expression, FormatStringPart, Literal, Pattern};

pub(crate) fn check_invisible_in_string_expression(
    expression: &Expression,
    state: &FileVisitState,
) {
    let Expression::Literal { literal, span, .. } = expression else {
        return;
    };
    let found = match literal {
        Literal::String { value, .. } => first_invisible(value),
        Literal::FormatString(parts) => parts.iter().find_map(|part| match part {
            FormatStringPart::Text(text) => first_invisible(text),
            FormatStringPart::Expression(_) => None,
        }),
        _ => None,
    };
    if let Some((codepoint, name, is_bidi)) = found {
        state.sink.push(diagnostics::lint::invisible_in_string(
            span, codepoint, name, is_bidi,
        ));
    }
}

pub(crate) fn check_invisible_in_string_pattern(pattern: &Pattern, state: &FileVisitState) {
    let Pattern::Literal {
        literal: Literal::String { value, .. },
        span,
        ..
    } = pattern
    else {
        return;
    };
    if let Some((codepoint, name, is_bidi)) = first_invisible(value) {
        state.sink.push(diagnostics::lint::invisible_in_string(
            span, codepoint, name, is_bidi,
        ));
    }
}

fn first_invisible(text: &str) -> Option<(u32, &'static str, bool)> {
    let mut previous: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\u{200D}' {
            let next = chars.peek().copied();
            if previous.is_some_and(is_emoji) && next.is_some_and(is_emoji) {
                previous = Some(character);
                continue;
            }
        }
        if let Some((name, is_bidi)) = classify_invisible(character) {
            return Some((character as u32, name, is_bidi));
        }
        previous = Some(character);
    }
    None
}

fn is_emoji(character: char) -> bool {
    matches!(character as u32,
        0x1F300..=0x1FAFF
            | 0x2600..=0x27BF
            | 0x1F1E6..=0x1F1FF
            | 0xFE0F)
}

fn classify_invisible(character: char) -> Option<(&'static str, bool)> {
    match character {
        '\u{00A0}' => Some(("no-break space", false)),
        '\u{200B}' => Some(("zero-width space", false)),
        '\u{200C}' => Some(("zero-width non-joiner", false)),
        '\u{200D}' => Some(("zero-width joiner", false)),
        '\u{202A}' => Some(("left-to-right embedding", true)),
        '\u{202B}' => Some(("right-to-left embedding", true)),
        '\u{202C}' => Some(("pop directional formatting", true)),
        '\u{202D}' => Some(("left-to-right override", true)),
        '\u{202E}' => Some(("right-to-left override", true)),
        '\u{2066}' => Some(("left-to-right isolate", true)),
        '\u{2067}' => Some(("right-to-left isolate", true)),
        '\u{2068}' => Some(("first strong isolate", true)),
        '\u{2069}' => Some(("pop directional isolate", true)),
        '\u{FEFF}' => Some(("zero-width no-break space", false)),
        _ => None,
    }
}
