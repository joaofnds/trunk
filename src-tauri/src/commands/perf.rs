//! The commands the frontend records its timing samples through, in a debug build.

mod perf_append;
mod perf_reset;

pub use perf_append::*;
pub use perf_reset::*;
