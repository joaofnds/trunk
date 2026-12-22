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
use std::path::PathBuf;
use std::process::Stdio;

/// The lowest UID macOS gives an account a person signs in to.
const FIRST_PERSONS_UID: i64 = 500;

/// What marks an account that has a password to sign in with, whatever its UID, so a
/// person's account hidden below 500 counts.
const SIGNS_IN_WITH_A_PASSWORD: &str = ";ShadowHash;";

/// The name the guest account signs in as, when the login window offers it.
pub const GUEST: &str = "Guest";

/// What macOS keeps its accounts in, which dscl reads.
const DSCL: &str = "/usr/bin/dscl";

/// The login window's preferences, which say whether it offers the guest account.
/// Every account can read them.
const LOGIN_WINDOW: &str = "/Library/Preferences/com.apple.loginwindow.plist";

/// Where the accounts on this Mac are read from.
pub enum Directory {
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
    pub fn from_environment(variable: impl Fn(&str) -> Option<String>) -> Self {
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
    pub async fn signs_in(&self, expired: impl Future<Output = ()>) -> io::Result<SignIns> {
        match self {
            Self::Dscl => {
                let (records, search_paths) = tokio::select! {
                    biased;
                    () = expired => return Err(io::Error::other("macOS did not list its accounts in time")),
                    printed = async { tokio::try_join!(dscl(&ACCOUNTS), dscl(&SEARCH_PATHS)) } => printed?,
                };
                let guest = guest_enabled(read_or_none(LOGIN_WINDOW.into())?.as_deref())?;

                Ok(SignIns {
                    accounts: counted(&records, guest)?,
                    directories: directories(&search_paths)?,
                })
            }
            #[cfg(feature = "test-util")]
            Self::Printed(printed) => Ok(SignIns {
                accounts: counted(&std::fs::read(printed)?, false)?,
                directories: Vec::new(),
            }),
        }
    }
}

/// Who can sign in to this Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIns {
    /// Each account this Mac keeps that counts.
    pub accounts: Vec<Account>,
    /// The node of each directory server this Mac also signs accounts in from.
    pub directories: Vec<String>,
}

impl SignIns {
    /// Who besides one account can sign in, which keeps this Mac from sharing, or
    /// `None` when one account alone can. A directory server's accounts cannot be
    /// counted, so any directory server keeps it from sharing.
    #[must_use]
    pub fn others(&self) -> Option<OthersSignIn> {
        if !self.directories.is_empty() {
            return Some(OthersSignIn::Directories(self.directories.clone()));
        }

        (self.accounts.len() > 1).then(|| {
            OthersSignIn::Accounts(
                self.accounts
                    .iter()
                    .map(|account| account.name.clone())
                    .collect(),
            )
        })
    }
}

/// Who besides one account can sign in to a Mac, which keeps it from sharing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OthersSignIn {
    /// Each account that counts, by name.
    Accounts(Vec<String>),
    /// The node of each directory server it also signs accounts in from.
    Directories(Vec<String>),
}

impl std::fmt::Display for OthersSignIn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Accounts(names) => write!(
                formatter,
                "more than one account can sign in: {}",
                names.join(", ")
            ),
            Self::Directories(nodes) => write!(
                formatter,
                "accounts of a directory server can sign in too, which Trunk cannot count: {}",
                nodes.join(", ")
            ),
        }
    }
}

/// What dscl is asked for the records of every account on this Mac.
const ACCOUNTS: [&str; 7] = [
    "-plist",
    ".",
    "-readall",
    "/Users",
    "UniqueID",
    "AuthenticationAuthority",
    "RecordName",
];

/// What dscl is asked for the directory nodes this Mac signs accounts in from: the
/// search path in effect, and the custom one, which is in effect when its policy is
/// chosen.
const SEARCH_PATHS: [&str; 6] = [
    "-plist",
    "/Search",
    "-read",
    "/",
    "SearchPath",
    "CSPSearchPath",
];

/// The node of the accounts this Mac keeps itself.
const THIS_MACS_NODE: &str = "/Local/Default";

/// What dscl prints when asked `arguments`.
async fn dscl(arguments: &[&str]) -> io::Result<Vec<u8>> {
    let output = tokio::process::Command::from(trunk_git::child::command(DSCL))
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| io::Error::other(format!("macOS could not list its accounts: {error}")))?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "macOS could not list its accounts: dscl {}",
            output.status
        )));
    }

    Ok(output.stdout)
}

/// The bytes of the file at `path`, or `None` when there is none.
fn read_or_none(path: PathBuf) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether the login window's `preferences` offer the guest account. A Mac that has
/// none has never offered it.
fn guest_enabled(preferences: Option<&[u8]>) -> io::Result<bool> {
    let Some(preferences) = preferences else {
        return Ok(false);
    };
    let preferences: plist::Value = plist::from_bytes(preferences).map_err(|error| {
        io::Error::other(format!(
            "the login window's preferences could not be read: {error}"
        ))
    })?;
    let enabled = preferences
        .as_dictionary()
        .and_then(|preferences| preferences.get("GuestEnabled"));

    Ok(match enabled {
        Some(plist::Value::Boolean(enabled)) => *enabled,
        Some(plist::Value::Integer(enabled)) => enabled.as_signed() != Some(0),
        _ => false,
    })
}

/// An account a person can sign in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    /// `None` for the guest account, which has no record while it is turned off.
    pub uid: Option<i64>,
}

/// The accounts that count, from the records `dscl -plist . -readall /Users UniqueID
/// AuthenticationAuthority RecordName` printed as `records`, and the guest account
/// when `guest_enabled`. Each UID counts once.
///
/// # Errors
///
/// Returns why when `records` is not what dscl prints.
pub fn counted(records: &[u8], guest_enabled: bool) -> io::Result<Vec<Account>> {
    let records: Vec<Record> = plist::from_bytes(records)
        .map_err(|error| io::Error::other(format!("dscl printed no list of accounts: {error}")))?;

    let mut counted: Vec<Account> = Vec::new();
    for record in records {
        let Some((name, uid)) = record.account() else {
            continue;
        };
        if !record.counts(uid) || counted.iter().any(|known| known.uid == Some(uid)) {
            continue;
        }
        counted.push(Account {
            name,
            uid: Some(uid),
        });
    }
    if guest_enabled && !counted.iter().any(|account| account.name == GUEST) {
        counted.push(Account {
            name: GUEST.to_owned(),
            uid: None,
        });
    }

    Ok(counted)
}

/// The node of each directory server in the search paths dscl printed as `printed`,
/// once each.
///
/// # Errors
///
/// Returns why when `printed` is not what dscl prints.
fn directories(printed: &[u8]) -> io::Result<Vec<String>> {
    let paths: SearchPaths = plist::from_bytes(printed)
        .map_err(|error| io::Error::other(format!("dscl printed no search path: {error}")))?;

    let mut directories: Vec<String> = Vec::new();
    for node in paths.in_effect.into_iter().chain(paths.custom) {
        if node != THIS_MACS_NODE && !directories.contains(&node) {
            directories.push(node);
        }
    }

    Ok(directories)
}

/// The search paths dscl prints for the `/Search` node. Each is a list of nodes. A
/// custom path it does not print is none, and so not in effect.
#[derive(serde::Deserialize)]
struct SearchPaths {
    #[serde(rename = "dsAttrTypeStandard:SearchPath")]
    in_effect: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:CSPSearchPath", default)]
    custom: Vec<String>,
}

/// One record of the accounts dscl prints. Each attribute is a list.
#[derive(serde::Deserialize)]
struct Record {
    #[serde(rename = "dsAttrTypeStandard:RecordName", default)]
    names: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:UniqueID", default)]
    uids: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:AuthenticationAuthority", default)]
    authorities: Vec<String>,
}

impl Record {
    /// The account's first name and its UID, or `None` for a record with either
    /// missing.
    fn account(&self) -> Option<(String, i64)> {
        Some((
            self.names.first()?.clone(),
            self.uids.first()?.parse().ok()?,
        ))
    }

    fn counts(&self, uid: i64) -> bool {
        uid >= FIRST_PERSONS_UID
            || self
                .authorities
                .iter()
                .any(|authority| authority.starts_with(SIGNS_IN_WITH_A_PASSWORD))
    }
}

#[cfg(test)]
mod tests;
