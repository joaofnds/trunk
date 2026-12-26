//! The lines a sharing listener keeps saying why it refused a connection.
//!
//! launchd sends the listener's standard error nowhere, so these lines are what is
//! left on the sharing Mac to tell why another Mac was turned away. Each line is the
//! time it was written and a reason, oldest first.

use std::path::{Path, PathBuf};

#[cfg(unix)]
mod log;
#[cfg(all(test, unix))]
pub(super) mod test_reasons;

#[cfg(unix)]
pub(super) use log::Refusals;

const NAME: &str = "sharing-refusals";

#[must_use]
pub(crate) fn within(data: &Path) -> PathBuf {
    data.join(NAME)
}
