use std::collections::BTreeMap;

use deps::{GoDependency, ReplacementSource, parse_dependency_table, validate_script_entry};

fn table(text: &str) -> BTreeMap<String, GoDependency> {
    parse_dependency_table(text)
        .unwrap_or_else(|error| panic!("{}", error.message))
        .into_dependencies()
}

#[test]
fn reads_every_shape_a_manifest_holds() {
    let deps = table(
        "[dependencies.go]\n\"go.uber.org/zap\" = \"v1.28.0\"\n\"go.uber.org/multierr\" = { version = \"v1.10.0\", via = [\"go.uber.org/zap\"] }\n",
    );

    assert_eq!(deps.len(), 2);
    assert_eq!(
        deps["go.uber.org/multierr"].via(),
        Some(["go.uber.org/zap".to_string()].as_slice())
    );
}

#[test]
fn an_entry_span_covers_key_and_value() {
    let text = "[dependencies.go]\n\"a.b/c\" = \"v1.0.0\"\n\"d.e/f\" = { version = \"v2.0.0\" }\n";
    let table = parse_dependency_table(text).ok().unwrap();

    assert_eq!(
        &text[table.dependency_span("a.b/c").unwrap().clone()],
        "\"a.b/c\" = \"v1.0.0\""
    );
    assert_eq!(
        &text[table.dependency_span("d.e/f").unwrap().clone()],
        "\"d.e/f\" = { version = \"v2.0.0\" }"
    );
}

#[test]
fn an_empty_table_is_not_an_error() {
    assert!(table("[dependencies.go]\n").is_empty());
}

#[test]
fn a_toml_error_carries_a_range() {
    let error = parse_dependency_table("[dependencies.go]\n\"x.y/z\" = \n").unwrap_err();

    assert!(error.range.is_some());
}

#[test]
fn other_sections_are_rejected_by_name() {
    for text in [
        "[project]\nname = \"x\"\n",
        "[dependencies.rust]\n\"x\" = \"1\"\n",
    ] {
        let error = parse_dependency_table(text).unwrap_err();
        assert!(error.message.contains("only `[dependencies.go]`"), "{text}");
    }
}

fn remote(version: &str) -> GoDependency {
    GoDependency::Remote {
        version: version.to_string(),
        via: None,
    }
}

#[test]
fn script_entries_must_be_exact_and_well_formed() {
    assert!(validate_script_entry("github.com/google/uuid", &remote("v1.6.0")).is_ok());
    assert!(
        validate_script_entry(
            "github.com/docker/docker",
            &remote("v20.10.24+incompatible")
        )
        .is_ok()
    );

    assert!(validate_script_entry("fmt", &remote("v1.0.0")).is_err());
    assert!(validate_script_entry("github.com//x", &remote("v1.0.0")).is_err());
    assert!(validate_script_entry("github.com/google/uuid", &remote("latest")).is_err());
    assert!(validate_script_entry("github.com/google/uuid", &remote("v1")).is_err());
    assert!(validate_script_entry("example.com/lib/v2", &remote("v1.0.0")).is_err());
}

#[test]
fn a_nested_module_is_an_ordinary_entry() {
    for (module_path, version) in [
        ("go.opentelemetry.io/otel", "v1.32.0"),
        ("go.opentelemetry.io/otel/sdk/metric", "v1.32.0"),
    ] {
        assert!(validate_script_entry(module_path, &remote(version)).is_ok());
    }
}

#[test]
fn a_replace_is_project_only() {
    let dep = GoDependency::Replaced {
        source: ReplacementSource::Local {
            path: "../local".to_string(),
        },
        via: None,
    };

    assert!(validate_script_entry("example.com/lib", &dep).is_err());
}
