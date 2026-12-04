use crate::model::facts::Selections;
use crate::model::store::Store;
use rustc_hash::FxHashMap;
use std::borrow::Cow;
use syntax::ast::{Expression, Literal, Span};
use syntax::lex::{rune_codepoint, string_bytes};
use syntax::program::{CallOperation, NativeTypeKind};

use crate::inspect::walk::FileVisitState;

pub(super) fn check(expression: &Expression, state: &FileVisitState) {
    let Some(entries) = map_from_call_entries(expression, state.store, state.facts.selections())
    else {
        return;
    };

    let mut seen: FxHashMap<LiteralKey, Span> = FxHashMap::default();
    for entry in entries {
        let Some(Expression::Literal { literal, span, .. }) =
            entry_key(entry).map(Expression::unwrap_parens)
        else {
            continue;
        };
        let Some(key) = literal_key(literal) else {
            continue;
        };
        let first = *seen.entry(key).or_insert(*span);
        if first != *span {
            state
                .sink
                .push(diagnostics::infer::duplicate_map_keys(first, *span));
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
enum LiteralKey<'a> {
    Boolean(bool),
    Integer(u64),
    Rune(u32),
    Text(Cow<'a, [u8]>),
}

fn map_from_call_entries<'e>(
    expression: &'e Expression,
    store: &Store,
    selections: &Selections,
) -> Option<&'e [Expression]> {
    let Expression::Call {
        expression: callee,
        args,
        spread: None,
        ty,
        ..
    } = expression
    else {
        return None;
    };
    if !matches!(
        selections.call_operation(expression),
        Some(CallOperation::Native {
            kind: NativeTypeKind::Map,
            ..
        })
    ) {
        return None;
    }

    let Expression::Identifier { value, .. } = callee.unwrap_parens() else {
        return None;
    };
    if value != "Map.from" || !store.unaliased(ty).is_map() {
        return None;
    }

    let [argument] = args.as_slice() else {
        return None;
    };
    let Expression::Literal {
        literal: Literal::Slice(entries),
        ..
    } = argument.unwrap_parens()
    else {
        return None;
    };

    entries
        .iter()
        .all(|entry| entry_key(entry).is_some())
        .then_some(entries.as_slice())
}

fn entry_key(entry: &Expression) -> Option<&Expression> {
    let Expression::Tuple { elements, .. } = entry.unwrap_parens() else {
        return None;
    };
    let [key, _value] = elements.as_slice() else {
        return None;
    };
    Some(key)
}

fn literal_key(literal: &Literal) -> Option<LiteralKey<'_>> {
    match literal {
        Literal::Boolean(value) => Some(LiteralKey::Boolean(*value)),
        Literal::Integer { value, .. } => Some(LiteralKey::Integer(*value)),
        Literal::Char(text) => rune_codepoint(text).map(LiteralKey::Rune),
        Literal::String { value, raw } => string_bytes(value, *raw).map(LiteralKey::Text),
        _ => None,
    }
}
