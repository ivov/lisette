use syntax::dependency_block::{DependencyBlock, scan_dependency_blocks};

fn only(source: &str) -> DependencyBlock {
    let mut blocks = scan_dependency_blocks(source, 0);
    assert_eq!(blocks.len(), 1, "expected one block in {source:?}");
    blocks.remove(0)
}

#[test]
fn reads_a_table_after_a_shebang() {
    let source = "#!/usr/bin/env lis\n\n// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n\nimport \"go:fmt\"\n";
    let block = only(source);

    assert_eq!(block.text, "[dependencies.go]\n\"x.y/z\" = \"v1.0.0\"\n");
}

#[test]
fn the_header_is_recognised_whatever_surrounds_it() {
    for header in [
        "// [dependencies.go]",
        "//[dependencies.go]",
        "//   [dependencies.go]",
        "// [dependencies.go]   ",
        "//\t[dependencies.go]\t",
    ] {
        let source = format!("{}\n// \"x.y/z\" = \"v1.0.0\"\n", header);
        let blocks = scan_dependency_blocks(&source, 0);

        assert_eq!(blocks.len(), 1, "not found in {header:?}");
        assert!(blocks[0].text.contains("x.y/z"), "empty in {header:?}");
    }
}

#[test]
fn reads_a_table_with_no_shebang_and_no_leading_space() {
    let source = "//[dependencies.go]\n//\"x.y/z\" = \"v1.0.0\"\n";
    let block = only(source);

    assert_eq!(block.text, "[dependencies.go]\n\"x.y/z\" = \"v1.0.0\"\n");
}

#[test]
fn a_blank_line_ends_the_block() {
    let source = "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n\n// \"x.y/w\" = \"v2.0.0\"\n";
    let block = only(source);

    assert!(!block.text.contains("x.y/w"));
}

#[test]
fn a_file_doc_comment_does_not_open_or_extend_a_block() {
    let source = "//! A script.\n// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n//! trailing\n";
    let block = only(source);

    assert_eq!(block.text, "[dependencies.go]\n\"x.y/z\" = \"v1.0.0\"\n");
}

#[test]
fn a_comment_after_code_is_not_a_block() {
    let source = "import \"go:fmt\"\n\n// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n";

    assert!(scan_dependency_blocks(source, 0).is_empty());
}

#[test]
fn two_blocks_are_both_returned() {
    let source = "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\n\n// [dependencies.go]\n// \"x.y/w\" = \"v2.0.0\"\n";

    assert_eq!(scan_dependency_blocks(source, 0).len(), 2);
}

#[test]
fn maps_a_toml_range_back_to_the_source() {
    let source = "#!/usr/bin/env lis\n\n// [dependencies.go]\n//   \"x.y/z\" = \"bad\"\n";
    let block = only(source);
    let value = block.text.find("\"bad\"").unwrap();
    let span = block.map_span(value..value + 5, 0);

    let start = span.byte_offset as usize;
    assert_eq!(&source[start..start + span.byte_length as usize], "\"bad\"");
}

#[test]
fn a_range_crossing_a_line_break_stops_at_the_break() {
    let source = "// [dependencies.go]\n// \"x.y/z\" = [\n//   1, 2,\n";
    let block = only(source);
    let entry = block.text.find("\"x.y/z\"").unwrap();
    let span = block.map_span(entry..block.text.len(), 0);

    let start = span.byte_offset as usize;
    let underlined = &source[start..start + span.byte_length as usize];
    assert_eq!(underlined, "\"x.y/z\" = [");
}

#[test]
fn the_span_covers_the_whole_block() {
    let source = "// [dependencies.go]\n// \"x.y/z\" = \"v1.0.0\"\nimport \"go:fmt\"\n";
    let block = only(source);
    let start = block.span.byte_offset as usize;
    let text = &source[start..start + block.span.byte_length as usize];

    assert!(text.starts_with("// [dependencies.go]"));
    assert!(text.trim_end().ends_with("\"v1.0.0\""));
}
