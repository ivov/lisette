#![deny(
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::redundant_clone,
    clippy::assigning_clones,
    clippy::implicit_clone,
    clippy::clone_on_ref_ptr,
    clippy::needless_pass_by_ref_mut,
    clippy::unused_self,
    clippy::match_same_arms,
    clippy::indexing_slicing,
    clippy::string_slice
)]

mod features;
pub mod protocol;
mod runtime;
mod workspace;

pub use runtime::server::serve;
pub use runtime::session::Session;
