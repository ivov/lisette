#![deny(
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::redundant_clone,
    clippy::assigning_clones,
    clippy::implicit_clone,
    clippy::clone_on_ref_ptr,
    clippy::needless_pass_by_ref_mut,
    clippy::unused_self,
    clippy::match_same_arms
)]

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
