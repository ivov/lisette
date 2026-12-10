use crate::inspect::walk::{ClaimKind, FileVisitState};
use diagnostics::lint;
use diagnostics::{Fix, LisetteDiagnostic};
use syntax::ast::{Expression, LetMode, Pattern, RestPattern, Span};
use syntax::casing::to_snake_case;

pub(crate) fn check_let(expression: &Expression, state: &mut FileVisitState) {
    let Expression::Let {
        binding,
        mode: LetMode::Plain,
        ..
    } = expression
    else {
        return;
    };
    if report(&binding.pattern, state, true) {
        state.claim(ClaimKind::RestOnlyPattern, binding.pattern.get_span());
    }
}

pub(crate) fn check(pattern: &Pattern, state: &mut FileVisitState) {
    if state.is_claimed(ClaimKind::RestOnlyPattern, &pattern.get_span()) {
        return;
    }
    report(pattern, state, false);
}

fn report(pattern: &Pattern, state: &mut FileVisitState, in_let: bool) -> bool {
    if let Pattern::AsBinding {
        pattern: inner,
        name,
        span,
        ..
    } = pattern
    {
        let Some(rest) = rest_only(inner) else {
            return false;
        };
        state.claim(ClaimKind::RestOnlyPattern, inner.get_span());
        if let RestPattern::Bind {
            name: rest_name, ..
        } = rest
        {
            let help = format!("`{rest_name}` and `{name}` bind the same value. Keep one name");
            state.sink.push(lint::rest_only_pattern(span, help));
            return true;
        }
        state
            .sink
            .push(lint_with_fix(*span, suggestion(name, in_let), name));
        return true;
    }

    let Some(rest) = rest_only(pattern) else {
        return false;
    };
    let span = pattern.get_span();
    if state.is_claimed(ClaimKind::RestOnlyPattern, &span) {
        return false;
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
    state.sink.push(lint_with_fix(
        span,
        suggestion(&suggested, in_let),
        replacement,
    ));
    true
}

fn suggestion(name: &str, in_let: bool) -> String {
    if in_let {
        format!("Use `let {name} = ...` instead")
    } else {
        format!("Use `{name}` instead")
    }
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
