use syntax::ast::{BindingId, Pattern, RestPattern, Span};
use syntax::types::Type;

use crate::protocol::position::offset_in_span;
use crate::workspace::snapshot::AnalysisSnapshot;

pub(crate) fn pattern_type_at(
    snapshot: &AnalysisSnapshot,
    pattern: &Pattern,
    offset: u32,
) -> Option<(Type, Span)> {
    if !offset_in_span(offset, &pattern.get_span()) {
        return None;
    }
    let nested = match pattern {
        Pattern::Tuple { elements, .. }
        | Pattern::EnumVariant {
            fields: elements, ..
        } => elements
            .iter()
            .find_map(|element| pattern_type_at(snapshot, element, offset)),
        Pattern::Or { patterns, .. } => patterns
            .iter()
            .find_map(|alternative| pattern_type_at(snapshot, alternative, offset)),
        Pattern::Struct { fields, .. } => fields
            .iter()
            .find_map(|field| pattern_type_at(snapshot, &field.value, offset)),
        Pattern::Slice { prefix, rest, .. } => prefix
            .iter()
            .find_map(|element| pattern_type_at(snapshot, element, offset))
            .or_else(|| match rest {
                RestPattern::Bind {
                    span,
                    binding: Some(id),
                    ..
                } if offset_in_span(offset, span) => binding_type(snapshot, *id),
                _ => None,
            }),
        Pattern::AsBinding {
            pattern: inner,
            name_span,
            binding,
            ..
        } => {
            if offset_in_span(offset, name_span) {
                binding.and_then(|id| binding_type(snapshot, id))
            } else {
                pattern_type_at(snapshot, inner, offset)
            }
        }
        Pattern::Identifier { binding, .. } => binding.and_then(|id| binding_type(snapshot, id)),
        Pattern::WildCard { ty, span } => Some((ty.clone(), *span)),
        Pattern::Literal { .. } | Pattern::Unit { .. } => None,
    };
    nested.or_else(|| pattern.get_type().map(|ty| (ty, pattern.get_span())))
}

pub(crate) fn binding_type(snapshot: &AnalysisSnapshot, id: BindingId) -> Option<(Type, Span)> {
    snapshot
        .bindings()
        .get(&id)
        .map(|binding| (binding.ty.clone(), binding.span))
}
