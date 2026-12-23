//! Listing, checking out, creating, renaming and deleting branches, on a real
//! repository.

mod checking_out;
mod checking_out_a_remote_branch;
mod commits_only_on;
#[path = "../common/mod.rs"]
mod common;
mod creating;
mod creating_a_branch_over_uncommitted_changes;
mod deleting;
mod deleting_a_branch_a_linked_worktree_holds;
mod fixtures;
mod listing;
mod listing_remote_branches;
mod redoing;
mod renaming;
mod resolving;
mod restoring;
mod when_another_writer_runs_meanwhile;
