#![expect(clippy::print_stderr)]

mod _harness;
#[path = "fast_suite/spec/mod.rs"]
mod spec;
#[path = "fast_suite/ui/mod.rs"]
mod ui;
