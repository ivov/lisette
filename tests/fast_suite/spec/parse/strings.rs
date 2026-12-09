use syntax::ast::{Expression, Literal};
use syntax::build_ast;

fn string_value(expression: &Expression) -> Option<String> {
    if let Expression::Literal {
        literal: Literal::String { value, .. },
        ..
    } = expression
    {
        return Some(value.clone());
    }
    expression.children().into_iter().find_map(string_value)
}

fn normalize_line_endings(content: &str) -> String {
    let source = format!("const VALUE = \"{content}\"");
    let result = build_ast(&source, 0);
    assert!(result.errors.is_empty(), "{content:?}: {:?}", result.errors);
    result
        .ast
        .iter()
        .find_map(string_value)
        .expect("a string literal")
}

#[test]
fn preserves_single_line() {
    assert_eq!(normalize_line_endings("hello"), "hello");
}

#[test]
fn preserves_embedded_newline() {
    assert_eq!(normalize_line_endings("a\nb"), "a\nb");
}

#[test]
fn normalises_crlf_to_lf() {
    assert_eq!(normalize_line_endings("a\r\nb"), "a\nb");
}

#[test]
fn preserves_lone_cr() {
    assert_eq!(normalize_line_endings("a\rb"), "a\rb");
}

#[test]
fn passes_other_escapes_through() {
    assert_eq!(normalize_line_endings("a\\nb"), "a\\nb");
    assert_eq!(normalize_line_endings("a\\\\b"), "a\\\\b");
}

#[test]
fn preserves_multibyte_utf8() {
    assert_eq!(normalize_line_endings("héllo"), "héllo");
    assert_eq!(normalize_line_endings("a\r\né"), "a\né");
}
