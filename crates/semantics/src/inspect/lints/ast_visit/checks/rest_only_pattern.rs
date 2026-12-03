use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use syntax::ast::{Pattern, RestPattern};

pub(crate) fn check(pattern: &Pattern, state: &FileVisitState) {
    if let Pattern::Or { patterns, .. } = pattern {
        for alternative in patterns {
            check(alternative, state);
        }
        return;
    }

    if let Pattern::Slice {
        prefix, rest, span, ..
    } = pattern
        && prefix.is_empty()
        && !matches!(rest, RestPattern::Absent)
    {
        let replacement = match rest {
            RestPattern::Bind { name, .. } => name.to_string(),
            _ => "_".to_string(),
        };
        let help = format!("Use `let {replacement}` instead");

        state.sink.push(
            diagnostics::lint::rest_only_pattern(span, help)
                .with_fix(Fix::replace_with(*span, replacement)),
        );
    }
}
