use crate::infer::find_similar_name;
use crate::{Lint, LisetteDiagnostic};
use syntax::ast::{DeadCodeCause, Span};
use syntax::program::strip_go_prefix;
use syntax::types::SimpleKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    RedundantLetElse,
    RedundantLetAssert,
    RedundantIfLet,
    UnreachableIfLetElse,
    RedundantIfLetElse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnusedExpressionKind {
    Literal,
    Result,
    Option,
    Partial,
    Value,
    SliceGrow,
    SliceReserve,
    Lambda,
    ParameterlessLambda,
}

impl UnusedExpressionKind {
    pub fn lint(&self) -> Lint {
        match self {
            Self::Literal => Lint::unused_literal,
            Self::Result => Lint::unused_result,
            Self::Option => Lint::unused_option,
            Self::Partial => Lint::unused_partial,
            Self::Value
            | Self::SliceGrow
            | Self::SliceReserve
            | Self::Lambda
            | Self::ParameterlessLambda => Lint::unused_value,
        }
    }
}

pub fn unused_variable(span: &Span, name: &str, is_struct_field: bool) -> LisetteDiagnostic {
    let help = if is_struct_field {
        format!(
            "Use this variable or prefix it with an underscore: `{}: _{}`.",
            name, name
        )
    } else {
        format!(
            "Use this variable or prefix it with an underscore: `_{}`.",
            name
        )
    };
    LisetteDiagnostic::warn("Unused variable")
        .with_lint(Lint::unused_variable)
        .with_span_label(span, "never used")
        .with_help(help)
}

pub fn unused_parameter(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused parameter")
        .with_lint(Lint::unused_param)
        .with_span_label(span, "never used")
        .with_help(format!(
            "Use this parameter or prefix it with an underscore: `_{}`.",
            name
        ))
}

pub fn unused_mut(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused `mut`")
        .with_lint(Lint::unnecessary_mut)
        .with_span_label(span, "declared as mutable")
        .with_help("Remove `mut` from the declaration if you do not need to mutate the variable")
}

pub fn written_but_not_read(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Variable assigned but never read")
        .with_lint(Lint::assigned_but_never_read)
        .with_span_label(span, format!("`{}` is assigned but never read", name))
        .with_help(
            "Read the variable after assigning it, or explicitly discard it with `let _ = ...`",
        )
}

pub fn shadowed_capture(
    span: &Span,
    outer_span: &Span,
    name: &str,
    is_parameter: bool,
    is_struct_field: bool,
) -> LisetteDiagnostic {
    let rename = if is_struct_field {
        format!("Rename this binding to `{}: <new name>`", name)
    } else if is_parameter {
        "Rename this parameter".to_string()
    } else {
        "Rename this binding".to_string()
    };
    LisetteDiagnostic::warn("Shadowed capture")
        .with_lint(Lint::shadowed_capture)
        .with_span_primary_label(span, "shadows a binding this lambda could capture")
        .with_span_label(outer_span, "outer binding declared here")
        .with_help(format!(
            "{} so the outer `{}` stays readable inside the lambda",
            rename, name
        ))
}

pub fn dead_code(span: &Span, cause: DeadCodeCause) -> LisetteDiagnostic {
    let (code, msg) = match cause {
        DeadCodeCause::Return => (
            Lint::dead_code_after_return,
            "Unreachable code after return",
        ),
        DeadCodeCause::Break => (Lint::dead_code_after_break, "Unreachable code after break"),
        DeadCodeCause::Continue => (
            Lint::dead_code_after_continue,
            "Unreachable code after continue",
        ),
        DeadCodeCause::DivergingIf => (
            Lint::dead_code_after_diverging_if,
            "Unreachable code after diverging if/else",
        ),
        DeadCodeCause::DivergingMatch => (
            Lint::dead_code_after_diverging_match,
            "Unreachable code after diverging match",
        ),
        DeadCodeCause::InfiniteLoop => (
            Lint::dead_code_after_infinite_loop,
            "Unreachable code after infinite loop",
        ),
        DeadCodeCause::DivergingCall => (
            Lint::dead_code_after_diverging_call,
            "Unreachable code after diverging function call",
        ),
    };
    LisetteDiagnostic::warn(msg)
        .with_lint(code)
        .with_span_label(span, "unreachable from this point onward")
        .with_help("Remove this line and all code after it")
}

pub fn unreachable_partial_err(span: &Span, callee: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unreachable `Partial.Err` pattern")
        .with_lint(Lint::unreachable_partial_err)
        .with_span_label(span, "never matches")
        .with_help(format!(
            "To handle any error, check `.err()`. Go's `{callee}` reports failure as `Partial.Both`"
        ))
}

pub fn pattern_issue(span: &Span, kind: IssueKind) -> LisetteDiagnostic {
    let (code, message, label, help) = match kind {
        IssueKind::RedundantLetElse => (
            Lint::redundant_let_else,
            "Redundant `else` in `let...else`",
            "always matches",
            "Remove the `else` block since the pattern cannot fail",
        ),
        IssueKind::RedundantLetAssert => (
            Lint::redundant_let_assert,
            "Redundant `assert` in `let assert`",
            "always matches",
            "Use a plain `let` since the pattern cannot fail",
        ),
        IssueKind::RedundantIfLet => (
            Lint::redundant_if_let,
            "Redundant `if let` pattern",
            "always matches",
            "Use `let` instead of `if let` since the pattern cannot fail",
        ),
        IssueKind::UnreachableIfLetElse => (
            Lint::unreachable_if_let_else,
            "Unreachable `else` branch",
            "this branch can never execute",
            "Remove the `else` branch since the pattern always matches",
        ),
        IssueKind::RedundantIfLetElse => (
            Lint::redundant_if_let_else,
            "Redundant `else` branch",
            "this branch does nothing",
            "Remove the `else` branch",
        ),
    };

    LisetteDiagnostic::info(message)
        .with_lint(code)
        .with_span_label(span, label)
        .with_help(help)
}

pub fn unused_expression(span: &Span, kind: UnusedExpressionKind) -> LisetteDiagnostic {
    let (code, msg, label, help) = match kind {
        UnusedExpressionKind::Literal => (
            Lint::unused_literal,
            "Unused literal",
            "this literal has no effect",
            "Remove this literal",
        ),
        UnusedExpressionKind::Result => (
            Lint::unused_result,
            "`Result` is silently discarded",
            "failure will go unnoticed",
            "Handle this `Result` with `?` or `match`, or explicitly discard it with `let _ = ...`",
        ),
        UnusedExpressionKind::Option => (
            Lint::unused_option,
            "`Option` is silently discarded",
            "absence will go unnoticed",
            "Handle this `Option` with `?` or `match`, or explicitly discard it with `let _ = ...`",
        ),
        UnusedExpressionKind::Partial => (
            Lint::unused_partial,
            "`Partial` is silently discarded",
            "partial result will go unnoticed",
            "Handle this `Partial` with `match`, or explicitly discard it with `let _ = ...`",
        ),
        UnusedExpressionKind::Value => (
            Lint::unused_value,
            "Unused expression value",
            "this value is discarded",
            "Use the value, or ignore with `let _ = ...`",
        ),
        UnusedExpressionKind::SliceGrow => (
            Lint::unused_value,
            "Unused `append()` output",
            "output is discarded",
            "Assign the output back to grow the slice `let s = s.append(...)` or discard the output with `let _ = s.append(...)`. `append()` outputs a new slice, leaving the original slice intact",
        ),
        UnusedExpressionKind::SliceReserve => (
            Lint::unused_value,
            "Unused `reserve()` output",
            "output is discarded",
            "Assign the output back `let s = s.reserve(...)` or discard the output with `let _ = s.reserve(...)`. `reserve()` outputs a new slice, leaving the original slice intact",
        ),
        UnusedExpressionKind::Lambda => (
            Lint::unused_value,
            "Unused lambda",
            "this lambda is discarded",
            "Call this lambda or store it",
        ),
        UnusedExpressionKind::ParameterlessLambda => (
            Lint::unused_value,
            "Unused lambda",
            "this lambda is discarded",
            "Call this lambda or store it. To continue an expression on the next line, put `||` at the end of the previous line",
        ),
    };
    LisetteDiagnostic::warn(msg)
        .with_lint(code)
        .with_span_label(span, label)
        .with_help(help)
}

pub fn unnecessary_reference(span: &Span, name: Option<&str>) -> LisetteDiagnostic {
    let (label, help) = match name {
        Some(n) => (
            format!("`{}` is already a reference", n),
            format!("Remove the `&` operator from `{}`", n),
        ),
        None => (
            "value is already a reference".to_string(),
            "Remove the `&` operator".to_string(),
        ),
    };
    LisetteDiagnostic::info("Unnecessary `&`")
        .with_lint(Lint::unnecessary_reference)
        .with_span_label(span, label)
        .with_help(help)
}

pub fn unused_type_parameter(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused type parameter")
        .with_lint(Lint::unused_type_param)
        .with_span_label(span, "never used")
        .with_help("Remove the unused type parameter or use it in the signature")
}

pub fn type_param_only_in_bound(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Type parameter only used in bound")
        .with_lint(Lint::type_param_only_in_bound)
        .with_span_label(
            span,
            format!("`{}` is only used inside another parameter's bound", name),
        )
        .with_help("Remove it, or use it in a parameter type, return type, or bound left-hand side")
}

pub fn ineffective_try_block(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Ineffective `try` block")
        .with_lint(Lint::try_block_no_success_path)
        .with_span_label(span, "always propagates")
        .with_help("A `try` block is effective only if the expression may succeed or fail")
}

pub fn append_to_zero_filled(
    make_span: &Span,
    append_span: &Span,
    length: Option<u64>,
    element: &str,
) -> LisetteDiagnostic {
    let append_label = match length {
        Some(n) => format!("`append` adds element {} here", n + 1),
        None => "`append` adds elements after the zeros here".to_string(),
    };
    let help = match length {
        Some(n) => format!(
            "For an empty slice with room for {n}, use `Slice.new<{element}>().reserve({n})`"
        ),
        None => format!(
            "For an empty slice with reserved room, use `Slice.new<{element}>().reserve(n)`"
        ),
    };
    LisetteDiagnostic::warn("Appending to a zero-filled slice")
        .with_lint(Lint::append_to_zero_filled)
        .with_span_label(make_span, "already all zeros")
        .with_span_label(append_span, append_label)
        .with_help(help)
}

pub fn replaceable_with_autofill(span: &Span, kept: &str, struct_name: &str) -> LisetteDiagnostic {
    let example = if kept.is_empty() {
        format!("`{} {{ .. }}`", struct_name)
    } else {
        format!("`{} {{ {}, .. }}`", struct_name, kept)
    };
    LisetteDiagnostic::info("Replaceable with autofill spread")
        .with_lint(Lint::replaceable_with_autofill)
        .with_span_label(span, "has zero-valued fields")
        .with_help(format!(
            "Replace zero-valued fields with autofill spread: {}",
            example
        ))
}

pub fn redundant_field_names(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant field name")
        .with_lint(Lint::redundant_field_names)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace `{name}: {name}` with `{name}`"))
}

pub fn unnecessary_update(span: &Span, base: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary struct update")
        .with_lint(Lint::unnecessary_update)
        .with_span_label(span, "has no effect")
        .with_help(format!("Remove `..{base}`"))
}

pub fn double_negation(span: &Span, is_bool: bool) -> LisetteDiagnostic {
    let (code, msg) = if is_bool {
        (Lint::double_bool_negation, "Double boolean negation")
    } else {
        (Lint::double_int_negation, "Double numeric negation")
    };

    LisetteDiagnostic::warn(msg)
        .with_lint(code)
        .with_span_label(span, "accidental double negation")
        .with_help("Remove one of the negation operators")
}

pub fn negated_equality(span: &Span, is_equal: bool) -> LisetteDiagnostic {
    let (from, to) = if is_equal {
        ("!(a == b)", "a != b")
    } else {
        ("!(a != b)", "a == b")
    };

    LisetteDiagnostic::info("Negated equality comparison")
        .with_lint(Lint::negated_equality)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Rewrite `{from}` as `{to}`"))
}

pub fn tautological_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn("Tautological comparison")
        .with_lint(Lint::self_comparison)
        .with_span_label(span, "comparing to itself")
        .with_help(format!(
            "This condition is always `{}`. Did you mean to compare different values?",
            result
        ))
}

pub fn unsigned_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .with_lint(Lint::unsigned_comparison)
        .with_span_label(span, "an unsigned integer is never negative")
        .with_help(
            "An unsigned integer is never negative, so this comparison always has the same result. Did you mean to compare to a different value?",
        )
}

pub fn type_limit_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .with_lint(Lint::type_limit_comparison)
        .with_span_label(span, "compares against the limit of the value's type")
        .with_help(format!(
            "This compares against the limit of the value's type, so this comparison is always `{result}`. Did you mean to compare to a different value?"
        ))
}

pub fn redundant_comparison(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant comparison")
        .with_lint(Lint::redundant_comparison)
        .with_span_label(span, "already implied by the other comparison")
        .with_help(
            "Drop this comparison, since the expression is equivalent to the other side alone",
        )
}

pub fn double_comparison(span: &Span, combined: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Comparisons can be combined")
        .with_lint(Lint::double_comparison)
        .with_span_label(span, format!("simplify to `{combined}`"))
        .with_help(format!(
            "These two comparisons cover the same operands, so they are equivalent to a single `{combined}`."
        ))
}

pub fn bad_bit_mask(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let (result, clause) = if always_true {
        ("true", "always satisfy")
    } else {
        ("false", "unable to satisfy")
    };

    LisetteDiagnostic::warn("Incompatible bit mask")
        .with_lint(Lint::bad_bit_mask)
        .with_span_label(span, format!("always `{result}`"))
        .with_help(format!(
            "Check the mask or the constant. The mask makes this value {clause} the comparison, so it is always `{result}`."
        ))
}

pub fn ineffective_bit_mask(
    span: &Span,
    mask_operator: &str,
    mask: i128,
    constant: i128,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Ineffective bit mask")
        .with_lint(Lint::ineffective_bit_mask)
        .with_span_label(span, "mask has no effect")
        .with_help(format!(
            "`{mask_operator} {mask}` does not change the result of comparing with `{constant}`, so the mask can be removed."
        ))
}

pub fn equal_operands(span: &Span, note: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Equal operands")
        .with_lint(Lint::equal_operands)
        .with_span_label(span, "identical operands")
        .with_help(format!(
            "Both operands are identical so the result {note}. Did you mean to use different operands?"
        ))
}

pub fn float_comparison(span: &Span, is_equal: bool) -> LisetteDiagnostic {
    let operator = if is_equal { "==" } else { "!=" };

    LisetteDiagnostic::warn("Exact float comparison")
        .with_lint(Lint::float_comparison)
        .with_span_label(span, format!("floats compared with `{operator}`"))
        .with_help(
            "Compare within a tolerance, e.g. `math.Abs(a - b) < c`. Floating-point results are rarely bit-exact, so `==` and `!=` may not behave as intended.",
        )
}

pub fn float_equality_without_abs(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Float equality without `abs`")
        .with_lint(Lint::float_equality_without_abs)
        .with_span_label(span, "difference is not wrapped in `math.Abs`")
        .with_help(
            "Compare the magnitude: `math.Abs(a - b) < c`. `a - b` is negative whenever `a` is below `b`, so this is also `true` when `a` is far below `b`.",
        )
}

pub fn non_negative_comparison(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .with_lint(Lint::non_negative_comparison)
        .with_span_label(span, "a length is never negative")
        .with_help(
            "A length is never negative, so this comparison always has the same result. Did you mean to compare to a different value?",
        )
}

pub fn goos_goarch_comparison(
    span: &Span,
    always_true: bool,
    const_name: &str,
    kind: &str,
    examples: &str,
) -> LisetteDiagnostic {
    let result = if always_true { "true" } else { "false" };

    LisetteDiagnostic::warn(format!("Comparison is always {result}"))
        .with_lint(Lint::goos_goarch_comparison)
        .with_span_label(span, format!("`runtime.{const_name}` never holds this value"))
        .with_help(format!(
            "`runtime.{const_name}` only ever holds a known {kind}, and this is not one. Did you mean a valid value, e.g. {examples}?"
        ))
}

pub fn redundant_operation(span: &Span, always: Option<&str>) -> LisetteDiagnostic {
    match always {
        Some(value) => LisetteDiagnostic::info(format!("Operation always evaluates to `{value}`"))
            .with_lint(Lint::redundant_operation)
            .with_span_label(span, "the other operand cannot change the result")
            .with_help(format!("Simplify this operation to `{value}`")),
        None => LisetteDiagnostic::info("Operation has no effect")
            .with_lint(Lint::redundant_operation)
            .with_span_label(span, "one operand leaves the other unchanged")
            .with_help("Simplify this operation to its other operand"),
    }
}

pub fn unnecessary_min_or_max(span: &Span, op: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `{op}` call"))
        .with_lint(Lint::unnecessary_min_or_max)
        .with_span_label(span, "always returns the same operand")
        .with_help(format!(
            "Replace this `{op}` with the operand it always returns. The call has no effect."
        ))
}

pub fn manual_min_max(span: &Span, op: &str, extreme: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Manual `{op}()`"))
        .with_lint(Lint::manual_min_max)
        .with_span_label(span, format!("can use `{op}()`"))
        .with_help(format!(
            "This `if` returns the {extreme} of its two operands, same as `{op}()`"
        ))
}

pub fn integer_division_to_zero(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Integer division is always `0`")
        .with_lint(Lint::integer_division_to_zero)
        .with_span_label(span, "the numerator is smaller in magnitude")
        .with_help(
            "Dividing these integer literals truncates to `0` because the numerator is smaller in magnitude than the denominator. Did you mean floating-point division?",
        )
}

pub fn verbose_failure_propagation(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Verbose failure propagation")
        .with_lint(Lint::verbose_failure_propagation)
        .with_span_label(span, "re-returns the failure by hand")
        .with_help("Use `?` to propagate the failure concisely")
}

pub fn almost_swapped(span: &Span, first: &str, second: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Variables are not swapped")
        .with_lint(Lint::almost_swapped)
        .with_span_label(span, "does not swap values")
        .with_help(format!(
            "Save one value in a temporary variable first. `{first} = {second}` overwrites `{first}`, so `{second} = {first}` writes `{second}`'s own value back and the original `{first}` is lost"
        ))
}

pub fn self_assignment(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Self-assignment")
        .with_lint(Lint::self_assignment)
        .with_span_label(span, "assigning to itself")
        .with_help("Correct this assignment")
}

pub fn manual_compound_assignment(span: &Span, symbol: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual compound assignment")
        .with_lint(Lint::manual_compound_assignment)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Use the `{symbol}` compound assignment operator"))
}

pub fn misrefactored_compound_assignment(
    span: &Span,
    target: &str,
    compound: &str,
    other: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn(format!("Compound assignment repeats `{target}`"))
        .with_lint(Lint::misrefactored_compound_assignment)
        .with_span_label(span, format!("uses `{target}` twice"))
        .with_help(format!(
            "To apply `{other}` once, write `{target} {compound} {other}`. The `{compound}` operator already includes `{target}`, so naming `{target}` again on the right applies it twice."
        ))
}

pub fn multiply_by_minus_one(span: &Span, operand: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Multiplication by `-1`")
        .with_lint(Lint::multiply_by_minus_one)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Use the negation `-{operand}` instead"))
}

pub fn regexp_in_loop(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Regexp recompiled on every iteration")
        .with_lint(Lint::regexp_in_loop)
        .with_span_label(span, "recompiled")
        .with_help(
            "Compile the pattern once outside the loop and reuse it: `regexp.MustCompile`, or `regexp.Compile` to keep the error",
        )
}

pub fn manual_is_empty(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Length comparison can use `is_empty()`")
        .with_lint(Lint::manual_is_empty)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Simplify to `{replacement}`"))
}

pub fn manual_find(span: &Span, receiver: &str, predicate: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Filtered slice thrown away")
        .with_lint(Lint::manual_find)
        .with_span_label(span, "can use `find`")
        .with_help(format!(
            "Use `{receiver}.find({predicate})` to return the first match directly. `filter(...).get(0)` builds the whole filtered slice"
        ))
}

pub fn manual_extend(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Element-by-element append")
        .with_lint(Lint::manual_extend)
        .with_span_label(span, "can be one append")
        .with_help(format!(
            "Spread the iterated slice to append all of it at once: `{replacement}`. This loop appends one element per iteration, growing the slice each time"
        ))
}

pub fn manual_contains(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `contains`")
        .with_lint(Lint::manual_contains)
        .with_span_label(span, "can be simpler")
        .with_help("Replace `.any(|x| x == value)` with `.contains(value)`")
}

pub fn unnecessary_first_then_check(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("First-element check can use `is_empty()`")
        .with_lint(Lint::unnecessary_first_then_check)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Simplify to `{replacement}`"))
}

pub fn redundant_slice_bounds(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant slice bounds")
        .with_lint(Lint::redundant_slice_bounds)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Simplify to `{replacement}`"))
}

pub fn duplicate_logical_operand(span: &Span, operand_text: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Duplicate logical operand")
        .with_lint(Lint::duplicate_logical_operand)
        .with_span_label(span, "accidental repetition")
        .with_help(format!("Simplify to `{operand_text}`"))
}

pub fn negated_logical_operand(span: &Span, always_true: bool) -> LisetteDiagnostic {
    let (message, label, result, reason) = if always_true {
        (
            "Tautological logical operands",
            "always `true`",
            "true",
            "an operand or its negation always holds",
        )
    } else {
        (
            "Contradictory logical operands",
            "always `false`",
            "false",
            "an operand and its negation cannot both hold",
        )
    };

    LisetteDiagnostic::warn(message)
        .with_lint(Lint::negated_logical_operand)
        .with_span_label(span, label)
        .with_help(format!("Replace with `{result}`, since {reason}"))
}

pub fn bool_literal_comparison(span: &Span, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant comparison to boolean literal")
        .with_lint(Lint::bool_literal_comparison)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Simplify to `{replacement}`"))
}

pub fn loop_runs_once(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Loop runs at most once")
        .with_lint(Lint::loop_runs_once)
        .with_span_label(span, "the body always exits before looping back")
        .with_help(
            "Make the exit conditional, or remove the loop. The body always exits on the first iteration, so the loop never repeats.",
        )
}

pub fn unit_lambda_into_go_interface_result(span: &Span, result: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unit returned to a Go callback")
        .with_lint(Lint::unit_go_callback_result)
        .with_span_label(span, format!("returns `()` where Go expects `{result}`"))
        .with_help(
            "Go gets the unit value `struct{}{}` from this callback, not `nil`. For no command or no value, write `None` in place of the callback where the slot takes an `Option`.",
        )
}

pub fn unnecessary_continue(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary `continue`")
        .with_lint(Lint::unnecessary_continue)
        .with_span_label(span, "redundant")
        .with_help("Remove the `continue`. The loop already continues once its body ends")
}

pub fn unconditional_recursion(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unconditional recursion")
        .with_lint(Lint::unconditional_recursion)
        .with_span_label(span, "recurses on every path")
        .with_help(format!(
            "Add a base case that returns without recursing. `{name}` always calls itself, so it overflows the stack instead of returning"
        ))
}

pub fn unnecessary_return(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary `return`")
        .with_lint(Lint::unnecessary_return)
        .with_span_label(span, "redundant in tail position")
        .with_help("Drop `return` and keep the value. The final expression of a function is its return value")
}

pub fn identical_if_branches(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Identical if-else branches")
        .with_lint(Lint::identical_if_branches)
        .with_span_label(span, "both branches are equivalent")
        .with_help("Remove the `if` and keep a single copy of the branch body")
}

pub fn collapsible_if(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Collapsible `if`")
        .with_lint(Lint::collapsible_if)
        .with_span_label(span, "can be merged into the outer `if`")
        .with_help("Merge this nested `if` into the outer condition with `&&`")
}

pub fn collapsible_match(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Collapsible `match`")
        .with_lint(Lint::collapsible_match)
        .with_span_label(span, "can be merged into the outer arm")
        .with_help(
            "Move the inner pattern into the outer arm's pattern to remove a level of nesting",
        )
}

pub fn collapsible_else_if(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Collapsible `else if`")
        .with_lint(Lint::collapsible_else_if)
        .with_span_label(span, "can join the `else`")
        .with_help("Remove the braces around this `if` and write it as `else if`")
}

pub fn redundant_else(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `else`")
        .with_lint(Lint::redundant_else)
        .with_span_label(span, "unnecessary")
        .with_help(
            "Drop `else` and move its body to follow the `if`. The `if` branch always exits, so the `else` only adds nesting",
        )
}

pub fn unnecessary_bool_assignment(
    span: &Span,
    target: &str,
    condition: &str,
    negate: bool,
) -> LisetteDiagnostic {
    let help = if negate {
        format!("Replace the `if` with `{target} = !({condition})`")
    } else {
        format!("Replace the `if` with `{target} = {condition}`")
    };
    LisetteDiagnostic::info("Unnecessary boolean assignment")
        .with_lint(Lint::unnecessary_bool_assignment)
        .with_span_label(span, "can be simpler")
        .with_help(help)
}

pub fn redundant_closure_call(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant closure call")
        .with_lint(Lint::redundant_closure_call)
        .with_span_label(span, "called immediately")
        .with_help("Drop the `(|| ...)()` wrapper and use its body directly")
}

pub fn single_element_loop(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Loop over a single element")
        .with_lint(Lint::single_element_loop)
        .with_span_label(span, "only one element")
        .with_help("Bind the element with `let` and remove the loop. The loop body runs once")
}

pub fn while_let_loop(span: &Span, pattern: &str, subject: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `while let`")
        .with_lint(Lint::while_let_loop)
        .with_span_label(span, "can be a `while let`")
        .with_help(format!(
            "Replace the `loop` and `match` with `while let {pattern} = {subject}`"
        ))
}

pub fn identical_match_arms(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Identical match arms")
        .with_lint(Lint::identical_match_arms)
        .with_span_label(span, "every arm is identical")
        .with_help(
            "All `match` arms resolve to the same value. Did you mean for the arms to differ?",
        )
}

pub fn duplicate_match_arms(span: &Span, earlier: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Duplicate match arm")
        .with_lint(Lint::duplicate_match_arms)
        .with_span_label(span, "same body as an earlier arm")
        .with_help(format!("Merge this arm into the `{earlier}` arm with `|`"))
}

pub fn redundant_guards(span: &Span, binding: &str, literal: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant guard")
        .with_lint(Lint::redundant_guards)
        .with_span_label(span, "the pattern can test this directly")
        .with_help(format!(
            "Replace `{binding}` with `{literal}` in the pattern and drop the guard"
        ))
}

pub fn wildcard_in_or_patterns(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Wildcard in or-pattern")
        .with_lint(Lint::wildcard_in_or_patterns)
        .with_span_label(span, "can be just `_`")
        .with_help(
            "Replace the or-pattern with `_`. The `_` alternative already matches everything",
        )
}

pub fn unnecessary_bool(span: &Span, consequence_is_true: bool) -> LisetteDiagnostic {
    let help = if consequence_is_true {
        "Replace this `if... else` with the condition itself"
    } else {
        "Replace this `if... else` with the negated condition"
    };

    LisetteDiagnostic::info("Unnecessary boolean if-else")
        .with_lint(Lint::unnecessary_bool)
        .with_span_label(span, "can be simpler")
        .with_help(help)
}

pub fn redundant_pattern_matching(span: &Span, predicate: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant pattern matching")
        .with_lint(Lint::redundant_pattern_matching)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace this `match` with `.{predicate}()`"))
}

pub fn manual_map(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual map")
        .with_lint(Lint::manual_map)
        .with_span_label(span, "can be simpler")
        .with_help("Replace this `match` with `.map(...)`")
}

pub fn manual_unwrap_or(span: &Span, lazy_default: bool) -> LisetteDiagnostic {
    let method = if lazy_default {
        "unwrap_or_else"
    } else {
        "unwrap_or"
    };
    LisetteDiagnostic::info("Manual `unwrap_or`")
        .with_lint(Lint::manual_unwrap_or)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace this `match` with `.{method}(...)`"))
}

pub fn manual_map_or(span: &Span, lazy_default: bool) -> LisetteDiagnostic {
    let replacement = if lazy_default {
        ".map_or_else(...)"
    } else {
        ".map_or(...)"
    };
    LisetteDiagnostic::info("Manual `map_or`")
        .with_lint(Lint::manual_map_or)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace this `match` with `{replacement}`"))
}

pub fn manual_filter(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `filter`")
        .with_lint(Lint::manual_filter)
        .with_span_label(span, "can be simpler")
        .with_help("Replace this `match` with `.filter(...)`")
}

pub fn manual_ok_or(span: &Span, lazy: bool) -> LisetteDiagnostic {
    let method = if lazy { "ok_or_else" } else { "ok_or" };
    LisetteDiagnostic::info("Manual `ok_or`")
        .with_lint(Lint::manual_ok_or)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace this `match` with `.{method}(...)`"))
}

pub fn manual_ok_err(span: &Span, method: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Manual `{method}`"))
        .with_lint(Lint::manual_ok_err)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace this `match` with `.{method}()`"))
}

pub fn unnecessary_match(span: &Span, subject: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary `match`")
        .with_lint(Lint::unnecessary_match)
        .with_span_label(span, "unnecessary")
        .with_help(format!(
            "Replace this `match` with `{subject}`. Every arm rebuilds the subject unchanged"
        ))
}

pub fn map_unwrap_or(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `map_or`")
        .with_lint(Lint::map_unwrap_or)
        .with_span_label(span, "can be simpler")
        .with_help("Replace `.map(f).unwrap_or(d)` with `.map_or(d, f)`")
}

pub fn and_then_instead_of_map(span: &Span, wrapper: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `map`")
        .with_lint(Lint::and_then_instead_of_map)
        .with_span_label(span, "can be simpler")
        .with_help(format!(
            "Replace `.and_then(|x| {wrapper}(y))` with `.map(|x| y)`"
        ))
}

pub fn map_flatten(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `and_then`")
        .with_lint(Lint::map_flatten)
        .with_span_label(span, "can be simpler")
        .with_help("Replace `.map(f).flatten()` with `.and_then(f)`")
}

pub fn map_identity(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `map`")
        .with_lint(Lint::map_identity)
        .with_span_label(span, "does nothing")
        .with_help("Remove `.map(|x| x)`, which returns its input unchanged")
}

pub fn unnecessary_map_on_constructor(
    span: &Span,
    variant: &str,
    method: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `{method}`"))
        .with_lint(Lint::unnecessary_map_on_constructor)
        .with_span_label(span, "can be simpler")
        .with_help(format!(
            "Replace `{variant}(x).{method}(f)` with `{variant}(f(x))`"
        ))
}

pub fn map_or_none(span: &Span, replacement: &str) -> LisetteDiagnostic {
    let help = if replacement == "ok" {
        "Replace `.map_or(None, Some)` with `.ok()`".to_string()
    } else {
        format!("Replace `.map_or(None, f)` with `.{replacement}(f)`")
    };
    LisetteDiagnostic::info(format!("Manual `{replacement}`"))
        .with_lint(Lint::map_or_none)
        .with_span_label(span, "can be simpler")
        .with_help(help)
}

pub fn manual_option_zip(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `zip`")
        .with_lint(Lint::manual_option_zip)
        .with_span_label(span, "can be simpler")
        .with_help("Replace `a.and_then(|x| b.map(|y| (x, y)))` with `a.zip(b)`")
}

pub fn unnecessary_lazy_evaluations(span: &Span, lazy: &str, eager: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary lazy evaluation")
        .with_lint(Lint::unnecessary_lazy_evaluations)
        .with_span_label(span, "can be simpler")
        .with_help(format!(
            "Replace `.{lazy}(...)` with `.{eager}(...)` to pass the value directly"
        ))
}

pub fn or_fn_call(span: &Span, eager: &str, lazy: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary eager evaluation")
        .with_lint(Lint::or_fn_call)
        .with_span_label(span, "always evaluated")
        .with_help(format!(
            "Replace `.{eager}(...)` with `.{lazy}(...)` so the fallback runs only when needed"
        ))
}

pub fn unnecessary_question_mark(span: &Span, wrapper: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `?` in `{wrapper}`"))
        .with_lint(Lint::unnecessary_question_mark)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace `{wrapper}(x?)` with `x`"))
}

pub fn redundant_closure(span: &Span, callee: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant closure")
        .with_lint(Lint::redundant_closure)
        .with_span_label(span, "can be simpler")
        .with_help(format!("Replace this closure with `{callee}`"))
}

pub fn empty_match_arm(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Empty match arm")
        .with_lint(Lint::empty_match_arm)
        .with_span_label(span, "forgotten stub?")
        .with_help("Return `()` to indicate an intentional no-op in a match arm")
}

pub fn unnecessary_parens(span: &Span, keyword: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary parentheses")
        .with_lint(Lint::excess_parens_on_condition)
        .with_span_label(span, "remove parentheses")
        .with_help(format!(
            "Lisette does not require parentheses around `{}` conditions",
            keyword
        ))
}

pub fn match_on_literal(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Ineffective match")
        .with_lint(Lint::match_on_literal)
        .with_span_label(span, "already known")
        .with_help(
            "Matching on a literal is ineffective, because this always succeeds. Did you mean to match on a variable?",
        )
}

pub fn match_as_if_let(span: &Span, pattern_suggestion: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("`match` reducible to `if let`")
        .with_lint(Lint::match_as_if_let)
        .with_span_label(span, "can be simpler")
        .with_help(format!(
            "Replace this `match` with `if let {} = value {{ ... }}`",
            pattern_suggestion
        ))
}

pub fn equatable_if_let(span: &Span, pattern: &str, subject: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("`if let` used as an equality check")
        .with_lint(Lint::equatable_if_let)
        .with_span_label(span, "can be `==`")
        .with_help(format!(
            "The pattern binds nothing, so replace `if let {pattern} = {subject}` with `{subject} == {pattern}`",
        ))
}

pub fn single_arm_select(span: &Span, receive: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Single-arm `select`")
        .with_lint(Lint::single_arm_select)
        .with_span_label(span, "waits on a single operation")
        .with_help(format!(
            "Use `match {receive} {{ ... }}` directly. A `select` with one arm makes no choice between channel operations"
        ))
}

pub fn match_on_bool(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Match on boolean")
        .with_lint(Lint::match_on_bool)
        .with_span_label(span, "should be `if`")
        .with_help("A `match` on a boolean is better written as an `if` expression")
}

pub fn match_single_binding(span: &Span, binding: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Ineffective match")
        .with_lint(Lint::match_single_binding)
        .with_span_label(span, "should be `let`")
        .with_help(format!(
            "Use `let {} = value`. A match with a single binding is ineffective.",
            binding
        ))
}

pub fn let_and_return(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant binding before return")
        .with_lint(Lint::let_and_return)
        .with_span_label(span, "bound and immediately returned")
        .with_help("Return the value directly instead of binding it first")
}

pub fn redundant_rebinding(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant rebinding")
        .with_lint(Lint::redundant_rebinding)
        .with_span_label(span, format!("rebinds `{name}` to itself"))
        .with_help(format!(
            "Remove `let {name} = {name}`. The existing `{name}` already refers to this value, so rebinding it does nothing."
        ))
}

pub fn discarded_unit_binding(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Discard binds an expression with no value")
        .with_lint(Lint::discarded_unit_binding)
        .with_span_label(span, "this expression produces no value to discard")
        .with_help(
            "Remove `let _ = ` and keep the expression as a statement. A `let _ = ` discard is only meaningful when the expression produces a value.",
        )
}

pub fn uninterpolated_fstring(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Uninterpolated f-string")
        .with_lint(Lint::uninterpolated_fstring)
        .with_span_label(span, "zero interpolations")
        .with_help("Remove the `f` prefix. A string without interpolations does not need to be a format string")
}

pub fn unprefixed_fstring(span: &Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unprefixed f-string")
        .with_lint(Lint::unprefixed_fstring)
        .with_span_label(span, format!("`{name}` will not be interpolated"))
        .with_help(format!(
            "Add the `f` prefix to interpolate `{name}`. Without it the braces stay literal text"
        ))
}

pub fn nested_fstring(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Nested f-string")
        .with_lint(Lint::nested_fstring)
        .with_span_label(span, "already inside an f-string")
        .with_help(
            "Move the inner f-string's text and interpolations into the surrounding f-string",
        )
}

pub fn redundant_fstring_conversion(span: &Span, method: &str, value: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Redundant `{method}`"))
        .with_lint(Lint::redundant_fstring_conversion)
        .with_span_label(span, "converts to a string")
        .with_help(format!(
            "Interpolate `{value}` directly. The f-string already formats it as a string"
        ))
}

pub fn unnecessary_raw_string(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary raw string")
        .with_lint(Lint::unnecessary_raw_string)
        .with_span_label(span, "no backslashes")
        .with_help("Remove the `r` prefix. A string without backslashes does not need to be raw")
}

pub fn invisible_in_string(
    span: &Span,
    codepoint: u32,
    name: &str,
    is_bidi: bool,
) -> LisetteDiagnostic {
    let (title, code, help) = if is_bidi {
        (
            "Bidirectional character in string",
            Lint::bidi_in_string,
            "Remove the character, or if it is intentional, write it as a `\\u` escape so it is visible in source. Bidirectional control characters can reorder surrounding text and enable source-spoofing attacks.",
        )
    } else {
        (
            "Invisible character in string",
            Lint::invisible_in_string,
            "Remove the character, or replace it with the visible character you meant. Invisible characters in strings can hide bugs and silently shift meaning.",
        )
    };
    LisetteDiagnostic::warn(title)
        .with_lint(code)
        .with_span_label(span, format!("contains U+{codepoint:04X} ({name})"))
        .with_help(help)
}

pub fn expression_only_fstring(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Expression-only f-string")
        .with_lint(Lint::expression_only_fstring)
        .with_span_label(span, "the entire f-string is an expression")
        .with_help("Use the expression directly. Wrapping it in an f-string adds no value")
}

pub fn redundant_pipeline_placeholder(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `_` in pipeline")
        .with_lint(Lint::redundant_pipeline_placeholder)
        .with_span_label(span, "already the first argument")
        .with_help(
            "Remove the `_`. `|>` passes the value as the first argument when a step has no `_`",
        )
}

pub fn rest_only_pattern(span: &Span, help: impl Into<String>) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Ineffective pattern")
        .with_lint(Lint::rest_only_pattern)
        .with_span_label(span, "always matches")
        .with_help(help)
}

pub fn miscased_pascal(span: &Span, code: Lint, suggested_name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Miscased name")
        .with_lint(code)
        .with_span_label(span, "expected PascalCase")
        .with_help(format!("Rename to `{}`", suggested_name))
}

pub fn miscased_snake(span: &Span, code: Lint, suggested_name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Miscased name")
        .with_lint(code)
        .with_span_label(span, "expected snake_case")
        .with_help(format!("Rename to `{}`", suggested_name))
}

pub fn miscased_screaming_snake(span: &Span, suggested_name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Miscased name")
        .with_infer_code("constant_not_screaming_snake_case")
        .with_span_label(span, "expected SCREAMING_SNAKE_CASE")
        .with_help(format!("Rename to `{}`", suggested_name))
}

pub fn enum_variant_names(
    span: &Span,
    enum_name: &str,
    is_prefix: bool,
    example_old: &str,
    example_new: &str,
) -> LisetteDiagnostic {
    let affix = if is_prefix { "prefix" } else { "suffix" };
    LisetteDiagnostic::info("Variant names repeat the enum name")
        .with_lint(Lint::enum_variant_names)
        .with_span_label(span, "each variant repeats this name")
        .with_help(format!(
            "Drop the `{enum_name}` {affix} from each variant (`{example_old}` to `{example_new}`). A variant is already written as `{enum_name}.{example_new}`, so the {affix} repeats the enum name."
        ))
}

pub fn self_named_constructors(
    span: &Span,
    type_name: &str,
    method_name: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Constructor named after its type")
        .with_lint(Lint::self_named_constructors)
        .with_span_label(span, "repeats the type name")
        .with_help(format!(
            "Rename it to `new`, the conventional constructor name. Calling this as `{type_name}.{method_name}()` repeats the type name."
        ))
}

pub fn unused_field(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused field")
        .with_lint(Lint::unused_struct_field)
        .with_span_label(span, "never read")
        .with_help("Use or remove this field")
}

pub fn unused_variant(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused variant")
        .with_lint(Lint::unused_enum_variant)
        .with_span_label(span, "never constructed or matched")
        .with_help("Use or remove this enum variant")
}

pub fn unused_import(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused import")
        .with_lint(Lint::unused_import)
        .with_span_label(span, "never used")
        .with_help("Use or remove this import")
}

pub fn redundant_import_alias(span: &Span, path: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant import alias")
        .with_lint(Lint::redundant_import_alias)
        .with_span_label(span, "alias matches package name exactly")
        .with_help(format!("Remove the alias: `import \"{path}\"`"))
}

pub fn unused_type(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused type")
        .with_lint(Lint::unused_type)
        .with_span_label(span, "never used")
        .with_help("Use or remove this type")
}

pub fn unused_function(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused function")
        .with_lint(Lint::unused_function)
        .with_span_label(span, "never called")
        .with_help("Call or remove this function")
}

pub fn unused_constant(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unused constant")
        .with_lint(Lint::unused_constant)
        .with_span_label(span, "never used")
        .with_help("Use or remove this constant")
}

pub fn private_type_in_public_api(
    span: Option<&Span>,
    private_type: &str,
    public_definition: &str,
) -> LisetteDiagnostic {
    let mut diagnostic = LisetteDiagnostic::warn(format!(
        "Private type `{}` in public API",
        private_type
    ))
    .with_lint(Lint::internal_type_leak)
    .with_help(format!(
        "Add `pub` to the private type or remove it from the public API. `{}` is private but exposed by `{}`, which is public",
        private_type, public_definition
    ));

    if let Some(s) = span {
        diagnostic = diagnostic.with_span_label(s, format!("exposed by `{}`", public_definition));
    }

    diagnostic
}

pub fn unknown_attribute(span: &Span, name: &str, known: &[&str]) -> LisetteDiagnostic {
    let known_list = known
        .iter()
        .map(|attribute| format!("`#[{attribute}]`"))
        .collect::<Vec<_>>()
        .join(", ");
    LisetteDiagnostic::warn("Unknown attribute")
        .with_lint(Lint::unknown_attribute)
        .with_span_label(span, "not recognized")
        .with_help(format!(
            "`{name}` is not a recognized attribute. Known attributes: {known_list}"
        ))
}

pub fn unknown_lint(span: &Span, name: &str) -> LisetteDiagnostic {
    let known: Vec<String> = Lint::ALL
        .iter()
        .map(|lint| lint.name().to_string())
        .collect();
    let help = match find_similar_name(name, &known) {
        Some(similar) => format!("Did you mean `{similar}`?"),
        None => format!("`{name}` is not a lint name. Check the spelling"),
    };
    LisetteDiagnostic::warn("Unknown lint")
        .with_lint(Lint::unknown_lint)
        .with_span_label(span, format!("`{name}` is not a lint"))
        .with_help(help)
}

pub fn tag_has_alias(span: &Span, key: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Prefer predefined tag alias")
        .with_lint(Lint::tag_has_alias)
        .with_span_label(span, "use alias instead")
        .with_help(format!(
            "Use `#[{}(...)]` instead of `#[tag(...)]` for better validation",
            key
        ))
}

pub fn unknown_tag_option(span: &Span, option: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Unknown tag option")
        .with_lint(Lint::unknown_tag_option)
        .with_span_label(span, "not recognized")
        .with_help(format!(
            "`{}` is not a recognized tag option. Known options: `snake_case`, `camel_case`, `omitempty`, `!omitempty`, `omitzero`, `!omitzero`, `skip`, `string`",
            option
        ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeverEmptyType {
    Struct,
    Enum,
    Tuple,
    Array,
}

impl NeverEmptyType {
    fn description(self) -> &'static str {
        match self {
            Self::Struct => "a struct",
            Self::Enum => "an enum",
            Self::Tuple => "a tuple",
            Self::Array => "a fixed-size array",
        }
    }

    fn advice(self) -> &'static str {
        match self {
            Self::Enum => {
                "Remove `omitempty`, or use `omitzero` to omit the first variant when its fields are all zero"
            }
            _ => "Use `omitzero` to omit the zero value",
        }
    }
}

pub fn ineffective_omitempty(
    span: &Span,
    never_empty: NeverEmptyType,
    set_by: Option<&Span>,
) -> LisetteDiagnostic {
    let diagnostic =
        LisetteDiagnostic::warn("Ineffective `omitempty`").with_lint(Lint::ineffective_omitempty);
    let diagnostic = match set_by {
        None => diagnostic.with_span_label(span, "has no effect"),
        Some(set_by) => diagnostic
            .with_span_label(span, "always serialized")
            .with_span_label(set_by, "`omitempty` set here"),
    };
    diagnostic.with_help(format!(
        "{}. Go omits an `omitempty` field only when it is empty, and {} never is",
        never_empty.advice(),
        never_empty.description()
    ))
}

pub fn trim_charset_misuse(span: &Span, function: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn(format!("Misuse of `{function}`"))
        .with_lint(Lint::trim_charset_misuse)
        .with_span_label(span, "treated as charset")
        .with_help(format!(
            "`strings.{function}` removes a set of characters, not a substring. Did you mean `strings.TrimPrefix` or `strings.TrimSuffix`?"
        ))
}

pub fn duplicate_arguments(span: &Span, package: &str, function: &str) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    LisetteDiagnostic::warn("Duplicate arguments")
        .with_lint(Lint::duplicate_arguments)
        .with_span_label(span, "identical arguments")
        .with_help(format!(
            "Passing the same value twice to `{display_package}.{function}` makes this call a no-op. Did you mean to pass different values?"
        ))
}

pub fn manual_equal_fold(
    span: &Span,
    negated: bool,
    namespace: &str,
    left_arg: &str,
    right_arg: &str,
) -> LisetteDiagnostic {
    let prefix = if negated { "!" } else { "" };
    LisetteDiagnostic::info("Inefficient string comparison")
        .with_lint(Lint::manual_equal_fold)
        .with_span_label(span, "can use `strings.EqualFold`")
        .with_help(format!(
            "Use `{prefix}{namespace}.EqualFold({left_arg}, {right_arg})` to compare case-insensitively in one call"
        ))
}

pub fn manual_bytes_equal(
    span: &Span,
    negated: bool,
    namespace: &str,
    left_arg: &str,
    right_arg: &str,
) -> LisetteDiagnostic {
    let prefix = if negated { "!" } else { "" };
    LisetteDiagnostic::info("Manual `bytes.Equal`")
        .with_lint(Lint::manual_bytes_equal)
        .with_span_label(span, "can use `bytes.Equal`")
        .with_help(format!(
            "Use `{prefix}{namespace}.Equal({left_arg}, {right_arg})` to compare byte slices directly"
        ))
}

pub fn redundant_sprintf(span: &Span, namespace: &str, value: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Redundant `Sprintf`")
        .with_lint(Lint::redundant_sprintf)
        .with_span_label(span, "returns its argument unchanged")
        .with_help(format!(
            "Use `{value}` directly. `{namespace}.Sprintf(\"%s\", {value})` formats a string as itself"
        ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintfOperand {
    Verb { modifiers: String, verb: char },
    StarWidth,
    StarPrecision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintfClass {
    Integer,
    Float,
    Complex,
    Boolean,
    String,
}

impl PrintfClass {
    pub fn of(kind: SimpleKind) -> Option<PrintfClass> {
        Some(match kind {
            SimpleKind::Int
            | SimpleKind::Int8
            | SimpleKind::Int16
            | SimpleKind::Int32
            | SimpleKind::Int64
            | SimpleKind::Uint
            | SimpleKind::Uint8
            | SimpleKind::Uint16
            | SimpleKind::Uint32
            | SimpleKind::Uint64
            | SimpleKind::Uintptr
            | SimpleKind::Byte
            | SimpleKind::Rune => PrintfClass::Integer,
            SimpleKind::Float32 | SimpleKind::Float64 => PrintfClass::Float,
            SimpleKind::Complex64 | SimpleKind::Complex128 => PrintfClass::Complex,
            SimpleKind::Bool => PrintfClass::Boolean,
            SimpleKind::String => PrintfClass::String,
            SimpleKind::Unit => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            PrintfClass::Integer => "an integer",
            PrintfClass::Float => "a float",
            PrintfClass::Complex => "a complex number",
            PrintfClass::Boolean => "a boolean",
            PrintfClass::String => "a string",
        }
    }

    fn suggested_verb(self) -> char {
        match self {
            PrintfClass::Integer => 'd',
            PrintfClass::Float | PrintfClass::Complex => 'f',
            PrintfClass::Boolean => 't',
            PrintfClass::String => 's',
        }
    }
}

fn printf_classes_phrase(accepted: &[PrintfClass]) -> String {
    match accepted {
        [] => "a pointer".to_string(),
        [only] => only.name().to_string(),
        [first, second] => format!("{} or {}", first.name(), second.name()),
        [leading @ .., last] => {
            let listed: Vec<&str> = leading.iter().map(|class| class.name()).collect();
            format!("{}, or {}", listed.join(", "), last.name())
        }
    }
}

pub fn printf_verb_type_mismatch(
    span: &Span,
    package: &str,
    function: &str,
    verb: char,
    accepted: &[PrintfClass],
    argument: SimpleKind,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    let type_name = argument.leaf_name();
    let needs = printf_classes_phrase(accepted);
    let suggestion = PrintfClass::of(argument).map_or('v', PrintfClass::suggested_verb);

    LisetteDiagnostic::warn("Format verb mismatch")
        .with_lint(Lint::printf_verb_mismatch)
        .with_span_label(span, format!("`{type_name}` argument for `%{verb}`"))
        .with_help(format!(
            "Use `%{suggestion}`, or convert the argument. `{display_package}.{function}` formats `%{verb}`, which needs {needs}, but the argument has type `{type_name}`"
        ))
}

pub fn printf_star_type_mismatch(
    span: &Span,
    package: &str,
    function: &str,
    precision: bool,
    argument: SimpleKind,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    let type_name = argument.leaf_name();
    let part = if precision { "precision" } else { "width" };

    LisetteDiagnostic::warn(format!("Format {part} mismatch"))
        .with_lint(Lint::printf_verb_mismatch)
        .with_span_label(span, format!("`{type_name}` argument for the `*` {part}"))
        .with_help(format!(
            "Use a fixed {part}, or convert the argument. `{display_package}.{function}` takes the `*` {part} from an argument of type `{type_name}`, but a {part} must be an integer"
        ))
}

pub fn printf_non_constant_format(
    span: &Span,
    package: &str,
    function: &str,
    argument: &str,
    suggestion: &str,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);

    LisetteDiagnostic::warn("Non-constant format string")
        .with_lint(Lint::printf_verb_mismatch)
        .with_span_label(span, "not constant")
        .with_help(format!(
            "Write `{suggestion}` to print `{argument}` as plain text. `{display_package}.{function}` reads a `%` in `{argument}` as a verb"
        ))
}

fn printf_verb_text(verb: char) -> String {
    if verb.is_control() {
        verb.escape_default().to_string()
    } else {
        verb.to_string()
    }
}

pub fn printf_verb_mismatch(
    span: &Span,
    package: &str,
    function: &str,
    operands: &[PrintfOperand],
    supplied: usize,
) -> LisetteDiagnostic {
    let display_package = strip_go_prefix(package).unwrap_or(package);
    let only_verbs = operands
        .iter()
        .all(|operand| matches!(operand, PrintfOperand::Verb { .. }));
    let operand_word = match (only_verbs, operands.len()) {
        (true, 1) => "verb",
        (true, _) => "verbs",
        (false, 1) => "operand",
        (false, _) => "operands",
    };
    let arguments = match supplied {
        0 => "no argument".to_string(),
        1 => "1 argument".to_string(),
        count => format!("{count} arguments"),
    };
    let listed: Vec<String> = operands
        .iter()
        .map(|operand| match operand {
            PrintfOperand::Verb { verb, .. } => format!("`{}`", printf_verb_text(*verb)),
            PrintfOperand::StarWidth | PrintfOperand::StarPrecision => "`*`".to_string(),
        })
        .collect();
    let listed = match listed.as_slice() {
        [] => String::new(),
        [only] => format!(" {only}"),
        _ => format!(" ({})", listed.join(", ")),
    };
    let label = format!("{} {operand_word}{listed}, {arguments}", operands.len());

    let display_function = format!("`{display_package}.{function}`");
    match operands.get(supplied) {
        Some(unmatched) => {
            let (cause, repair) = match unmatched {
                PrintfOperand::Verb { modifiers, verb } => {
                    let verb = printf_verb_text(*verb);
                    (
                        format!(
                            "{display_function} reads `%{modifiers}{verb}` as the verb `{verb}` and finds no argument, so it will print `%!{verb}(MISSING)`"
                        ),
                        "Add an argument, or write `%%` to print a percent sign".to_string(),
                    )
                }
                PrintfOperand::StarWidth | PrintfOperand::StarPrecision => {
                    let (part, marker) = if matches!(unmatched, PrintfOperand::StarWidth) {
                        ("width", "BADWIDTH")
                    } else {
                        ("precision", "BADPREC")
                    };
                    (
                        format!(
                            "{display_function} finds no argument for the `*` {part}, so it will print `%!({marker})`"
                        ),
                        format!("Add the {part} argument, or write a fixed {part}"),
                    )
                }
            };
            LisetteDiagnostic::warn("Format argument count mismatch")
                .with_lint(Lint::printf_verb_mismatch)
                .with_span_label(span, label)
                .with_help(format!("{repair}. {cause}"))
        }
        None => {
            let (extras, repair) = if supplied == operands.len() + 1 {
                (
                    "the extra argument, so it will print",
                    "Add a verb, or remove the extra argument",
                )
            } else {
                (
                    "the extra arguments, so they will print",
                    "Add verbs, or remove the extra arguments",
                )
            };
            LisetteDiagnostic::warn("Format argument count mismatch")
                .with_lint(Lint::printf_verb_mismatch)
                .with_span_label(span, label)
                .with_help(format!(
                    "{repair}. {display_function} finds no verb for {extras} as `%!(EXTRA ...)` at the end of the output"
                ))
        }
    }
}

pub fn manual_replace_all(
    span: &Span,
    namespace: &str,
    s: &str,
    old: &str,
    new: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `strings.ReplaceAll`")
        .with_lint(Lint::manual_replace_all)
        .with_span_label(span, "can use `strings.ReplaceAll`")
        .with_help(format!(
            "Use `{namespace}.ReplaceAll({s}, {old}, {new})`. `{namespace}.Replace({s}, {old}, {new}, -1)` replaces every occurrence"
        ))
}

pub fn redundant_trim_guard(
    span: &Span,
    namespace: &str,
    prefix: bool,
    replacement: &str,
) -> LisetteDiagnostic {
    let (guard, trim, affix) = if prefix {
        ("HasPrefix", "TrimPrefix", "prefix")
    } else {
        ("HasSuffix", "TrimSuffix", "suffix")
    };
    LisetteDiagnostic::info(format!("Redundant `{namespace}.{guard}` guard"))
        .with_lint(Lint::redundant_trim_guard)
        .with_span_label(span, "can be simpler")
        .with_help(format!(
            "Replace the `if` with `{replacement}`. `{namespace}.{trim}` already returns the string unchanged when the {affix} is absent"
        ))
}

pub fn replace_count_zero(
    span: &Span,
    namespace: &str,
    s: &str,
    old: &str,
    new: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Zero replacement count")
        .with_lint(Lint::replace_count_zero)
        .with_span_label(span, "replaces nothing")
        .with_help(format!(
            "Use `{namespace}.ReplaceAll({s}, {old}, {new})` to replace every occurrence, or a positive count to replace that many. `{namespace}.Replace` with a count of `0` replaces nothing and returns `{s}` unchanged"
        ))
}

pub fn unnecessary_splitn(
    span: &Span,
    member: &str,
    original: &str,
    replacement: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::info(format!("Unnecessary `{member}`"))
        .with_lint(Lint::unnecessary_splitn)
        .with_span_label(span, "splits with no limit")
        .with_help(format!(
            "Use `{replacement}`. `{original}` splits with no limit"
        ))
}

pub fn eager_split_in_loop(span: &Span, original: &str, replacement: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary slice")
        .with_lint(Lint::eager_split_in_loop)
        .with_span_label(span, "only this loop reads it")
        .with_help(format!(
            "Use `{replacement}`, which returns the same parts one at a time. `{original}` allocates a slice that only this loop reads"
        ))
}

pub fn manual_rotate(span: &Span, width: u64) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `bits.RotateLeft`")
        .with_lint(Lint::manual_rotate)
        .with_span_label(span, "can use `bits.RotateLeft`")
        .with_help(format!(
            "Use `bits.RotateLeft{width}` after `import \"go:math/bits\"`"
        ))
}

pub fn manual_time_since(span: &Span, namespace: &str, arg: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `time.Since`")
        .with_lint(Lint::manual_time_since)
        .with_span_label(span, "can use `time.Since`")
        .with_help(format!(
            "`{namespace}.Since({arg})` is shorthand for `{namespace}.Now().Sub({arg})`"
        ))
}

pub fn manual_time_until(span: &Span, namespace: &str, receiver: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `time.Until`")
        .with_lint(Lint::manual_time_until)
        .with_span_label(span, "can use `time.Until`")
        .with_help(format!(
            "`{namespace}.Until({receiver})` is shorthand for `{receiver}.Sub({namespace}.Now())`"
        ))
}

pub fn lost_query_mutation(span: &Span, method: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Lost query mutation")
        .with_lint(Lint::lost_query_mutation)
        .with_span_label(span, "mutates a discarded copy")
        .with_help(format!(
            "Bind the result of `URL.Query`, mutate it, then assign `values.Encode()` to `RawQuery`. `URL.Query` returns a fresh copy, so this `{method}` has no effect"
        ))
}

/// The direction of an `encoding/json` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonDirection {
    /// `Marshal` and `MarshalIndent`.
    Reads,
    /// `Unmarshal`.
    Fills,
}

/// `fields` pairs each skipped field's name with the span of its declaration.
pub fn json_skipped_field(
    span: &Span,
    owner: &str,
    fields: &[(&str, Span)],
    direction: JsonDirection,
) -> LisetteDiagnostic {
    let names = quoted_names(fields);
    let one = fields.len() == 1;
    let title = if one {
        "Field skipped by JSON"
    } else {
        "Fields skipped by JSON"
    };
    let label = match (direction, one) {
        (JsonDirection::Reads, _) => format!("{names} will not be serialized"),
        (JsonDirection::Fills, true) => format!("{names} will keep its current value"),
        (JsonDirection::Fills, false) => format!("{names} will keep their current values"),
    };
    let rule = match direction {
        JsonDirection::Reads => "Only `pub` fields are written to JSON",
        JsonDirection::Fills => "Only `pub` fields are filled from JSON",
    };
    // The call anchors the diagnostic, so its label goes first.
    let mut diagnostic = LisetteDiagnostic::warn(title)
        .with_lint(Lint::json_skipped_field)
        .with_span_label(span, label)
        .with_help(format!(
            "Add `#[json]` to `{owner}`, or mark {names} as `pub`. {rule}"
        ));
    for (_, declared_at) in fields {
        diagnostic = diagnostic.with_span_label(declared_at, "declared without `pub`");
    }
    diagnostic
}

fn quoted_names(fields: &[(&str, Span)]) -> String {
    let quoted: Vec<String> = fields.iter().map(|(name, _)| format!("`{name}`")).collect();
    match quoted.as_slice() {
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
        [] => String::new(),
    }
}

pub fn waitgroup_add_in_task(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("`WaitGroup.Add` inside a `task`")
        .with_lint(Lint::waitgroup_add_in_task)
        .with_span_label(span, "may run after `Wait`")
        .with_help(
            "Prefer `wg.Go(|| ...)`, which counts the task and starts it in one step and runs `Done` for you, or move `Add` before the `task`",
        )
}

pub fn manual_waitgroup_go(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Manual `WaitGroup.Go`")
        .with_lint(Lint::manual_waitgroup_go)
        .with_span_label(span, "counts the next `task`")
        .with_help(
            "Prefer `wg.Go(|| ...)`, which counts the task and starts it in one step and runs `Done` for you",
        )
}

pub fn task_argument_call(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Call evaluated before the `task` starts")
        .with_lint(Lint::task_argument_call)
        .with_span_label(span, "runs on the caller")
        .with_help(
            "Move the work into a `task { ... }` block to run it in the task, or bind it with `let` first to make the order visible",
        )
}

pub fn deprecated_api(span: &Span, message: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Use of deprecated API")
        .with_lint(Lint::deprecated)
        .with_span_label(span, "not intended for new code")
        .with_help(message)
}

pub fn superseded_api(span: &Span, successor: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Superseded API")
        .with_lint(Lint::superseded_api)
        .with_span_label(span, "no longer modern Go")
        .with_help(format!("Use `{successor}` instead"))
}

pub fn lost_cancel(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Context leaking")
        .with_lint(Lint::lost_cancel)
        .with_span_label(span, "never called")
        .with_help(
            "Call this cancel function (usually `defer cancel()`) to release the context, or it leaks until the parent is canceled",
        )
}

pub fn exit_after_defer(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("`os.Exit` skips `defer`")
        .with_lint(Lint::exit_after_defer)
        .with_span_label(span, "exits before `defer` can run")
        .with_help(
            "Run the cleanup before exiting instead of deferring it. `os.Exit` will terminate the process without running deferred calls",
        )
}

pub fn unnecessary_range_loop(span: &Span, collection: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::info("Unnecessary range loop")
        .with_lint(Lint::unnecessary_range_loop)
        .with_span_label(span, "can be simpler")
        .with_help(format!(
            "Iterate directly over the elements with `for value in {collection}`. This loop exposes the index only to access elements of `{collection}`"
        ))
}

pub fn out_of_domain_value(
    span: &Span,
    type_display: &str,
    valid_display: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Out-of-domain value")
        .with_lint(Lint::out_of_domain_value)
        .with_span_label(span, "out of domain")
        .with_help(format!(
            "`{type_display}` has a closed domain (`{valid_display}`) that excludes this value"
        ))
}

pub fn infallible_assertion(span: &Span) -> LisetteDiagnostic {
    LisetteDiagnostic::warn("Infallible assertion")
        .with_lint(Lint::infallible_assertion)
        .with_span_label(span, "never fails")
        .with_help("Write a useful assertion. This assertion cannot catch a regression")
}
