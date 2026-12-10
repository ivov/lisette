use crate::lsp_harness::{TestClient, completion_items, cursor, offset_of};

const URI: &str = "file:///test.lis";

fn imported(package: &str, source: &str) -> String {
    let use_site = format!("\nfn use_it() {{\n  let _ = {package}.~\n}}\n");
    let (text, line, character) = cursor(&format!("{source}{use_site}"));

    let mut client = TestClient::new();
    client.initialize();
    client.open(URI, &text);
    let response = client
        .completion(URI, line, character)
        .expect("the package's members should complete");
    let qualifier = format!(" · go:{package}");
    let item = completion_items(&response)
        .iter()
        .find(|item| {
            item.detail
                .as_deref()
                .is_some_and(|detail| detail.ends_with(&qualifier))
        })
        .unwrap_or_else(|| panic!("no member of `{package}` in the completion list"));
    let [edit] = item
        .additional_text_edits
        .as_deref()
        .expect("the member should carry its import")
    else {
        panic!("the member should carry one import edit: {item:?}");
    };
    assert_eq!(edit.range.start, edit.range.end);
    client.shutdown();

    let offset = offset_of(&text, edit.range.start);
    let mut result = text[..offset].to_string();
    result.push_str(&edit.new_text);
    result.push_str(&text[offset..]);
    let (clean_use_site, _, _) = cursor(&use_site);
    result
        .strip_suffix(&clean_use_site)
        .expect("the use site stays at the end")
        .to_string()
}

fn with_import(package: &str, source: &str) -> String {
    let result = imported(package, source);
    assert_eq!(
        format::format_source(&result).expect("the result should parse"),
        result,
        "the formatter should leave the inserted import where it is"
    );
    result
}

#[test]
fn a_file_without_imports_takes_the_import_at_the_top() {
    assert_eq!(
        with_import("strings", "fn main() {\n  let name = \"lis\"\n}\n"),
        "import \"go:strings\"\n\nfn main() {\n  let name = \"lis\"\n}\n"
    );
}

#[test]
fn the_import_goes_below_the_dependency_table() {
    assert_eq!(
        with_import(
            "strings",
            "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n\nfn main() {}\n"
        ),
        "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n\nimport \"go:strings\"\n\nfn main() {}\n"
    );
}

#[test]
fn the_import_goes_below_a_dependency_table_with_no_blank_line() {
    assert_eq!(
        with_import(
            "strings",
            "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\nfn main() {}\n"
        ),
        "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\nimport \"go:strings\"\n\nfn main() {}\n"
    );
}

#[test]
fn the_import_goes_below_the_shebang_and_file_comments() {
    assert_eq!(
        with_import(
            "strings",
            "#!/usr/bin/env lis\n\n//! Tools.\n\nfn main() {}\n"
        ),
        "#!/usr/bin/env lis\n\n//! Tools.\n\nimport \"go:strings\"\n\nfn main() {}\n"
    );
}

#[test]
fn the_import_goes_above_a_doc_comment() {
    assert_eq!(
        with_import("strings", "/// Entry point.\nfn main() {}\n"),
        "import \"go:strings\"\n\n/// Entry point.\nfn main() {}\n"
    );
}

#[test]
fn a_comment_on_the_first_declaration_stays_with_it() {
    assert_eq!(
        with_import("strings", "// What main does.\nfn main() {}\n"),
        "import \"go:strings\"\n\n// What main does.\nfn main() {}\n"
    );
}

#[test]
fn a_comment_the_blank_line_detaches_keeps_the_top_of_the_file() {
    assert_eq!(
        with_import(
            "strings",
            "// Copyright 2026 the authors.\n\nfn main() {}\n"
        ),
        "// Copyright 2026 the authors.\n\nimport \"go:strings\"\n\nfn main() {}\n"
    );
}

#[test]
fn the_import_joins_the_go_group_in_sorted_order() {
    let source = "import \"go:fmt\"\nimport \"go:os\"\n\nfn main() {}\n";
    assert_eq!(
        with_import("errors", source),
        "import \"go:errors\"\nimport \"go:fmt\"\nimport \"go:os\"\n\nfn main() {}\n"
    );
    assert_eq!(
        with_import("io", source),
        "import \"go:fmt\"\nimport \"go:io\"\nimport \"go:os\"\n\nfn main() {}\n"
    );
    assert_eq!(
        with_import("strings", source),
        "import \"go:fmt\"\nimport \"go:os\"\nimport \"go:strings\"\n\nfn main() {}\n"
    );
}

#[test]
fn the_import_does_not_take_over_the_next_import_s_comment() {
    assert_eq!(
        with_import(
            "io",
            "import \"go:fmt\"\n// the OS bits\nimport \"go:os\"\n\nfn main() {}\n"
        ),
        "import \"go:fmt\"\nimport \"go:io\"\n// the OS bits\nimport \"go:os\"\n\nfn main() {}\n"
    );
}

#[test]
fn a_comment_the_blank_line_detaches_stays_above_the_block() {
    assert_eq!(
        with_import(
            "errors",
            "// What this file is.\n\nimport \"go:fmt\"\n\nfn main() {}\n"
        ),
        "// What this file is.\n\nimport \"go:errors\"\nimport \"go:fmt\"\n\nfn main() {}\n"
    );
}

#[test]
fn a_file_comment_is_never_displaced() {
    assert_eq!(
        imported("errors", "//! Tools.\nimport \"go:fmt\"\n\nfn main() {}\n"),
        "//! Tools.\nimport \"go:errors\"\nimport \"go:fmt\"\n\nfn main() {}\n"
    );
}

#[test]
fn an_alias_sorts_the_import_by_the_alias_as_the_formatter_does() {
    assert_eq!(
        with_import("os", "import zzz \"go:fmt\"\n\nfn main() {}\n"),
        "import \"go:os\"\nimport zzz \"go:fmt\"\n\nfn main() {}\n"
    );
}

#[test]
fn the_go_group_opens_above_project_imports() {
    assert_eq!(
        with_import("strings", "import \"handlers\"\n\nfn main() {}\n"),
        "import \"go:strings\"\n\nimport \"handlers\"\n\nfn main() {}\n"
    );
}
