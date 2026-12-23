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
/// AuthenticationAuthority RecordName` printed as `records`, and the guest account
/// when `guest_enabled`. Each UID counts once.
///
/// # Errors
///
/// Returns why when `records` is not what dscl prints.
pub(super) fn counted(records: &[u8], guest_enabled: bool) -> io::Result<Vec<Account>> {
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
mod tests;
