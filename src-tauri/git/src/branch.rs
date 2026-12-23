//! Making, checking out, renaming, deleting and putting back local branches.

mod check_out;
mod check_out_remote;
mod create;
mod delete;
mod deletions;
mod rename;
mod restore;
mod settings_edit;
mod unique_commits;

pub use check_out::check_out;
pub use check_out_remote::check_out_remote;
pub use create::create;
pub use delete::{DeletedBranch, delete, delete_again, delete_with_worktree};
pub use deletions::Deletions;
pub use rename::rename;
pub use restore::restore;
pub use unique_commits::commits_only_on;
