pub mod batch;
mod changes;
pub mod error;
mod follower;
pub mod git_dirs;
mod ignores;
mod pacer;
pub mod registration;
mod roots;
#[cfg(feature = "test-util")]
pub mod settled;
#[cfg(test)]
mod test_changes;
pub mod watch;
mod writers;
