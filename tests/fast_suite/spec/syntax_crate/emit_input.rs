use syntax::ast::Span;
use syntax::imports::FileImport;
use syntax::program::UnusedImports;

fn span(offset: u32) -> Span {
    Span::new(0, offset, 1)
}

fn import(offset: u32) -> FileImport {
    FileImport {
        name: "go:fmt".into(),
        name_span: span(offset),
        alias: None,
        span: span(offset),
    }
}

#[test]
fn merge_extends_imports() {
    let mut a = UnusedImports::default();
    a.mark_unused_import(&import(1));

    let mut b = UnusedImports::default();
    b.mark_unused_import(&import(3));

    a.merge(b);

    assert!(a.is_unused_import(import(1).key()));
    assert!(a.is_unused_import(import(3).key()));
    assert!(!a.is_unused_import(import(2).key()));
}
