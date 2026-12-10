use std::env;
use std::path::{Path, PathBuf};

use deps::is_generated_typedef_path;

#[test]
fn is_generated_typedef_path_matches_only_cache_files() {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    let cache = home.join(".lisette/cache");

    assert!(is_generated_typedef_path(
        &cache.join("prelude-typedefs/lis@v1-abc/prelude.d.lis")
    ));
    assert!(is_generated_typedef_path(
        &cache.join("stdlib-typedefs/lis@v1-abc/darwin_arm64/fmt.d.lis")
    ));
    assert!(is_generated_typedef_path(&home.join(
        "project/target/.lisette/typedefs/lis@v1/github.com/example/lib.d.lis"
    )));
    assert!(!is_generated_typedef_path(
        &home.join("project/src/main.lis")
    ));
    assert!(!is_generated_typedef_path(
        &home.join("project/src/typedefs/lib.d.lis")
    ));
    assert!(!is_generated_typedef_path(Path::new("/etc/passwd")));
}
