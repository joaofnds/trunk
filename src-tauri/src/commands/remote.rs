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

pub(crate) use cancel_remote_op::*;
pub(crate) use delete_remote_branch::*;
pub(crate) use delete_remote_tag::*;
pub(crate) use get_push_target::*;
pub(crate) use git_fetch::*;
pub(crate) use git_fetch_background::*;
pub(crate) use git_pull::*;
pub(crate) use git_push::*;
pub(crate) use git_push_force::*;
pub(crate) use git_push_publish::*;
pub(crate) use list_remotes::*;
pub(crate) use publish_branch::*;
pub(crate) use push_branch::*;
pub(crate) use push_tag::*;
