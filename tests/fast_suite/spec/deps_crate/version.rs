use deps::{check_version_matches_path, is_exact_version, placeholder_require_version};

#[test]
fn check_version_matches_path_enforces_major_suffix() {
    assert!(
        check_version_matches_path("github.com/hashicorp/consul", "v2.1.0+incompatible").is_ok()
    );
    assert!(
        check_version_matches_path("github.com/docker/docker", "v20.10.24+incompatible").is_ok()
    );
    assert!(
        check_version_matches_path("gopkg.in/check.v1", "v0.0.0-20161208181325-20d25e280405")
            .is_ok()
    );
    assert!(check_version_matches_path("gopkg.in/pkg.v3-unstable", "v3.1.0").is_ok());
    assert!(check_version_matches_path("github.com/you/mux", "v2.1.0+build.1").is_err());
    assert!(check_version_matches_path("example.com/lib/v2", "v2.3.0").is_ok());
    assert!(check_version_matches_path("example.com/lib/v2", "v1.0.0").is_err());
    assert!(check_version_matches_path("gopkg.in/yaml.v3", "v3.1.0").is_ok());
    assert!(check_version_matches_path("gopkg.in/yaml.v3", "v2.0.0").is_err());
    assert!(check_version_matches_path("github.com/you/mux", "v1.5.0").is_ok());
    assert!(check_version_matches_path("github.com/you/mux", "v0.0.0-20260101000000-abc").is_ok());
    assert!(check_version_matches_path("github.com/you/mux", "v3.1.0").is_err());
}

#[test]
fn synthetic_require_version_is_major_matched() {
    assert_eq!(
        placeholder_require_version("github.com/df-mc/dragonfly"),
        "v0.0.0"
    );
    assert_eq!(placeholder_require_version("example.com/lib/v2"), "v2.0.0");
    assert_eq!(
        placeholder_require_version("example.com/lib/v10"),
        "v10.0.0"
    );
    assert_eq!(placeholder_require_version("example.com/lib/v1"), "v0.0.0");
    assert_eq!(placeholder_require_version("example.com/vault"), "v0.0.0");
    assert_eq!(placeholder_require_version("gopkg.in/yaml.v2"), "v2.0.0");
    assert_eq!(
        placeholder_require_version("gopkg.in/user/pkg.v3"),
        "v3.0.0"
    );
}

#[test]
fn accepts_go_module_versions() {
    for version in [
        "v1.6.0",
        "v0.0.0-20191109021931-daa7c04131f5",
        "v2.1.0+incompatible",
        "v1.2.3-rc.1",
        "v1.2.3+001",
        "v0.21.0",
    ] {
        assert!(is_exact_version(version), "{version}");
    }
}

#[test]
fn rejects_inexact_or_malformed_versions() {
    for version in [
        "latest",
        "master",
        "",
        "v1",
        "v1.6",
        "1.6.0",
        "vx.y.z",
        "v01.2.3",
        "v1.2.3-",
        "v1.2.3+",
        "v1.2.3-rc..1",
        "v1.2.3-rc_1",
        "v1.2.3-01",
        "v1.2.3-rc.007",
        "v1.2.3.4",
        "v-1.2.3",
    ] {
        assert!(!is_exact_version(version), "{version}");
    }
}
