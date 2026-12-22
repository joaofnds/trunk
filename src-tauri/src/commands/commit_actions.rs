//! The commands that take a commit: check it out, tag it, pick or revert it, reset to it,
//! undo it and redo it.

mod checkout_commit;
mod cherry_pick;
mod head;
mod redo;
mod reflogged_reset;
mod reset;
mod revert;
mod sequencer;
mod tag;
#[cfg(test)]
mod test_repo;
mod undo;

use super::on_repository;

pub(crate) use head::head_if_still;
pub use sequencer::Conclusion;

pub use checkout_commit::*;
pub use cherry_pick::*;
pub use head::*;
pub use redo::*;
pub use reset::*;
pub use revert::*;
pub use tag::*;
pub use undo::*;
