#![deny(
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::string_slice
)]

mod features;
pub mod protocol;
mod runtime;
mod workspace;

pub use runtime::server::serve;
pub use runtime::session::Session;
