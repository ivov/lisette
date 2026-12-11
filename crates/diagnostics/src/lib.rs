#![deny(clippy::too_many_lines, clippy::unwrap_used)]

mod model;

pub mod attribute;
pub mod emit;
pub mod infer;
pub mod lint;
pub mod parse;
pub mod render;
pub mod resolve;
pub mod text;

pub use model::diagnostic::{IndexedSource, LisetteDiagnostic, stacked_rows};
pub use model::fix::{Edit, Fix, apply_fixes, drop_fixes_that_change_comments};
pub use model::lint_registry::Lint;
pub use model::sink::LocalSink;
