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

mod comments;
mod document;
mod format_source;
mod formatter;
mod import_order;

pub use format_source::format_source;
pub use import_order::import_sort_key;
