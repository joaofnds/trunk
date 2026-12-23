//! The commands that talk to a repository's remotes.

mod cancel_remote_op;
mod delete_remote_branch;
mod delete_remote_tag;
mod get_push_target;
mod git_fetch;
mod git_fetch_background;
mod git_pull;
mod git_push;
mod git_push_force;
mod git_push_publish;
mod list_remotes;
mod publish_branch;
mod push_branch;
mod push_tag;

use super::on_repository;

pub use cancel_remote_op::*;
pub use delete_remote_branch::*;
pub use delete_remote_tag::*;
pub use get_push_target::*;
pub use git_fetch::*;
pub use git_fetch_background::*;
pub use git_pull::*;
pub use git_push::*;
pub use git_push_force::*;
pub use git_push_publish::*;
pub use list_remotes::*;
pub use publish_branch::*;
pub use push_branch::*;
pub use push_tag::*;
