//! The graph reads imports with the scanner, which must agree with the parser.

use std::path::{Path, PathBuf};

use std::fs;
use syntax::ast::Span;
use syntax::build_ast;
use syntax::imports::FileImport;
use syntax::imports::scan_imports;
use syntax::program::File;

const MAX_SOURCE_BYTES: usize = 10 * 1024 * 1024;

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("tests/ has a parent")
        .to_path_buf()
}

fn collect_lisette_files(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name != "target" && name != "node_modules" && !name.starts_with('.') {
                collect_lisette_files(&path, found);
            }
        } else if name.ends_with(".lis") {
            found.push(path);
        }
    }
}

fn parsed_imports(source: &str) -> Option<Vec<FileImport>> {
    let result = build_ast(source, 0);
    if !result.errors.is_empty() {
        return None;
    }
    Some(
        File {
            id: 0,
            package_id: "corpus".to_string(),
            parse_status: result.status,
            name: "corpus.lis".to_string(),
            display_path: "corpus.lis".to_string(),
            source_path: None,
            source: source.to_string(),
            items: result.ast,
            file_comment: result.file_comment,
        }
        .imports(),
    )
}

#[test]
fn the_scanner_matches_the_parser_over_the_repository_corpus() {
    let root = repository_root();
    let mut files = Vec::new();
    collect_lisette_files(&root, &mut files);
    files.sort();

    let mut compared = 0;
    let mut with_imports = 0;
    for path in &files {
        let Ok(source) = fs::read_to_string(path) else {
            continue;
        };
        let Some(parsed) = parsed_imports(&source) else {
            continue;
        };
        compared += 1;
        with_imports += usize::from(!parsed.is_empty());

        assert_eq!(
            scan_imports(&source, 0),
            parsed,
            "scanner and parser disagree on {}",
            path.display()
        );
    }

    assert!(
        compared > 300 && with_imports > 100,
        "the corpus walk found too little to be meaningful: {compared} files, {with_imports} with imports"
    );
}

fn scanned(source: &str) -> Vec<FileImport> {
    scan_imports(source, 7)
}

fn parsed(source: &str) -> Vec<FileImport> {
    let result = build_ast(source, 7);
    File {
        id: 7,
        package_id: "m".into(),
        parse_status: result.status,
        name: "m.lis".into(),
        display_path: "m.lis".into(),
        source_path: None,
        source: source.to_string(),
        items: result.ast,
        file_comment: result.file_comment,
    }
    .imports()
}

#[track_caller]
fn assert_matches_parser(source: &str) {
    assert_eq!(
        scanned(source),
        parsed(source),
        "scanner and parser disagree on: {source:?}"
    );
}

#[test]
fn every_import_form_matches_the_parser() {
    for source in [
        "",
        "\n\n",
        "import \"go:fmt\"",
        "import \"go:fmt\"\nimport \"math\"\nfn f() {}",
        "import _ \"go:fmt\"\nfn f() {}",
        "import alias \"go:fmt\"\nfn f() {}",
        "import alias\"go:fmt\"\nfn f() {}",
        "import alias\t\"go:fmt\"\nfn f() {}",
        "import alias\u{c}\"go:fmt\"\nfn f() {}",
        "import alias\r\"go:fmt\"\nfn f() {}",
        "import _\u{c}\"go:fmt\"\nfn f() {}",
        "import_alias \"go:fmt\"",
        "//! header\n//! more\n\nimport \"go:fmt\"\nfn f() {}",
        "// note\nimport \"go:fmt\"\n// between\nimport \"go:os\"\n\n/// docs\nfn f() {}",
        "import \"go:fmt\"; import \"go:os\"\nfn f() {}",
        "import\n\"go:fmt\"\nfn f() {}",
        "import // note\n\"go:fmt\"\nfn f() {}",
        "import // note\nalias \"go:fmt\"\nfn f() {}",
        "import /// doc\n\"go:fmt\"\nfn f() {}",
        "import //! file\n\"go:fmt\"\nfn f() {}",
        "import ; \"go:fmt\"\nfn f() {}",
        "import alias // note\n\"go:fmt\"\nfn f() {}",
        "pub import \"go:fmt\"\nfn f() {}",
        "fn f() {}\n",
        "#[test]\nfn f() {}\n",
        "struct S {}\nimport \"go:fmt\"",
        "import \"esc\\\"aped\"\nfn f() {}",
        "#!/usr/bin/env -S lis run\nimport \"go:fmt\"\nfn f() {}",
        "#!/usr/bin/env -S lis run\n\nimport \"go:fmt\"\nimport \"go:os\"\n",
        "#!/usr/bin/env -S lis run\r\nimport \"go:fmt\"\n",
        "#!/usr/bin/env -S lis run\n//! header\n\nimport \"go:fmt\"\n",
        "#![foo]\nimport \"go:fmt\"\n",
        "#!\nimport \"go:fmt\"\n",
        "#!\r\nimport \"go:fmt\"\n",
        "#!/usr/bin/env -S lis run\rimport \"go:fmt\"\n",
        "#!",
    ] {
        assert_matches_parser(source);
    }
}

#[test]
fn a_broken_body_does_not_hide_the_prologue() {
    let source = "import \"go:fmt\"\nfn f() {\n  import \"go:os\"\n}";

    assert_eq!(
        scanned(source)
            .iter()
            .map(|import| import.name.to_string())
            .collect::<Vec<_>>(),
        ["go:fmt"]
    );
    assert!(parsed(source).is_empty());
}

#[test]
fn malformed_imports_produce_none() {
    for source in [
        "import",
        "import alias",
        "import alias\n\"go:fmt\"",
        "import alias\r\n\"go:fmt\"",
        "import \"unterminated",
        "import r\"go:fmt\"",
        "import f\"go:fmt\"",
        "import 42",
        "import /// doc\n\"go:fmt\"",
    ] {
        assert_matches_parser(source);
        assert!(
            scanned(source).is_empty(),
            "expected no import for: {source:?}"
        );
    }
}

#[test]
fn spans_cover_the_keyword_and_the_quoted_path() {
    let source = "import alias \"go:fmt\"";
    let import = scanned(source).pop().unwrap();
    let text = |span: Span| &source[span.byte_offset as usize..span.end() as usize];

    assert_eq!(text(import.span), source);
    assert_eq!(text(import.name_span), "\"go:fmt\"");
    assert_eq!(import.name, "go:fmt");
}

#[test]
fn a_multibyte_escape_keeps_the_scan_on_a_character_boundary() {
    let scanned = scanned("import \"\\é\"\nfn f() {}");

    assert_eq!(scanned.len(), 1);
    assert_eq!(scanned[0].name, "\\é");
}

#[test]
fn oversized_sources_scan_as_empty() {
    let mut source = String::from("import \"go:fmt\"\n");
    source.push_str(&"\n".repeat(MAX_SOURCE_BYTES));

    assert!(scan_imports(&source, 0).is_empty());
}
