use crate::inspect::walk::FileVisitState;
use diagnostics::{Edit, Fix};
use syntax::ast::{Pattern, RestPattern};

pub(crate) fn check_rest_only_pattern(pattern: &Pattern, state: &FileVisitState) {
    if let Pattern::Or { patterns, .. } = pattern {
        for alternative in patterns {
            check_rest_only_pattern(alternative, state);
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
            diagnostics::lint::rest_only_pattern(span, help).with_fix(Fix::new(
                format!("Replace with `{replacement}`"),
                Edit::replacement(*span, replacement),
            )),
        );
    }
}
