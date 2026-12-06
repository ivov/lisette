use crate::{Lint, LisetteDiagnostic};
use syntax::ast::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternIssueKind {
    RedundantLetElse,
    RedundantLetAssert,
    RedundantIfLet,
    UnreachableIfLetElse,
    RedundantIfLetElse,
}

pub fn pattern_issue(span: &Span, kind: PatternIssueKind) -> LisetteDiagnostic {
    let (code, message, label, help) = match kind {
        PatternIssueKind::RedundantLetElse => (
            Lint::redundant_let_else,
            "Redundant `else` in `let...else`",
            "always matches",
            "Remove the `else` block since the pattern cannot fail",
        ),
        PatternIssueKind::RedundantLetAssert => (
            Lint::redundant_let_assert,
            "Redundant `assert` in `let assert`",
            "always matches",
            "Use a plain `let` since the pattern cannot fail",
        ),
        PatternIssueKind::RedundantIfLet => (
            Lint::redundant_if_let,
            "Redundant `if let` pattern",
            "always matches",
            "Use `let` instead of `if let` since the pattern cannot fail",
        ),
        PatternIssueKind::UnreachableIfLetElse => (
            Lint::unreachable_if_let_else,
            "Unreachable `else` branch",
            "this branch can never execute",
            "Remove the `else` branch since the pattern always matches",
        ),
        PatternIssueKind::RedundantIfLetElse => (
            Lint::redundant_if_let_else,
            "Redundant `else` branch",
            "this branch does nothing",
            "Remove the `else` branch",
        ),
    };

    LisetteDiagnostic::info(message)
        .lint(code)
        .label(span, label)
        .help(help)
}

pub fn collapsible_match(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Collapsible `match`")
        .lint(Lint::collapsible_match)
        .label(span, "can be merged into the outer arm")
        .help("Move the inner pattern into the outer arm's pattern to remove a level of nesting")
}

pub fn identical_match_arms(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Identical match arms")
        .lint(Lint::identical_match_arms)
        .label(span, "every arm is identical")
        .help("All `match` arms resolve to the same value. Did you mean for the arms to differ?")
}

pub fn duplicate_match_arms(span: &Span, earlier: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Duplicate match arm")
        .lint(Lint::duplicate_match_arms)
        .label(span, "same body as an earlier arm")
        .help(format!("Merge this arm into the `{earlier}` arm with `|`"))
}

pub fn redundant_guards(span: &Span, binding: &str, literal: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant guard")
        .lint(Lint::redundant_guards)
        .label(span, "the pattern can test this directly")
        .help(format!(
            "Replace `{binding}` with `{literal}` in the pattern and drop the guard"
        ))
}

pub fn wildcard_in_or_patterns(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Wildcard in or-pattern")
        .lint(Lint::wildcard_in_or_patterns)
        .label(span, "can be just `_`")
        .help("Replace the or-pattern with `_`. The `_` alternative already matches everything")
}

pub fn unnecessary_bool(span: &Span, consequence_is_true: bool) -> LisetteDiagnostic {
    let help = if consequence_is_true {
        "Replace this `if... else` with the condition itself"
    } else {
        "Replace this `if... else` with the negated condition"
    };

    LisetteDiagnostic::info("Unnecessary boolean if-else")
        .lint(Lint::unnecessary_bool)
        .label(span, "can be simpler")
        .help(help)
}

pub fn redundant_pattern_matching(span: &Span, predicate: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant pattern matching")
        .lint(Lint::redundant_pattern_matching)
        .label(span, "can be simpler")
        .help(format!("Replace this `match` with `.{predicate}()`"))
}

pub fn unnecessary_match(span: &Span, subject: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary `match`")
        .lint(Lint::unnecessary_match)
        .label(span, "unnecessary")
        .help(format!(
            "Replace this `match` with `{subject}`. Every arm rebuilds the subject unchanged"
        ))
}

pub fn empty_match_arm(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Empty match arm")
        .lint(Lint::empty_match_arm)
        .label(span, "forgotten stub?")
        .help("Return `()` to indicate an intentional no-op in a match arm")
}

pub fn match_on_literal(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Ineffective match")
        .lint(Lint::match_on_literal)
        .label(span, "already known")
        .help(
            "Matching on a literal is ineffective, because this always succeeds. Did you mean to match on a variable?",
        )
}

pub fn match_as_if_let(span: &Span, pattern_suggestion: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("`match` reducible to `if let`")
        .lint(Lint::match_as_if_let)
        .label(span, "can be simpler")
        .help(format!(
            "Replace this `match` with `if let {} = value {{ ... }}`",
            pattern_suggestion
        ))
}

pub fn equatable_if_let(span: &Span, pattern: &str, subject: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("`if let` used as an equality check")
        .lint(Lint::equatable_if_let)
        .label(span, "can be `==`")
        .help(format!(
            "The pattern binds nothing, so replace `if let {pattern} = {subject}` with `{subject} == {pattern}`",
        ))
}

pub fn single_arm_select(span: &Span, receive: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Single-arm `select`")
        .lint(Lint::single_arm_select)
        .label(span, "waits on a single operation")
        .help(format!(
            "Use `match {receive} {{ ... }}` directly. A `select` with one arm makes no choice between channel operations"
        ))
}

pub fn match_on_bool(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Match on boolean")
        .lint(Lint::match_on_bool)
        .label(span, "should be `if`")
        .help("A `match` on a boolean is better written as an `if` expression")
}

pub fn match_single_binding(span: &Span, binding: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Ineffective match")
        .lint(Lint::match_single_binding)
        .label(span, "should be `let`")
        .help(format!(
            "Use `let {} = value`. A match with a single binding is ineffective.",
            binding
        ))
}

pub fn rest_only_pattern(span: &Span, help: impl Into<String>) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Ineffective pattern")
        .lint(Lint::rest_only_pattern)
        .label(span, "always matches")
        .help(help)
}
