//! The commands on local, remote-tracking and deleted branches.

mod checkout;
mod checkout_remote;
mod create;
mod delete;
mod deletions;
mod fast_forward;
mod hold;
mod list;
mod rename;
mod resolve;
mod restore;
mod settings_edit;
mod unique_commits;

use super::on_repository;

pub(crate) use checkout::checkout_safely;
pub use deletions::Deletions;

pub use checkout::*;
pub use checkout_remote::*;
pub use create::*;
pub use delete::*;
pub use fast_forward::*;
pub use hold::*;
pub use list::*;
pub use rename::*;
pub use resolve::*;
pub use restore::*;
pub use unique_commits::*;
