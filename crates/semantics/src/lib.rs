#![deny(clippy::too_many_lines, clippy::unwrap_used)]

mod declare;
mod driver;
mod infer;
mod input;
mod model;
mod settle;
mod task;
mod types;

pub use declare::{Declarer, PackageSource};
pub use driver::cache::go_stdlib::{GoPackageCache, try_load_go_stdlib_cache};
pub use driver::cache::{
    CompiledPackage, EmitStamp, apply_emit_stamps, cache_file_name, clear_emit_stamps,
    discard_package_cache, save_package_cache,
};
pub use driver::package_graph::kahn::topological_sort;
pub use driver::package_graph::{DependencyGraph, PackageGraphOptions, Roots, build_package_graph};
pub use driver::path::{DisplayPathBase, relative_to_cwd};
pub use driver::prelude::{parse_and_declare_prelude, parse_and_declare_test_prelude};
pub use driver::run::infer_package;
pub use driver::{GoPackageSources, InferenceOutput, PARALLEL_THRESHOLD, run_inference};
pub use input::loader::{
    DiscoveredPackages, EXTERNAL_TESTS_DIR, ExternalTestFileRejection, FileContent, Files, Loader,
    MemoryLoader, ParseMode, external_test_file_rejection, is_external_test_package,
    is_production_package_file, is_typedef_file,
};
pub use input::{
    AnalysisScope, AnalyzeInput, Cancellation, CompilePhase, EntryFile, GoTypedef, ProjectKind,
    RecoverTarget,
};
pub use model::facts::{BindingFact, Facts, Selections, Usage, UsageFacts, UsageIndex};
pub use model::store::{ClosedDomain, ClosedMember, DomainValue, ENTRY_FILE_ID, Store};
pub use settle::freeze::{
    FrozenFacts, ObligationReport, RetainedFacts, report_obligations_and_split_facts,
};
pub use settle::post_inference_bounds::check_post_inference_bounds;
pub use task::{TaskState, TypeEnv};
pub use types::comparability::{never_comparable_reason, not_comparable_reason};
pub use types::inhabitance::{
    InhabitanceCache, is_inhabited, is_struct_inhabited, is_variant_inhabited,
};
pub use types::promotion::{
    MemberKind, SelectorResolution, has_direct_embed, promoted_members, resolve_selector,
};
pub use types::zero::{MapZero, has_zero};
