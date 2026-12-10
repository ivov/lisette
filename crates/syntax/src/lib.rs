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

pub mod ast;
pub mod attributes;
pub mod casing;
pub mod collections;
pub mod constant;
pub mod containment;
pub mod cycle_walk;
pub mod dependency_block;
pub mod display_form;
pub mod doc_text;
pub mod go_names;
pub mod go_platform;
pub mod imports;
pub mod lex;
pub mod package_id;
pub mod parse;
pub mod parse_error;
pub mod program;
pub mod resolution;
pub mod stringify;
pub mod struct_tags;
pub mod type_queries;
pub mod types;

pub use ecow::EcoString;
pub use package_id::{ENTRY_PACKAGE_ID, ROOT_IMPORT};
pub use parse::{FileParseStatus, build_ast, build_ast_recovering};
pub use parse_error::ParseError;

#[cfg(target_pointer_width = "64")]
mod size_assertions {
    use std::mem::size_of;
    const _: () = assert!(size_of::<super::ast::Expression>() == 312);
    const _: () = assert!(size_of::<super::ast::Pattern>() == 160);
    const _: () = assert!(size_of::<super::types::Type>() == 40);
    const _: () = assert!(size_of::<super::ast::Span>() == 12);
}
