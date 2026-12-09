use super::MAX_DEPTH;
use syntax::ast::Expression;
use syntax::parse::Parser;

fn depth(expression: &Expression) -> u32 {
    1 + expression
        .children()
        .into_iter()
        .map(depth)
        .max()
        .unwrap_or(0)
}

fn parse_bounded(source: &str) -> u32 {
    let result = Parser::lex_and_parse_file(source, 0);
    assert!(result.has_errors(), "expected a nesting error");
    result.ast.iter().map(depth).max().unwrap_or(0)
}

#[test]
fn long_pipeline_chain_stays_shallow() {
    let source = format!("pub const x = a{}", " |> f".repeat(500));
    assert!(parse_bounded(&source) <= MAX_DEPTH);
}

#[test]
fn long_binary_chain_stays_shallow() {
    let source = format!("pub const x: int = 1{}", " + 1".repeat(500));
    assert!(parse_bounded(&source) <= MAX_DEPTH);
}

#[test]
fn long_cast_chain_stays_shallow() {
    let source = format!("pub const x = 1{}", " as int".repeat(500));
    assert!(parse_bounded(&source) <= MAX_DEPTH);
}

#[test]
fn long_range_chain_stays_shallow() {
    let source = format!("pub const x = 1{}", "..2".repeat(500));
    assert!(parse_bounded(&source) <= MAX_DEPTH);
}
