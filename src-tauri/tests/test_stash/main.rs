//! Saving, listing, restoring and dropping stashes.

#[path = "../common/mod.rs"]
mod common;
mod fixtures;
mod list_and_restore;
mod restore_over_staged;
mod save;
mod save_cleanup;
mod save_part_of_a_file;
mod stash_identity;
mod when_another_writer_runs_meanwhile;
