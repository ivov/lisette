use crate::LisetteDiagnostic;
use crate::text::english_list;
use syntax::ast::{BindingKind, Span};

pub fn uppercase_binding(span: Span, name: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid binding name")
        .infer_code("uppercase_binding")
        .label(&span, "binding names must start with a lowercase letter")
        .help(format!("Use a lowercase name instead of `{}`", name))
}

pub fn const_pattern_not_eligible(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern target is not a matchable value")
        .infer_code("const_pattern_not_eligible")
        .label(&span, "a function cannot be a match pattern")
        .help(format!(
            "`{}` is a function or method value. Const patterns match named constants or package-level values that the compiler can emit as a Go `case`, not callables.",
            name
        ))
}

pub fn const_pattern_outside_match_arm(name: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Const pattern outside a match arm")
        .infer_code("const_pattern_outside_match_arm")
        .label(&span, "const patterns are only allowed in match arms")
        .help(format!(
            "Match on `{0}` inside a `match` expression, or compare with `==` in a `let` or function parameter. `{0}` is a constant, so this pattern can fail to match.",
            name
        ))
}

pub fn pattern_binding_hides_constant(
    name: &str,
    kind: BindingKind,
    span: Span,
) -> LisetteDiagnostic {
    let comparison = if kind.is_match_arm() {
        format!("use a guard, e.g. `value if value == {name}`")
    } else {
        format!("use `==`, e.g. `value == {name}`")
    };
    LisetteDiagnostic::error("Binding hides a constant")
        .infer_code("pattern_binding_hides_constant")
        .label(&span, format!("`{name}` is a constant"))
        .help(format!(
            "A pattern name that starts with a lowercase letter or `_` binds a new variable, which matches every value. To compare with the constant, {comparison}. To bind a new variable, choose another name"
        ))
}

pub fn struct_pattern_on_tuple_variant(
    variant: &str,
    written: &str,
    span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Not a struct variant")
        .infer_code("struct_pattern_on_tuple_variant")
        .label(&span, format!("`{variant}` is a tuple variant"))
        .help(format!("Match it with `{written}`"))
}

pub fn pattern_missing_fields(missing: &[String], span: Span) -> LisetteDiagnostic {
    let (noun, fields_fmt) = if missing.len() == 1 {
        ("field", format!("`{}`", missing[0]))
    } else {
        let formatted: Vec<String> = missing.iter().map(|f| format!("`{}`", f)).collect();
        ("fields", formatted.join(", "))
    };

    let pronoun = if missing.len() == 1 { "it" } else { "them" };

    LisetteDiagnostic::error("Missing pattern fields")
        .infer_code("pattern_missing_fields")
        .label(&span, format!("missing {}", fields_fmt))
        .help(format!(
            "Include the missing {}, or use `..` to ignore {}",
            noun, pronoun
        ))
}

pub fn let_else_must_diverge(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `else` block")
        .infer_code("let_else_must_diverge")
        .primary_label(&span, "this branch does not diverge")
        .help("Add `return`, `break`, `continue`, or a diverging call in the `else` block")
}

pub fn cannot_match_on_functions(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid pattern")
        .infer_code("invalid_pattern")
        .label(&span, "cannot pattern match on functions")
        .help("Functions cannot be compared for equality")
}

pub fn cannot_match_on_unknown(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Cannot match on Unknown")
        .infer_code("cannot_match_on_unknown")
        .label(&span, "is type `Unknown`")
        .help("Use `assert_type` to narrow this value into a concrete type before matching, e.g. `let value = assert_type<MyType>(x)?`")
}

pub fn cannot_match_on_unconstrained_type(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Uninferred type")
        .infer_code("cannot_match_on_unconstrained_type")
        .label(&span, "type cannot be inferred at this point")
        .help("Add a type annotation on the value before matching on it")
}

pub fn duplicate_binding_in_pattern(
    name: &str,
    first_span: Span,
    second_span: Span,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Duplicate binding")
        .infer_code("duplicate_binding_in_pattern")
        .label(&first_span, format!("first use of `{}`", name))
        .label(&second_span, "used again")
        .help("Remove the duplicate binding")
}

pub fn literal_in_binding(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern might not match")
        .infer_code("literal_in_binding")
        .label(&span, "value might not equal this literal")
        .help("Use `match` or `if` to compare values")
}

pub fn as_binding_outside_match(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid `as` binding")
        .infer_code("as_binding_outside_match")
        .label(&span, "`as` is disallowed here")
        .help(
            "`as` can name the whole value only in `match`, `if let`, and `while let`. Bind the value with a separate `let` instead",
        )
}

pub fn redundant_as_identifier(inner: &str, alias: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Redundant `as` binding")
        .infer_code("redundant_as_binding")
        .label(&span, format!("`{}` already binds this value", inner))
        .help(format!(
            "Use `{}` directly, or rename `{}` to `{}`",
            alias, inner, alias
        ))
}

pub fn redundant_as_wildcard(alias: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Redundant `as` binding")
        .infer_code("redundant_as_binding")
        .label(&span, "`_` binds nothing")
        .help(format!("Replace `_ as {}` with just `{}`", alias, alias))
}

pub fn redundant_as_literal(literal: &str, alias: &str, span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Redundant `as` binding")
        .infer_code("redundant_as_binding")
        .label(&span, format!("`{}` is always `{}`", alias, literal))
        .help(format!(
            "Replace `{} as {}` with just `{}`",
            literal, alias, literal
        ))
}

pub fn or_pattern_in_irrefutable(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid or-pattern")
        .infer_code("or_pattern_in_irrefutable")
        .label(&span, "or-patterns are not allowed here")
        .help(
            "Use a `match` expression. Or-patterns can only be used in `match`, `if let`, \
             `while let`, and `let ... else`",
        )
}

pub fn or_pattern_binding_mismatch(
    span: Span,
    missing_in_later: &[&str],
    missing_in_first: &[&str],
) -> LisetteDiagnostic {
    let missing = if !missing_in_later.is_empty() {
        missing_in_later.join(", ")
    } else {
        missing_in_first.join(", ")
    };

    LisetteDiagnostic::error("Invalid or-pattern")
        .infer_code("or_pattern_binding_mismatch")
        .label(&span, "only bound here")
        .help(format!(
            "Use a wildcard `_` instead of a binding, or ensure all alternatives bind the same variable. Variable {} is not bound in all alternatives",
            missing
        ))
}

pub fn or_pattern_type_mismatch(span: Span, first_ty: &str, alt_ty: &str) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid or-pattern")
        .infer_code("or_pattern_type_mismatch")
        .expected_found_label(&span, first_ty, alt_ty)
        .help(
            "Use a wildcard `_` instead of a binding, or use separate match arms for each variant",
        )
}

pub fn tuple_literal_required_in_loop(span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Invalid loop pattern")
        .infer_code("invalid_pattern")
        .label(&span, "tuple literal required here")
        .help(
            "Use a `(key, value)` destructuring pattern for map, enumerated, or paired-iterator iteration",
        )
}

pub fn let_binding_enum_type(
    type_name: &str,
    unit_variant: Option<&str>,
    span: Span,
) -> LisetteDiagnostic {
    let store_variant = unit_variant
        .map(|variant| format!(" To store a variant, write `{type_name}.{variant}`."))
        .unwrap_or_default();
    LisetteDiagnostic::error("Cannot bind an enum type to a variable")
        .infer_code("let_binding_enum_type")
        .label(&span, "enum types are not runtime values")
        .help(format!(
            "`{type_name}` is a type, not a value.{store_variant} \
             To give the type a second name, write `type C = {type_name}`"
        ))
}

pub fn array_pattern_length_mismatch(
    expected: u64,
    actual: usize,
    has_rest: bool,
    span: Span,
) -> LisetteDiagnostic {
    let label = if has_rest {
        format!("found {actual} elements, expected at most {expected}")
    } else {
        format!("found {actual} elements, expected {expected}")
    };
    LisetteDiagnostic::error("Array pattern length mismatch")
        .infer_code("array_pattern_length_mismatch")
        .label(&span, label)
        .help("Bind every element in the array, or use `..` to ignore the rest")
}

pub fn non_exhaustive(match_span: Span, cases: &[String]) -> LisetteDiagnostic {
    let help = match cases {
        [only] => format!("Handle the missing case `{only}`, e.g. `{only} => {{ ... }}`"),
        _ => {
            let names: Vec<String> = cases.iter().map(|case| format!("`{case}`")).collect();
            format!("Handle the missing cases {}", english_list(&names))
        }
    };
    LisetteDiagnostic::error("`match` is not exhaustive")
        .infer_code("non_exhaustive")
        .label(&match_span, "not all patterns covered")
        .help(help)
}

pub fn irrefutable_while_let(pattern_span: Span) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern always matches")
        .infer_code("irrefutable_while_let")
        .label(&pattern_span, "matches every value, so the loop never ends")
        .help("Use `loop` with `let` binding instead")
}

pub fn interface_pattern_type_not_fixed(
    pattern_span: Span,
    interface: &str,
    pattern_type: &str,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Pattern type is not fixed")
        .infer_code("interface_pattern_type_not_fixed")
        .label(
            &pattern_span,
            format!("the value is `{interface}`, and this pattern does not fix all of `{pattern_type}`"),
        )
        .help(
            "A pattern on an interface value tests for one type. Match on a type that has no free type arguments, or convert the value first",
        )
}

pub fn redundant_arm(
    span: Span,
    label: impl Into<String>,
    help: impl Into<String>,
) -> LisetteDiagnostic {
    LisetteDiagnostic::error("Unreachable pattern")
        .infer_code("redundant_arm")
        .label(&span, label)
        .help(help)
}

#[derive(Debug, Clone, Copy)]
pub enum RefutablePattern<'a> {
    ExactSlice(usize),
    SlicePrefix(usize),
    Some,
    Ok,
    InterfaceType {
        interface: &'a str,
        type_name: &'a str,
        pattern: &'a str,
    },
    Other(&'a str),
}

pub fn refutable_pattern(pattern_span: Span, pattern: RefutablePattern<'_>) -> LisetteDiagnostic {
    let label = describe_pattern_expectation(pattern);
    let help = build_refutability_help(pattern);

    LisetteDiagnostic::error("Pattern might not match")
        .infer_code("refutable_pattern")
        .label(&pattern_span, label)
        .help(help)
}

fn describe_pattern_expectation(pattern: RefutablePattern<'_>) -> String {
    match pattern {
        RefutablePattern::ExactSlice(len) => {
            let word = if len == 1 { "element" } else { "elements" };
            format!("only matches {} {}", len, word)
        }
        RefutablePattern::SlicePrefix(len) => {
            format!("only matches {} or more elements", len)
        }
        RefutablePattern::Some => "only matches `Some`".to_string(),
        RefutablePattern::Ok => "only matches `Ok`".to_string(),
        RefutablePattern::InterfaceType { type_name, .. } => {
            format!("only matches `{}`", type_name)
        }
        RefutablePattern::Other(witness) => format!("does not match `{}`", witness),
    }
}

fn build_refutability_help(pattern: RefutablePattern<'_>) -> String {
    match pattern {
        RefutablePattern::ExactSlice(_) | RefutablePattern::SlicePrefix(_) => {
            "Handle slices of any length with `match slice { [a, b] => ..., _ => ... }`".to_string()
        }
        RefutablePattern::Some => {
            "Use `if let Some(x) = opt { ... }` to handle only `Some`, or `match opt { Some(x) => ..., None => ... }` to also handle `None`".to_string()
        }
        RefutablePattern::Ok => {
            "Use `if let Ok(x) = result { ... }` to handle only `Ok`, or `match result { Ok(x) => ..., Err(e) => ... }` to also handle `Err`".to_string()
        }
        RefutablePattern::InterfaceType {
            interface, pattern, ..
        } => format!(
            "`{}` can also hold other types. Handle them with `match value {{ {} => ..., _ => ... }}`",
            interface, pattern
        ),
        RefutablePattern::Other(witness) => format!(
            "Handle all cases with `match value {{ {} => ..., _ => ... }}`",
            witness
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_refutable_patterns_do_not_infer_kind_from_witness_text() {
        let diagnostic =
            refutable_pattern(Span::new(0, 0, 1), RefutablePattern::Other("MyNoneVariant"));

        assert_eq!(
            diagnostic.plain_label(),
            Some("does not match `MyNoneVariant`")
        );
    }
}
