use syntax::build_ast;

fn file_comment(source: &str) -> Option<String> {
    let result = build_ast(source, 0);
    assert!(
        result.errors.is_empty(),
        "unexpected errors: {:?}",
        result.errors
    );
    result.file_comment
}

#[test]
fn consecutive_lines_join_with_newlines() {
    assert_eq!(
        file_comment("//! a\n//! b\nfn f() {}").as_deref(),
        Some("a\nb")
    );
}

#[test]
fn bare_line_contributes_empty_line() {
    assert_eq!(
        file_comment("//! a\n//!\n//! b\nfn f() {}").as_deref(),
        Some("a\n\nb")
    );
}

#[test]
fn blank_line_between_runs_is_an_error() {
    for source in [
        "//! a\n\n//! b\n\nfn f() {}",
        "//! a\r\n\r\n//! b\r\n\r\nfn f() {}",
        "//! a\n//!\n\n//! b\nfn f() {}",
    ] {
        let result = build_ast(source, 0);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(
            codes,
            ["parse.split_file_comment"],
            "for source: {source:?}"
        );
    }
}

#[test]
fn anything_before_the_block_is_rejected() {
    for source in ["\n//! a\nfn f() {}", " //! a\nfn f() {}"] {
        let result = build_ast(source, 0);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(
            codes,
            ["parse.misplaced_file_comment"],
            "for source: {source:?}"
        );
    }
}

#[test]
fn blank_lines_after_the_block_are_allowed() {
    assert_eq!(
        file_comment("//! a\n//! b\n\n\nfn f() {}").as_deref(),
        Some("a\nb")
    );
}

#[test]
fn leading_comment_makes_the_header_misplaced() {
    let result = build_ast("// leading\n//! too late\nfn f() {}", 0);
    let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, ["parse.misplaced_file_comment"]);
}

#[test]
fn interleaved_comment_ends_the_block() {
    let result = build_ast("//! a\n// note\n//! b\nfn f() {}", 0);
    let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, ["parse.misplaced_file_comment"]);
}

#[test]
fn comment_after_the_block_is_allowed() {
    assert_eq!(
        file_comment("//! a\n\n// section note\nfn f() {}").as_deref(),
        Some("a")
    );
}

#[test]
fn file_without_header_has_no_file_comment() {
    assert_eq!(file_comment("fn f() {}"), None);
}

#[test]
fn header_without_items_is_valid() {
    assert_eq!(
        file_comment("//! header only").as_deref(),
        Some("header only")
    );
}

#[test]
fn header_before_doc_commented_item() {
    let result = build_ast("//! header\n/// item doc\nfn f() {}", 0);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(result.file_comment.as_deref(), Some("header"));
}

#[test]
fn misplaced_file_comment_reports_one_error_per_run() {
    let result = build_ast("fn f() {}\n//! a\n//! b\nfn g() {}", 0);
    let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
    assert_eq!(codes, ["parse.misplaced_file_comment"]);
}

#[test]
fn build_constraint_lines_are_rejected() {
    for source in [
        "//!+build ignore\nfn f() {}",
        "//! +build ignore\nfn f() {}",
        "//!  \t+build linux\nfn f() {}",
        "//! +build\nfn f() {}",
        "//! +build ignore\r\nfn f() {}",
        "//! +build\r\nfn f() {}",
        "//!\u{00A0}+build ignore\nfn f() {}",
        "//! +build\u{00A0}ignore\nfn f() {}",
        "//! +build\u{3000}ignore\nfn f() {}",
    ] {
        let result = build_ast(source, 0);
        let codes: Vec<_> = result.errors.iter().map(|e| e.code.as_str()).collect();
        assert_eq!(
            codes,
            ["parse.file_comment_build_constraint"],
            "for source: {source:?}"
        );
    }
}

#[test]
fn build_constraint_lookalikes_are_allowed() {
    for source in [
        "//! +buildx tag\nfn f() {}",
        "//! use +build wisely\nfn f() {}",
        "//! +builder pattern\nfn f() {}",
    ] {
        let result = build_ast(source, 0);
        assert!(result.errors.is_empty(), "for source: {source:?}");
    }
}
