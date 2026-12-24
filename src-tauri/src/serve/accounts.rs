//! Who can sign in to this Mac, which decides whether it may share.
//!
//! João ruled that a Mac with more than one account does not share
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`,
//! under Trust). An account a person can sign in to counts, and the system's own and
//! service accounts do not (João, 2026-12-05), accepting that a process of one can read
//! the secret from `ps` during Turn On or hold the listener's port, as the record's
//! residuals say. A directory server's accounts cannot be counted, so a Mac that signs
//! accounts in from one does not share either.

use std::future::Future;
use std::io;
#[cfg(feature = "test-util")]
use std::path::PathBuf;

mod counting;
mod directory_servers;
mod dscl;
mod login_window;
#[cfg(test)]
mod printed_records;
mod sign_ins;

use counting::{counted, with_the_guest};
pub(crate) use sign_ins::{Account, OthersSignIn, SignIns};

/// Where the accounts on this Mac are read from.
pub(crate) enum Directory {
    /// dscl, and the login window's preferences for the guest account.
    Dscl,
    /// A file holding records as dscl prints them, with the guest account off.
    #[cfg(feature = "test-util")]
    Printed(PathBuf),
}

impl Directory {
    /// The directory `TRUNK_ACCOUNTS` in `variable` names, in a build for tests, and
    /// dscl otherwise.
    #[must_use]
    pub(crate) fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
        #[cfg(feature = "test-util")]
        if let Some(printed) = variable("TRUNK_ACCOUNTS") {
            return Self::Printed(printed.into());
        }
        #[cfg(not(feature = "test-util"))]
        let _ = variable;

        Self::Dscl
    }

    /// Who can sign in to this Mac, unless `expired` completes first.
    ///
    /// # Errors
    ///
    /// Returns why in words a user is shown when it cannot be read in time.
    pub(crate) async fn signs_in(&self, expired: impl Future<Output = ()>) -> io::Result<SignIns> {
        match self {
            Self::Dscl => {
                let (records, search_paths) = tokio::select! {
                    biased;
                    () = expired => return Err(io::Error::other("macOS did not list its accounts in time")),
                    printed = async { tokio::try_join!(dscl::accounts(), dscl::search_paths()) } => printed?,
                };
                let listed = counted(&records)?;
                let accounts = if login_window::offers_guest()? {
                    with_the_guest(listed)
                } else {
                    listed
                };

                Ok(SignIns {
                    accounts,
                    directories: directory_servers::named(&search_paths)?,
                })
            }
            #[cfg(feature = "test-util")]
            Self::Printed(printed) => Ok(SignIns {
                accounts: counted(&std::fs::read(printed)?)?,
                directories: Vec::new(),
            }),
        }
    }
}

#[cfg(test)]
mod tests;
