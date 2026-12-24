//! The window requests a transition, and never chooses a key, a URL or an installer.

mod updates_abort;
mod updates_cancel;
mod updates_check;
mod updates_download;
mod updates_drained;
mod updates_enable;
mod updates_install;
mod updates_prepare;
mod updates_ready;
mod updates_resume;
mod updates_status;

use trunk_git::error::{Code, TrunkError};

pub(crate) use updates_abort::*;
pub(crate) use updates_cancel::*;
pub(crate) use updates_check::*;
pub(crate) use updates_download::*;
pub(crate) use updates_drained::*;
pub(crate) use updates_enable::*;
pub(crate) use updates_install::*;
pub(crate) use updates_prepare::*;
pub(crate) use updates_ready::*;
pub(crate) use updates_resume::*;
pub(crate) use updates_status::*;

fn stopped(message: &str) -> TrunkError {
    TrunkError::new(Code::SpawnError, message)
}
