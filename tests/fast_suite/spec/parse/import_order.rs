use syntax::ast::Expression;
use syntax::build_ast;
use syntax::parse::{IMPORT_AFTER_ITEM_CODE, Parser};

fn codes(source: &str) -> Vec<String> {
    build_ast(source, 0)
        .errors
        .iter()
        .map(|error| error.code.clone())
        .collect()
}

#[test]
fn imports_before_every_other_item_are_allowed() {
    for source in [
        "import \"go:fmt\"\nimport _ \"go:os\"\nimport alias \"go:io\"\nfn f() {}",
        "//! header\n\nimport \"go:fmt\"\n\nfn f() {}",
        "// note\nimport \"go:fmt\"\n\n/// docs\nfn f() {}",
        "import \"go:fmt\"\n\n#[test]\nfn f(t: T) {}",
        "import \"go:fmt\"",
    ] {
        assert!(codes(source).is_empty(), "for source: {source:?}");
    }
}

#[test]
fn a_public_import_is_rejected() {
    for source in [
        "pub import \"go:fmt\"",
        "pub import _ \"go:fmt\"",
        "pub import alias \"go:fmt\"",
        "pub // note\nimport \"go:fmt\"",
        "import \"go:os\"\npub import \"go:fmt\"\nfn f() {}",
    ] {
        assert_eq!(
            codes(source),
            ["parse.pub_import"],
            "for source: {source:?}"
        );
    }
}

#[test]
fn visibility_on_definitions_is_untouched() {
    for source in [
        "pub fn f() {}",
        "pub struct S {}",
        "pub enum E { A }",
        "pub const N: int = 1",
        "pub type T = int",
        "pub interface I {}",
    ] {
        assert!(codes(source).is_empty(), "for source: {source:?}");
    }
}

#[test]
fn import_after_a_definition_is_rejected() {
    for source in [
        "fn f() {}\nimport \"go:fmt\"",
        "struct S {}\nimport _ \"go:fmt\"",
        "const N: int = 1\nimport alias \"go:fmt\"",
        "type T = int\nimport \"go:fmt\"",
        "import \"go:os\"\nfn f() {}\nimport \"go:fmt\"",
    ] {
        assert_eq!(
            codes(source),
            [IMPORT_AFTER_ITEM_CODE],
            "for source: {source:?}"
        );
    }
}

#[test]
fn every_misplaced_import_is_reported() {
    let source = "fn f() {}\nimport \"go:fmt\"\nimport \"go:os\"";
    assert_eq!(
        codes(source),
        [IMPORT_AFTER_ITEM_CODE, IMPORT_AFTER_ITEM_CODE]
    );
}

#[test]
fn a_misplaced_import_still_reaches_the_ast() {
    let result = Parser::lex_and_parse_file("fn f() {}\nimport \"go:fmt\"", 0);
    assert!(matches!(
        result.ast.last(),
        Some(Expression::PackageImport { .. })
    ));
}

#[test]
fn a_parse_stopped_by_the_error_cap_is_truncated() {
    let mut source = String::from("fn f() {}\n");
    for index in 0..60 {
        source.push_str(&format!("import \"go:pkg{index}\"\n"));
    }
    source.push_str("fn last() {}\n");

    let result = Parser::lex_and_parse_file(&source, 0);
    assert!(result.truncated);
    assert!(!result.ast.iter().any(|item| matches!(
        item,
        Expression::Function { name, .. } if name == "last"
    )));
}

#[test]
fn a_parse_that_reaches_the_end_is_not_truncated() {
    let result = Parser::lex_and_parse_file("fn f() {}\nimport \"go:fmt\"", 0);
    assert!(!result.truncated);
}

#[test]
fn an_import_inside_a_block_keeps_its_own_error() {
    let source = "fn f() {\n  import \"go:fmt\"\n}";
    assert_eq!(codes(source), ["parse.nested_definition"]);
}

#[test]
fn comments_between_imports_do_not_count_as_items() {
    let source = "import \"go:fmt\"\n// note\n\n// another note\nimport \"go:os\"\nfn f() {}";
    assert!(codes(source).is_empty());
}
