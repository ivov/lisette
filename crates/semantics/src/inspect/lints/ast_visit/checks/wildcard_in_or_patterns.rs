use crate::inspect::walk::FileVisitState;
use diagnostics::Fix;
use diagnostics::lint;
use syntax::ast::{Pattern, collect_pattern_bindings};

pub(crate) fn check(pattern: &Pattern, state: &FileVisitState) {
    let Pattern::Or { patterns, span } = pattern else {
        return;
    };

    if patterns.len() < 2
        || !patterns
            .iter()
            .any(|p| matches!(p, Pattern::WildCard { .. }))
    {
        return;
    }

    if patterns
        .iter()
        .any(|p| !collect_pattern_bindings(p).is_empty())
    {
        return;
    }

    state
        .sink
        .push(lint::wildcard_in_or_patterns(span).fix(Fix::replace_with(*span, "_")));
}
