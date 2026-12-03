mod diagnostic;
mod fix;
mod graphical;
mod lint_registry;
mod sink;

pub mod attribute;
pub mod embed;
pub mod emit;
pub mod infer;
pub mod lint;
pub mod package_graph;
pub mod pattern;
pub mod render;

pub use diagnostic::{IndexedSource, LisetteDiagnostic, stacked_rows};
pub use fix::{Edit, Fix, FixApplicationOutcome, apply_fixes};
pub use sink::{DiagnosticCheckpoint, LocalSink};

pub use lint::{IssueKind, UnusedExpressionKind};
pub use lint_registry::Lint;
