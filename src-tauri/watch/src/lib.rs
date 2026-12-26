pub mod batch;
mod changes;
pub mod error;
mod follower;
#[cfg(any(test, feature = "test-util"))]
pub mod following;
pub mod git_dirs;
mod ignores;
mod pacer;
pub mod registration;
mod roots;
#[cfg(feature = "test-util")]
pub mod settled;
#[cfg(test)]
mod test_changes;
#[cfg(test)]
mod test_times;
pub mod watch;
mod writers;
