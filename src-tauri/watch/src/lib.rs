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
