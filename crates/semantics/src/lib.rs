mod analysis;
pub mod cache;
pub mod checker;
pub(crate) mod diagnostics;
pub mod generics;
mod input;
mod model;
pub mod package_graph;
pub mod prelude;
mod types;

pub use analysis::{GoPackageSources, InferenceOutput, PARALLEL_THRESHOLD, run_inference};
pub use input::{
    AnalysisScope, AnalyzeInput, CompilePhase, EntryFile, GoTypedef, ProjectKind, RecoverTarget,
    loader, path,
};
pub use model::{facts, store};
pub use types::zero;
