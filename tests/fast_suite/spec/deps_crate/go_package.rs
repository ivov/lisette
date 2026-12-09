use std::path::Path;

use deps::{GoModule, GoPackage, Replacement, ReplacementTarget, Target};

#[test]
fn typedef_path_uses_replaced_layout_keyed_by_replacement_identity() {
    let target = Target::new("linux", "amd64");
    let pkg = GoPackage {
        module: GoModule {
            path: "example.com/dragon",
            version: "v0.0.0",
            replacement: Some(ReplacementTarget::Module(Replacement {
                path: "fork.example/dragon",
                version: "v1.2.0",
            })),
        },
        package: "example.com/dragon/server",
    };
    let path = pkg.typedef_path(Path::new("/base"), target);
    assert_eq!(
        path,
        Path::new(
            "/base/linux_amd64/replaced/example.com/dragon/module/fork.example/dragon@v1.2.0/server/server.d.lis"
        )
    );
}

#[test]
fn typedef_path_uses_versionless_local_layout_for_local_directory() {
    let target = Target::new("linux", "amd64");
    let pkg = GoPackage {
        module: GoModule {
            path: "example.com/me/foo",
            version: "v0.0.0",
            replacement: Some(ReplacementTarget::LocalDirectory),
        },
        package: "example.com/me/foo/server",
    };
    let path = pkg.typedef_path(Path::new("/base"), target);
    assert_eq!(
        path,
        Path::new("/base/linux_amd64/replaced/example.com/me/foo/local/server/server.d.lis")
    );
}
