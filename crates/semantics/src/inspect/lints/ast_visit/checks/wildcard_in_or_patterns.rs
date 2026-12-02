use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Pattern, collect_pattern_bindings};

pub(crate) fn check_wildcard_in_or_patterns(pattern: &Pattern, state: &FileVisitState) {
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

    state.sink.push(
        diagnostics::lint::wildcard_in_or_patterns(span)
            .with_fix(Fix::new("Replace with `_`", Edit::replacement(*span, "_"))),
    );
}
