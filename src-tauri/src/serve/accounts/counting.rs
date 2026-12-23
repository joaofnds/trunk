use std::io;

use super::Account;

/// The lowest UID macOS gives an account a person signs in to.
const FIRST_PERSONS_UID: i64 = 500;

/// What marks an account that has a password to sign in with, whatever its UID, so a
/// person's account hidden below 500 counts.
const SIGNS_IN_WITH_A_PASSWORD: &str = ";ShadowHash;";

/// The name the guest account signs in as, when the login window offers it.
const GUEST: &str = "Guest";

/// The accounts that count, from the records `dscl -plist . -readall /Users UniqueID
/// AuthenticationAuthority RecordName` printed as `records`. Each UID counts once.
///
/// # Errors
///
/// Returns why when `records` is not what dscl prints.
pub(super) fn counted(records: &[u8]) -> io::Result<Vec<Account>> {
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

    Ok(counted)
}

/// `accounts` with the guest account among them once, for a login window that offers it.
pub(super) fn with_the_guest(mut accounts: Vec<Account>) -> Vec<Account> {
    if !accounts.iter().any(|account| account.name == GUEST) {
        accounts.push(Account {
            name: GUEST.to_owned(),
            uid: None,
        });
    }

    accounts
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
