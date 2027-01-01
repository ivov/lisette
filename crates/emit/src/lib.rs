#![deny(clippy::too_many_lines)]

#[macro_use]
mod lookup;
mod finish;
mod lowering;
mod output;
mod target;

pub use lowering::driver::EmitOptions;
pub use lowering::planner::Planner;
pub use lowering::source_paths::SourcePaths;
pub use output::render::output_file::OutputFile;
pub use target::names::go_name::go_test_function_name;
pub use target::names::go_name::root_package_name;

pub const BUILD_HASH: u64 = include!(concat!(env!("OUT_DIR"), "/build_hash.rs"));
