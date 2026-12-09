#![deny(clippy::wildcard_enum_match_arm)]
pub(crate) mod cleanup;
pub(crate) mod function_literals;
pub(crate) mod hygiene;
pub(crate) mod locals;
pub(crate) mod source_reuse;
pub(crate) mod verify;
