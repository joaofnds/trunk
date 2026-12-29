//! A Mac with more than one account a person can sign in to does not share
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`,
//! under Trust).
//!
//! A directory server's accounts cannot be counted, so a Mac that signs accounts in from
//! one does not share either.

mod counting;
mod directory_servers;
mod dscl;
mod login_window;
#[cfg(test)]
mod printed_records;
mod sign_ins;

use std::future::Future;
use std::io;
#[cfg(feature = "test-util")]
use std::path::PathBuf;

use crate::off_the_runtime::off_the_runtime;
use counting::{counted, with_the_guest};

pub(crate) use sign_ins::{Account, OthersSignIn, SignIns};

pub(crate) enum Directory {
    Dscl,
    #[cfg(feature = "test-util")]
    Printed(PathBuf),
}

impl Directory {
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

    pub(crate) async fn signs_in(&self, expired: impl Future<Output = ()>) -> io::Result<SignIns> {
        match self {
            Self::Dscl => {
                let (records, search_paths) = tokio::select! {
                    biased;
                    () = expired => return Err(io::Error::other("macOS did not list its accounts in time")),
                    printed = async { tokio::try_join!(dscl::accounts(), dscl::search_paths()) } => printed?,
                };
                let listed = counted(&records)?;
                let guest = off_the_runtime(|| Ok(login_window::offers_guest()))
                    .await
                    .map_err(io::Error::other)??;
                let accounts = if guest {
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
