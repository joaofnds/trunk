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

pub use updates_abort::*;
pub use updates_cancel::*;
pub use updates_check::*;
pub use updates_download::*;
pub use updates_drained::*;
pub use updates_enable::*;
pub use updates_install::*;
pub use updates_prepare::*;
pub use updates_ready::*;
pub use updates_resume::*;
pub use updates_status::*;

fn stopped(message: &str) -> TrunkError {
    TrunkError::new(Code::SpawnError, message)
}
