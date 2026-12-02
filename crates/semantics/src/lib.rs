#![deny(clippy::too_many_lines)]

mod declare;
mod driver;
mod infer;
mod input;
mod model;
mod settle;
mod task;
mod types;

pub use declare::{Declarer, PackageSource};
pub use driver::run::infer_package;
pub use driver::{
    GoPackageSources, InferenceOutput, PARALLEL_THRESHOLD, cache, package_graph, path, prelude,
    run_inference,
};
pub use input::{
    AnalysisScope, AnalyzeInput, Cancellation, CompilePhase, EntryFile, GoTypedef, ProjectKind,
    RecoverTarget, loader,
};
pub use model::{facts, store};
pub use settle::freeze::{
    FrozenFacts, ObligationReport, RetainedFacts, report_obligations_and_split_facts,
};
pub use settle::post_inference_bounds::check_post_inference_bounds;
pub use task::{TaskState, TypeEnv};
pub use types::{bounds, comparability, inhabitance, promotion, zero};
