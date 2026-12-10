mod go_modules;
mod target;
mod typedef;
mod typedef_index;

pub use go_modules::{
    get_go_stdlib_package_targets, get_go_stdlib_packages, get_go_stdlib_typedef,
};
pub use target::{SUPPORTED_TARGETS, Target, format_targets};
pub use typedef::{HEADER_LINES, declared_package_name, unloadable_package_error};

pub const PRELUDE_GO_MODULE: &str = "github.com/ivov/lisette/prelude";

pub const LIS_PRELUDE_SOURCE: &str = include_str!("../prelude.d.lis");

pub const LIS_TEST_PRELUDE_SOURCE: &str = include_str!("../test_prelude.d.lis");

include!(concat!(env!("OUT_DIR"), "/stdlib_hash.rs"));
