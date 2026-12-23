//! What moves a repository's history by running the user's own git.

pub mod cherry_pick;
pub mod commit;
pub mod reset;
pub mod revert;
mod sequencer;
#[cfg(test)]
mod test_repo;
pub mod undo;

pub use sequencer::{Conclusion, Sequencer};
