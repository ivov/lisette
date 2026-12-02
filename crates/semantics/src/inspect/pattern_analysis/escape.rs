use std::borrow::Cow;
use syntax::ast::Literal;
use syntax::lex::{rune_codepoint, string_bytes};

pub(super) fn runtime_bytes(literal: &Literal) -> Option<Cow<'_, [u8]>> {
    if let Literal::String { value, raw } = literal {
        string_bytes(value, *raw)
    } else {
        None
    }
}

fn integer_value(literal: &Literal) -> Option<u64> {
    match literal {
        Literal::Integer { value, .. } => Some(*value),
        Literal::Char(text) => rune_codepoint(text).map(u64::from),
        _ => None,
    }
}

pub(super) fn equals_target(
    candidate: &Literal,
    target: &Literal,
    target_bytes: Option<&[u8]>,
) -> bool {
    if let (Some(candidate_integer), Some(target_integer)) =
        (integer_value(candidate), integer_value(target))
    {
        return candidate_integer == target_integer;
    }
    if let Literal::String {
        value: candidate_value,
        raw: candidate_raw,
    } = candidate
        && let Literal::String {
            value: target_value,
            raw: target_raw,
        } = target
    {
        if candidate_raw == target_raw && candidate_value == target_value {
            return true;
        }
        if let Some(target_bytes) = target_bytes
            && let Some(candidate_bytes) = string_bytes(candidate_value, *candidate_raw)
        {
            return candidate_bytes.as_ref() == target_bytes;
        }
    }
    candidate == target
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string_literal(value: &str) -> Literal {
        Literal::String {
            value: value.to_string(),
            raw: false,
        }
    }

    fn raw_string_literal(value: &str) -> Literal {
        Literal::String {
            value: value.to_string(),
            raw: true,
        }
    }

    fn equal(a: &Literal, b: &Literal) -> bool {
        equals_target(a, b, runtime_bytes(b).as_deref())
    }

    #[test]
    fn raw_and_escaped_with_same_runtime_value_are_equal() {
        assert!(equal(
            &raw_string_literal("a\\nb"),
            &string_literal("a\\\\nb")
        ));
    }

    #[test]
    fn unicode_escape_equals_literal_char() {
        assert!(equal(&string_literal("A"), &string_literal("\\u{0041}")));
    }

    #[test]
    fn hex_escape_equals_literal_char() {
        assert!(equal(&string_literal("A"), &string_literal("\\x41")));
    }

    #[test]
    fn octal_escape_equals_literal_char() {
        assert!(equal(&string_literal("A"), &string_literal("\\101")));
    }

    #[test]
    fn capital_unicode_escape_equals_literal_char() {
        assert!(equal(&string_literal("A"), &string_literal("\\U00000041")));
        assert!(!equal(
            &string_literal("\\\\U00000041"),
            &string_literal("\\U00000041")
        ));
    }

    #[test]
    fn newline_spellings_are_equal() {
        assert!(equal(&string_literal("\\n"), &string_literal("\\u{000A}")));
        assert!(equal(&string_literal("\\n"), &string_literal("\\x0A")));
        assert!(equal(&string_literal("\\n"), &string_literal("\\012")));
    }

    #[test]
    fn distinct_strings_are_not_equal() {
        assert!(!equal(&string_literal("a"), &string_literal("b")));
        assert!(!equal(&string_literal("\\n"), &string_literal("n")));
    }

    #[test]
    fn unicode_escape_for_multibyte_codepoint() {
        assert!(equal(
            &string_literal("\u{1F600}"),
            &string_literal("\\u{1F600}")
        ));
    }

    #[test]
    fn identical_source_short_circuits() {
        let a = string_literal("hello");
        let b = string_literal("hello");
        assert!(equals_target(&a, &b, None));
    }

    fn integer(value: u64, text: Option<&str>) -> Literal {
        Literal::Integer {
            value,
            text: text.map(str::to_string),
        }
    }

    fn char_literal(text: &str) -> Literal {
        Literal::Char(text.to_string())
    }

    #[test]
    fn integer_spellings_with_same_value_are_equal() {
        assert!(equal(&integer(1, None), &integer(1, Some("0x1"))));
        assert!(equal(&integer(1, Some("0b1")), &integer(1, Some("0o1"))));
        assert!(!equal(&integer(1, None), &integer(2, Some("0x2"))));
    }

    #[test]
    fn negative_spellings_with_same_value_are_equal() {
        let minus_one = 1u64.wrapping_neg();
        assert!(equal(
            &integer(minus_one, Some("-1")),
            &integer(minus_one, Some("-0x1"))
        ));
        assert!(!equal(&integer(minus_one, Some("-1")), &integer(1, None)));
    }

    #[test]
    fn char_equals_integer_with_its_codepoint() {
        assert!(equal(&char_literal("a"), &integer(97, None)));
        assert!(equal(&integer(97, None), &char_literal("a")));
        assert!(!equal(&char_literal("b"), &integer(97, None)));
    }

    #[test]
    fn char_spellings_with_same_codepoint_are_equal() {
        assert!(equal(&char_literal("a"), &char_literal("\\x61")));
        assert!(equal(&char_literal("\\n"), &char_literal("\\u{000A}")));
        assert!(equal(&char_literal("\\n"), &char_literal("\\012")));
        assert!(!equal(&char_literal("a"), &char_literal("b")));
    }

    #[test]
    fn integer_and_string_are_not_equal() {
        assert!(!equal(&integer(1, None), &string_literal("1")));
    }
}
