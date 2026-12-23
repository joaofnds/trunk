// Each `tests/test_*.rs` file is a separate crate, so scaffolding used by only
// some test crates shows up as dead_code in the others. This is shared by design.
#![allow(dead_code)]

pub mod application;
pub mod assertions;
pub mod builder;
pub mod calls;
pub mod conflicts;
pub mod context;
pub mod deadlines;
pub mod drivers;
pub mod exports;
#[cfg(unix)]
pub mod fifo;
pub mod goldens;
pub mod graph_shapes;
#[cfg(unix)]
pub mod hooks;
#[cfg(unix)]
pub mod program;
pub mod repository_manifest;
pub mod review_schema;
pub mod rows;
pub mod rule_inputs;
#[cfg(unix)]
pub mod serve;
pub mod snapshots;
pub mod walk;
