//! Telling when a repository changed on disk: what an event of the file system changed,
//! what a changed path is to a view of the repository, which worktree paths git ignores,
//! which paths a watch registers and how, who is midway through writing the repository,
//! and when a batch of changes goes out.

pub mod changes;
pub mod git_dirs;
pub mod ignores;
pub mod pacer;
pub mod registration;
pub mod roots;
#[cfg(feature = "test-util")]
pub mod settled;
pub mod writers;
