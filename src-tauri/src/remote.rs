//! What the user asks of a repository's remotes, run by their own git one at a time.

pub mod branch;
mod command;
pub mod confirmed_push;
pub mod fetch;
mod git_error;
pub mod pull;
pub mod push;
mod push_target;
pub mod tag;

pub use command::RemoteCommand;
pub use confirmed_push::ConfirmedPush;
pub use git_error::classify_git_error;
pub use pull::PullStrategy;
pub use push_target::PushTarget;
pub use tag::TagOnRemote;
