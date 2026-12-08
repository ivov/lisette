use crate::inspect::walk::{ClaimKind, FileVisitState};
use diagnostics::lint;
use diagnostics::{Fix, LisetteDiagnostic};
use syntax::ast::{Pattern, RestPattern, Span};
use syntax::casing::to_snake_case;

pub(crate) fn check(pattern: &Pattern, state: &mut FileVisitState) {
    if let Pattern::AsBinding {
        pattern: inner,
        name,
        span,
        ..
    } = pattern
    {
        let Some(rest) = rest_only(inner) else {
            return;
        };
        state.claim(ClaimKind::RestOnlyPattern, inner.get_span());
        if let RestPattern::Bind {
            name: rest_name, ..
        } = rest
        {
            let help = format!("`{rest_name}` and `{name}` bind the same value. Keep one name");
            state.sink.push(lint::rest_only_pattern(span, help));
            return;
        }
        let help = format!("Use `{name}` instead");
        state.sink.push(lint_with_fix(*span, help, name));
        return;
    }

    let Some(rest) = rest_only(pattern) else {
        return;
    };
    let span = pattern.get_span();
    if state.is_claimed(ClaimKind::RestOnlyPattern, &span) {
        return;
    }
    let replacement = match rest {
        RestPattern::Bind { name, .. } => name.as_str(),
        _ => "_",
    };
    let suggested = if replacement.starts_with(char::is_uppercase) {
        to_snake_case(replacement)
    } else {
        replacement.to_string()
    };
    let help = format!("Use `let {suggested}` instead");
    state.sink.push(lint_with_fix(span, help, replacement));
}

fn lint_with_fix(span: Span, help: String, replacement: &str) -> LisetteDiagnostic {
    let diagnostic = lint::rest_only_pattern(&span, help);
    if replacement.starts_with(char::is_uppercase) {
        return diagnostic;
    }
    diagnostic.fix(Fix::replace_with(span, replacement.to_string()))
}

fn rest_only(pattern: &Pattern) -> Option<&RestPattern> {
    match pattern {
        Pattern::Slice { prefix, rest, .. } if prefix.is_empty() && rest.is_present() => Some(rest),
        _ => None,
    }
}
