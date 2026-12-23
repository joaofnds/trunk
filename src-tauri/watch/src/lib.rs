//! Telling when a repository changed on disk: a watch that registers the repository's
//! paths, reads what each file system event changed, drops what no view of the repository
//! shows, waits out whoever is midway through writing it, and hands on what is left in
//! paced batches.

pub mod batch;
pub mod changes;
pub mod error;
mod follower;
pub mod git_dirs;
mod ignores;
mod pacer;
pub mod registration;
pub mod roots;
#[cfg(feature = "test-util")]
pub mod settled;
pub mod watch;
mod writers;
