//! launchd, asked about the listener's job and told to change it.

use std::future::Future;
use std::path::{Path, PathBuf};

use trunk_git::error::TrunkError;

use super::program::{answered, said, succeeded, unanswered};
use crate::sharing::agent::LABEL;

const LAUNCHCTL: &str = "/bin/launchctl";

/// What `launchctl print` exits with for a job launchd does not have loaded
/// (`docs/architecture/serve-wire.md`, under Sharing by hand).
const NOT_LOADED: i32 = 113;

pub(super) struct Launchd {
    /// Its domain for this account's login session, `gui/<uid>`.
    pub(super) domain: String,
    /// The program that asks it about the listener's job and changes it.
    pub(super) program: PathBuf,
}

impl Launchd {
    pub(super) fn of_this_account() -> Self {
        // SAFETY: getuid takes nothing and cannot fail.
        #[cfg(unix)]
        let uid = unsafe { libc::getuid() };
        #[cfg(not(unix))]
        let uid = 0;

        Self {
            domain: format!("gui/{uid}"),
            program: LAUNCHCTL.into(),
        }
    }

    pub(super) async fn loaded(
        &self,
        expired: impl Future<Output = ()>,
    ) -> Result<bool, TrunkError> {
        // Only the exit status is read, since `man launchctl` says the output of
        // print is not an interface.
        let printed = answered(&self.program, &["print", &self.job()], expired).await?;

        loaded_from(printed.status.code(), || said(&printed))
    }

    pub(super) async fn disabled(
        &self,
        expired: impl Future<Output = ()>,
    ) -> Result<bool, TrunkError> {
        let printed = answered(&self.program, &["print-disabled", &self.domain], expired).await?;
        succeeded(&printed)?;

        Ok(is_disabled(&String::from_utf8_lossy(&printed.stdout)))
    }

    pub(super) async fn bootstrap(
        &self,
        plist: &Path,
        expired: impl Future<Output = ()>,
    ) -> Result<(), TrunkError> {
        let plist = plist.display().to_string();
        let arguments = ["bootstrap", &self.domain, &plist];

        succeeded(&answered(&self.program, &arguments, expired).await?)
    }

    pub(super) async fn bootout(
        &self,
        expired: impl Future<Output = ()>,
    ) -> Result<(), TrunkError> {
        let arguments = ["bootout", &self.job()];

        succeeded(&answered(&self.program, &arguments, expired).await?)
    }

    fn job(&self) -> String {
        format!("{}/{LABEL}", self.domain)
    }
}

/// Whether the job `launchctl print` exited with `code` about is loaded, or why
/// that cannot be told from it.
fn loaded_from(code: Option<i32>, said: impl FnOnce() -> String) -> Result<bool, TrunkError> {
    match code {
        Some(0) => Ok(true),
        Some(NOT_LOADED) => Ok(false),
        _ => Err(unanswered(format!(
            "launchd could not say whether the listener's job is loaded: {}",
            said()
        ))),
    }
}

/// Whether `printed`, what `launchctl print-disabled` prints, lists the listener's
/// label as turned off.
fn is_disabled(printed: &str) -> bool {
    let quoted = format!("\"{LABEL}\"");
    printed.lines().any(|line| {
        let Some((label, value)) = line.trim().split_once("=>") else {
            return false;
        };

        label.trim() == quoted && matches!(value.trim(), "disabled" | "true")
    })
}

#[cfg(test)]
mod tests;
