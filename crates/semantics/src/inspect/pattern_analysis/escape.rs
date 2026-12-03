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
