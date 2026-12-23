//! What a commit's own menu does: checking it out, tagging it, picking, reverting and undoing it.

mod checkout;
mod checkout_commit_when_another_writer_runs_meanwhile;
mod cherry_pick;
mod cherry_pick_lifecycle;
#[path = "../common/mod.rs"]
mod common;
mod fixtures;
mod revert;
mod tags;
mod undo;
mod undo_offer;
mod when_another_writer_runs_meanwhile;
