//! What moves a repository's history by running the user's own git, and the operation such
//! a step leaves in progress when it stops.

pub mod cherry_pick;
pub mod commit;
pub mod in_progress;
pub mod interactive_rebase;
pub mod merge;
pub(crate) mod prepared_message;
pub mod rebase;
mod rebase_files;
pub mod reset;
pub mod revert;
mod sequencer;
#[cfg(test)]
mod test_repo;
pub mod undo;

pub use sequencer::{Conclusion, Sequencer};
