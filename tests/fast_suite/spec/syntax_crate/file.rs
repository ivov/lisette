use syntax::ast::{ImportAlias, Span};
use syntax::imports::FileImport;
use syntax::package_id::go_import_default_name;
use syntax::program::SourceFileKind;

fn import(raw: &str) -> FileImport {
    let span = Span::new(0, 7, raw.len() as u32 + 2);
    FileImport {
        name: raw.into(),
        name_span: span,
        alias: None,
        span,
    }
}

#[test]
fn an_import_path_is_kept_whole() {
    assert_eq!(
        import("go:github.com/google/uuid").name,
        "go:github.com/google/uuid"
    );
    assert_eq!(
        import("go:github.com/google/uuid@v1.6.0").name,
        "go:github.com/google/uuid@v1.6.0"
    );
    assert_eq!(import("helper@v1.0.0").name, "helper@v1.0.0");
}

#[test]
fn a_blank_alias_is_preserved() {
    let span = Span::new(0, 0, 1);
    let blank = FileImport {
        name: "go:fmt".into(),
        name_span: span,
        alias: Some(ImportAlias::Blank(span)),
        span,
    };

    assert!(matches!(blank.alias, Some(ImportAlias::Blank(_))));
}

#[test]
fn default_names_come_from_the_last_segment() {
    assert_eq!(go_import_default_name("go:github.com/google/uuid"), "uuid");
    assert_eq!(go_import_default_name("go:encoding/json"), "json");
}

#[test]
fn major_version_suffix_resolves_to_preceding_segment() {
    assert_eq!(go_import_default_name("github.com/pion/sdp/v3"), "sdp");
    assert_eq!(
        go_import_default_name("go:github.com/pion/webrtc/v4"),
        "webrtc"
    );
    assert_eq!(
        go_import_default_name("go:github.com/pion/transport/v4"),
        "transport"
    );
}

#[test]
fn non_version_last_segment_is_kept() {
    assert_eq!(go_import_default_name("go:strings"), "strings");
    assert_eq!(
        go_import_default_name("go:github.com/pion/datachannel"),
        "datachannel"
    );
    assert_eq!(
        go_import_default_name("go:github.com/pion/transport/v4/packetio"),
        "packetio"
    );
}

#[test]
fn v0_and_v1_are_ordinary_segments() {
    assert_eq!(go_import_default_name("go:k8s.io/api/core/v1"), "v1");
    assert_eq!(go_import_default_name("go:example.com/pkg/v0"), "v0");
}

#[test]
fn dotted_version_suffix_is_not_a_major_version_segment() {
    assert_eq!(go_import_default_name("go:gopkg.in/yaml.v3"), "yaml.v3");
}

#[test]
fn version_like_segment_without_preceding_segment_is_kept() {
    assert_eq!(go_import_default_name("v2"), "v2");
    assert_eq!(go_import_default_name("go:v2"), "v2");
}

#[test]
fn bare_v_or_non_numeric_is_not_a_version() {
    assert_eq!(go_import_default_name("go:example.com/foo/v"), "v");
    assert_eq!(go_import_default_name("go:example.com/foo/vx"), "vx");
}

#[test]
fn only_production_files_emit_go() {
    assert!(SourceFileKind::of("a.lis").emits_go());
    assert!(!SourceFileKind::of("a.d.lis").emits_go());
    assert!(!SourceFileKind::of("a.test.lis").emits_go());
    assert!(!SourceFileKind::of("a.go").emits_go());
}

#[test]
fn source_file_suffixes_are_checked_only_by_source_file_kind() {
    use std::fs;
    use std::path::Path;

    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates");
    let patterns = [
        "ends_with(\".lis\")",
        "ends_with(\".d.lis\")",
        "ends_with(\".test.lis\")",
        "ends_with(\"_test.lis\")",
        "== \"lis\"",
    ];
    let mut offenders = Vec::new();
    let mut stack = vec![crates];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if name != "tests" && name != "target" {
                    stack.push(path);
                }
                continue;
            }
            if !name.ends_with(".rs") || name == "build.rs" || path.ends_with("program/file.rs") {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            let production = source.split("#[cfg(test)]").next().unwrap_or("");
            for pattern in patterns {
                if production.contains(pattern) {
                    offenders.push(format!("{}: {}", path.display(), pattern));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "use SourceFileKind::of: {offenders:#?}"
    );
}
