//! Who can sign in to this Mac, which decides whether it may share.
//!
//! João ruled that a Mac with more than one account does not share
//! (`docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md`,
//! under Trust). An account a person can sign in to counts, and the system's own and
//! service accounts do not. A directory server's accounts cannot be counted, so a Mac
//! that signs accounts in from one does not share either.
//!
//! Leaving service accounts out is an open question for João (card TRUNK-546.6). The
//! ruling left them out because the listener was to refuse every process they run, a
//! check that did not survive being built, and the secret does not keep them out in
//! its place: a process of one that polls `ps` during Turn On reads it, and one can
//! hold the listener's port while the listener is not on it, as the record's
//! residuals say.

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
    let output = tokio::process::Command::new(DSCL)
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

    mod the_login_window {
        use super::*;

        macro_rules! guest_account {
            ($($name:ident: $preferences:expr => $offered:expr;)*) => {
                $(
                    #[test]
                    fn $name() {
                        assert_eq!(guest_enabled($preferences).unwrap(), $offered);
                    }
                )*
            };
        }

        guest_account! {
            offers_the_guest_account_when_its_preferences_say_true:
                Some(&preferences("<key>GuestEnabled</key><true/>")) => true;
            offers_the_guest_account_when_its_preferences_say_one:
                Some(&preferences("<key>GuestEnabled</key><integer>1</integer>")) => true;
            offers_no_guest_account_when_its_preferences_say_false:
                Some(&preferences("<key>GuestEnabled</key><false/>")) => false;
            offers_no_guest_account_when_its_preferences_say_zero:
                Some(&preferences("<key>GuestEnabled</key><integer>0</integer>")) => false;
            offers_no_guest_account_when_its_preferences_do_not_say:
                Some(&preferences("")) => false;
            offers_no_guest_account_on_a_mac_with_no_preferences: None => false;
        }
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

        let signs_in = directory.signs_in(std::future::pending()).await.unwrap();

        assert_eq!(named(&signs_in.accounts), ["joaofnds"]);
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn the_account_running_this_test_counts_on_this_mac() {
        let me = std::env::var("USER").unwrap();

        let signs_in = Directory::Dscl
            .signs_in(std::future::pending())
            .await
            .unwrap();

        assert!(
            named(&signs_in.accounts).contains(&me.as_str()),
            "{signs_in:?}"
        );
    }

    #[tokio::test]
    async fn accounts_dscl_has_not_listed_when_the_deadline_passes_are_not_counted() {
        let error = Directory::Dscl
            .signs_in(std::future::ready(()))
            .await
            .unwrap_err();

        assert_eq!(error.to_string(), "macOS did not list its accounts in time");
    }

    #[test]
    fn records_dscl_did_not_print_are_refused() {
        assert!(counted(b"not a plist", false).is_err());
    }

    fn owner() -> Account {
        Account {
            name: "ada".into(),
            uid: Some(501),
        }
    }

    #[test]
    fn a_mac_one_account_alone_signs_in_to_has_nobody_else() {
        let signs_in = SignIns {
            accounts: vec![owner()],
            directories: Vec::new(),
        };

        assert_eq!(signs_in.others(), None);
    }

    #[test]
    fn a_mac_more_than_one_account_signs_in_to_names_each() {
        let eve = Account {
            name: "eve".into(),
            uid: Some(502),
        };
        let signs_in = SignIns {
            accounts: vec![owner(), eve],
            directories: Vec::new(),
        };

        assert_eq!(
            signs_in.others(),
            Some(OthersSignIn::Accounts(vec!["ada".into(), "eve".into()]))
        );
    }

    #[test]
    fn a_mac_that_signs_in_accounts_of_a_directory_server_names_it_whatever_its_own_accounts() {
        let signs_in = SignIns {
            accounts: vec![owner()],
            directories: vec!["/LDAPv3/ldap.example.com".into()],
        };

        assert_eq!(
            signs_in.others(),
            Some(OthersSignIn::Directories(vec![
                "/LDAPv3/ldap.example.com".into()
            ]))
        );
    }

    /// The search paths as `dscl -plist /Search -read / SearchPath CSPSearchPath`
    /// prints them.
    fn printed_search_paths(search_path: &[&str], custom: &[&str]) -> Vec<u8> {
        let nodes = |nodes: &[&str]| -> String {
            let strings: Vec<String> = nodes
                .iter()
                .map(|node| format!("<string>{node}</string>"))
                .collect();
            strings.concat()
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>dsAttrTypeStandard:CSPSearchPath</key><array>{}</array><key>dsAttrTypeStandard:SearchPath</key><array>{}</array></dict></plist>",
            nodes(custom),
            nodes(search_path)
        )
        .into_bytes()
    }

    #[test]
    fn a_mac_that_searches_only_its_own_node_names_no_directory_server() {
        let printed = printed_search_paths(&["/Local/Default"], &["/Local/Default"]);

        assert_eq!(directories(&printed).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_mac_bound_to_a_directory_server_names_its_node() {
        let printed = printed_search_paths(
            &["/Local/Default", "/Active Directory/CORP/All Domains"],
            &["/Local/Default"],
        );

        assert_eq!(
            directories(&printed).unwrap(),
            ["/Active Directory/CORP/All Domains"]
        );
    }

    #[test]
    fn a_node_named_in_the_custom_search_path_alone_counts() {
        let printed = printed_search_paths(
            &["/Local/Default"],
            &["/Local/Default", "/LDAPv3/ldap.example.com"],
        );

        assert_eq!(directories(&printed).unwrap(), ["/LDAPv3/ldap.example.com"]);
    }

    #[test]
    fn a_node_named_in_both_search_paths_is_named_once() {
        let both = ["/Local/Default", "/LDAPv3/ldap.example.com"];
        let printed = printed_search_paths(&both, &both);

        assert_eq!(directories(&printed).unwrap(), ["/LDAPv3/ldap.example.com"]);
    }

    #[test]
    fn search_paths_dscl_did_not_print_are_refused() {
        assert!(directories(b"not a plist").is_err());
    }

    #[test]
    fn search_paths_that_name_no_path_in_effect_are_refused() {
        let printed = b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict></dict></plist>";

        assert!(directories(printed).is_err());
    }
}
