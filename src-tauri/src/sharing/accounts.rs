//! Which accounts on this Mac count against sharing it.
//!
//! João ruled that a Mac with more than one account does not share
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`,
//! under Trust). An account a person can sign in to counts, and the system's own and
//! service accounts do not. The ruling left them out because the listener was to
//! refuse every process they run, a check that did not survive being built (card
//! TRUNK-546.6), so whether they count is open again.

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

    /// The accounts that count, unless `expired` completes first.
    ///
    /// # Errors
    ///
    /// Returns why in words a user is shown when they cannot be read in time.
    pub async fn counted(&self, expired: impl Future<Output = ()>) -> io::Result<Vec<Account>> {
        match self {
            Self::Dscl => {
                let records = tokio::select! {
                    biased;
                    () = expired => return Err(io::Error::other("macOS did not list its accounts in time")),
                    records = dscl() => records?,
                };
                counted(
                    &records,
                    guest_enabled(read_or_none(LOGIN_WINDOW.into())?.as_deref())?,
                )
            }
            #[cfg(feature = "test-util")]
            Self::Printed(printed) => counted(&std::fs::read(printed)?, false),
        }
    }
}

/// The records dscl prints for every account on this Mac.
async fn dscl() -> io::Result<Vec<u8>> {
    let output = tokio::process::Command::new(DSCL)
        .args(["-plist", ".", "-readall", "/Users"])
        .args(["UniqueID", "AuthenticationAuthority", "RecordName"])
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
mod tests {
    use super::*;

    /// A record as dscl prints it, with `authority` as its one authentication
    /// authority, or none.
    fn record(name: &str, uid: &str, authority: Option<&str>) -> String {
        let authority = authority.map_or_else(String::new, |authority| {
            format!(
                "<key>dsAttrTypeStandard:AuthenticationAuthority</key><array><string>{authority}</string><string>;SecureToken;</string></array>"
            )
        });
        format!(
            "<dict>{authority}<key>dsAttrTypeStandard:RecordName</key><array><string>{name}</string></array><key>dsAttrTypeStandard:UniqueID</key><array><string>{uid}</string></array></dict>"
        )
    }

    fn printed_records(records: &[String]) -> Vec<u8> {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><array>{}</array></plist>",
            records.concat()
        )
        .into_bytes()
    }

    const SHADOW_HASH: Option<&str> =
        Some(";ShadowHash;HASHLIST:&lt;SALTED-SHA512-PBKDF2,SRP-RFC5054-4096-SHA512-PBKDF2&gt;");

    fn this_macs() -> Vec<String> {
        vec![
            record("joaofnds", "501", SHADOW_HASH),
            record("_nixbld1", "351", None),
            record("nobody", "-2", None),
            record("root", "0", Some(";DisabledUser;")),
        ]
    }

    fn named(accounts: &[Account]) -> Vec<&str> {
        accounts
            .iter()
            .map(|account| account.name.as_str())
            .collect()
    }

    #[test]
    fn only_the_account_a_person_signs_in_to_counts() {
        let counted = counted(&printed_records(&this_macs()), false).unwrap();

        assert_eq!(
            counted,
            [Account {
                name: "joaofnds".into(),
                uid: Some(501)
            }]
        );
    }

    #[test]
    fn an_account_with_a_password_counts_though_it_is_hidden_below_500() {
        let mut records = this_macs();
        records.push(record("hidden", "499", SHADOW_HASH));

        let counted = counted(&printed_records(&records), false).unwrap();

        assert_eq!(named(&counted), ["joaofnds", "hidden"]);
    }

    #[test]
    fn an_account_at_500_or_above_counts_with_no_password() {
        let mut records = this_macs();
        records.push(record("ada", "502", None));

        assert_eq!(
            named(&counted(&printed_records(&records), false).unwrap()),
            ["joaofnds", "ada"]
        );
    }

    #[test]
    fn the_guest_account_counts_when_the_login_window_offers_it() {
        assert_eq!(
            named(&counted(&printed_records(&this_macs()), true).unwrap()),
            ["joaofnds", GUEST]
        );
    }

    #[test]
    fn an_account_two_records_name_counts_once() {
        let mut records = this_macs();
        records.push(record("joao", "501", SHADOW_HASH));

        assert_eq!(
            named(&counted(&printed_records(&records), false).unwrap()),
            ["joaofnds"]
        );
    }

    fn preferences(guest: &str) -> Vec<u8> {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>lastUserName</key><string>joaofnds</string>{guest}</dict></plist>"
        )
        .into_bytes()
    }

    #[test]
    fn the_login_window_offers_the_guest_account_when_its_preferences_say_so() {
        assert!(guest_enabled(Some(&preferences("<key>GuestEnabled</key><true/>"))).unwrap());
        assert!(
            guest_enabled(Some(&preferences(
                "<key>GuestEnabled</key><integer>1</integer>"
            )))
            .unwrap()
        );
    }

    #[test]
    fn the_login_window_offers_no_guest_account_unless_its_preferences_say_so() {
        assert!(!guest_enabled(Some(&preferences("<key>GuestEnabled</key><false/>"))).unwrap());
        assert!(
            !guest_enabled(Some(&preferences(
                "<key>GuestEnabled</key><integer>0</integer>"
            )))
            .unwrap()
        );
        assert!(!guest_enabled(Some(&preferences(""))).unwrap());
        assert!(!guest_enabled(None).unwrap());
    }

    #[test]
    fn login_window_preferences_that_are_no_property_list_are_refused() {
        assert!(guest_enabled(Some(b"not a plist")).is_err());
    }

    #[cfg(feature = "test-util")]
    #[tokio::test]
    async fn a_test_names_the_records_read_in_place_of_dscl() {
        let printed = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(printed.path(), printed_records(&this_macs())).unwrap();
        let directory = Directory::from_environment(|name| {
            (name == "TRUNK_ACCOUNTS").then(|| printed.path().display().to_string())
        });

        let counted = directory.counted(std::future::pending()).await.unwrap();

        assert_eq!(named(&counted), ["joaofnds"]);
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn the_account_running_this_test_counts_on_this_mac() {
        let me = std::env::var("USER").unwrap();

        let counted = Directory::Dscl
            .counted(std::future::pending())
            .await
            .unwrap();

        assert!(named(&counted).contains(&me.as_str()), "{counted:?}");
    }

    #[tokio::test]
    async fn accounts_dscl_has_not_listed_when_the_deadline_passes_are_not_counted() {
        let error = Directory::Dscl
            .counted(std::future::ready(()))
            .await
            .unwrap_err();

        assert_eq!(error.to_string(), "macOS did not list its accounts in time");
    }

    #[test]
    fn records_dscl_did_not_print_are_refused() {
        assert!(counted(b"not a plist", false).is_err());
    }
}
