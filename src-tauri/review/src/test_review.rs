//! What a test writes a review with.

mod comment;
#[cfg(test)]
mod other_writer;
#[cfg(test)]
mod review_repo;
mod stale_marker;

pub use comment::{Comment, diff_lines, lines_of, run_of};
#[cfg(test)]
pub(crate) use other_writer::writing_elsewhere;
#[cfg(test)]
pub(crate) use review_repo::{ReviewRepo, member};
pub use stale_marker::mark_stale;
