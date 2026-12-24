//! The commands the frontend records its timing samples through, in a debug build.

mod perf_append;
mod perf_reset;

pub(crate) use perf_append::*;
pub(crate) use perf_reset::*;
