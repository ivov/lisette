#![deny(clippy::wildcard_enum_match_arm)]
mod abi;
mod calls;
mod control_flow;
mod definitions;
pub(crate) mod driver;
mod expressions;
mod patterns;
pub(crate) mod planner;
pub(crate) mod source_paths;
mod statements;
mod value_plans;
