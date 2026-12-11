#![deny(clippy::too_many_lines, clippy::unwrap_used)]

mod declare;
mod driver;
mod infer;
mod input;
mod inspect;
mod model;
mod settle;
mod task;
mod types;

pub use declare::{Declarer, PackageSource};
pub use driver::cache::go_stdlib::{GoPackageCache, try_load_go_stdlib_cache};
pub use driver::cache::{EmitStamp, cache_file_name, discard_package_cache, write_emit_stamps};
pub use driver::package_graph::kahn::topological_sort;
pub use driver::package_graph::{DependencyGraph, PackageGraphOptions, Roots, build_package_graph};
pub use driver::path::{DisplayPathBase, relative_to_cwd};
pub use driver::prelude::{parse_and_declare_prelude, parse_and_declare_test_prelude};
pub use driver::run::infer_package;
pub use driver::{
    Analysis, CacheWriteFailure, GoPackageSources, UnreachablePackage, analyze, run_inference,
};
pub use input::loader::{
    DiscoveredPackages, EXTERNAL_TESTS_DIR, ExternalTestFileRejection, FileContent, Files, Loader,
    MemoryLoader, ParseMode, external_test_file_rejection, is_external_test_package,
    is_production_package_file, is_typedef_file,
};
pub use input::{
    AnalysisScope, AnalyzeInput, Cancellation, CompilePhase, EntryFile, GoTypedef, ProjectKind,
    RecoverTarget,
};
pub use inspect::{LintMode, exposed_private_types, run_inspection};
pub use model::PARALLEL_THRESHOLD;
pub use model::facts::{BindingFact, UsageIndex};
pub use model::store::Store;
pub use settle::freeze::{ObligationReport, report_obligations_and_split_facts};
pub use settle::post_inference_bounds::check_post_inference_bounds;
pub use task::TaskState;
pub use types::promotion::{MemberKind, promoted_members};
