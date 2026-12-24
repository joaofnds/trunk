//! The lines a sharing listener keeps saying why it refused a connection.
//!
//! launchd sends the listener's standard error nowhere, so these lines are what is
//! left on the sharing Mac to tell why another Mac was turned away. Each line is the
//! time it was written and a reason, oldest first.

use std::path::{Path, PathBuf};

#[cfg(unix)]
mod log;

#[cfg(unix)]
pub(super) use log::Refusals;

/// The file's name in the released build's data directory, beside the last-exit line.
const NAME: &str = "sharing-refusals";

/// Where the log is kept in the data folder `data`.
#[must_use]
pub(crate) fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}
